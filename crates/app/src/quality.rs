use crate::admission::{self, Case};
use crate::lang::Key;
use crate::publish::Line;
use crate::roster::{self, Judge};
use crate::watch::{Item, Seat};
use galeed::json::Value;
use galeed_chain::endpoints::Endpoints;
use galeed_cli::names as n;
use galeed_cli::net::Net;
use galeed_roster as ro;
use galeed_venue::seat::STATES;

pub const NEAR_DEFAULT: u64 = 3 * crate::dossier::DAY_SECONDS;

pub mod key {
    pub const LISTED: &str = "listed";
    pub const FINAL: &str = "final";
    pub const LABEL: &str = "label";
    pub const HEAD_SEQ: &str = "headSeq";
    pub const ANCHOR_AGE: &str = "anchorAge";
    pub const EXCLUDED: &str = "excluded";
    pub const DISCARDED: &str = "discarded";
    pub const QUESTION: &str = "question";
    pub const CURRENT: &str = "current";
    pub const HISTORY: &str = "history";
    pub const DIFF: &str = "diff";
    pub const VENUES_ADDED: &str = "venuesAdded";
    pub const VENUES_REMOVED: &str = "venuesRemoved";
    pub const DOUBLE_PUB: &str = "doublePub";
    pub const GUILD_TRACK: &str = "guildTrack";
    pub const IN_FLIGHT: &str = "inFlight";
    pub const NEAR: &str = "near";
    pub const OVERDUE: &str = "overdue";
    pub const LAPSED: &str = "lapsed";
    pub const DISPUTED: &str = "disputed";
    pub const SEATS: &str = "seats";
    pub const UNQUERIED: &str = "unqueried";
    pub const SUCCESSIONS: &str = "successions";
    pub const RESIGNATIONS: &str = "resignations";
    pub const REGISTRY: &str = "registry";
    pub const FORM: &str = "form";
    pub const CASES: &str = "cases";
    pub const AMOUNTS: &str = "amounts";
    pub const CASE: &str = "case";
    pub const VENUE: &str = "venue";
    pub const TX: &str = "tx";
    pub const HASH: &str = "hash";
    pub const WHY: &str = "why";
    pub const WINDOW_END: &str = galeed_venue::seat::field::WINDOW_END;
    pub const VERSION: &str = "version";
    pub const TEXT: &str = "textSha256";
    pub const ENTRY: &str = "entry";
    pub const TOKEN: &str = "token";
    pub const AMOUNT: &str = "amount";
    pub const AMOUNT_OF: &str = "of";
    pub const CATEGORY: &str = "category";
    pub const FROM: &str = "from";
    pub const TO: &str = "to";
    pub const REASON: &str = "reason";
    pub const KIND: &str = "kind";
    pub const LABELS: &str = "labels";
    pub const VERIFIERS: &str = "verifiers";
    pub const S_OVERDUE: &str = "overdue";
    pub const QUOTES_APART: &str = galeed_cli::names::K_QUOTES_APART;
    pub const QUOTES_UNREAD: &str = galeed_cli::names::K_QUOTES_UNREAD;
    pub const S_DISPUTE_RATE: &str = "dispute-rate";
    pub const S_AMOUNT: &str = "amount";
    pub const RESIGN_ORDER: &str = "resign-refused-order";
    pub const RESIGN_DRAW: &str = "resign-refused-draw";
    pub const RESIGN_BEFORE: &str = "resign-before-dispute";
    pub const RESIGN_DURING: &str = "resign-in-dispute";
    pub const RESIGN_UNREAD: &str = "resign-unread";
    pub const STARTS_UNREAD: &str = "startsUnread";
    pub const AMOUNTS_UNREAD: &str = "amountsUnread";
    pub const WHY_TYPE: &str = "carried-type";
    pub const WHY_CASE: &str = "carried-case";
    pub const WHY_SEAT: &str = "carried-seat";
    pub const WHY_UNREAD: &str = "carried-unread";
    pub const UNAUDITED: &str = "unaudited";
}

pub const RESIGN_FORMS: [&str; 4] = [key::RESIGN_ORDER, key::RESIGN_DRAW, key::RESIGN_BEFORE, key::RESIGN_DURING];

fn s(x: &str) -> Value {
    Value::Str(x.to_string())
}

fn obj(m: Vec<(&str, Value)>) -> Value {
    Value::Obj(m.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn str_at<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn int_at(v: &Value, k: &str) -> Option<u64> {
    match v.get(k) {
        Some(Value::Int(x)) => Some(*x),
        _ => None,
    }
}

fn arr_at<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    match v.get(k) {
        Some(Value::Arr(a)) => a,
        _ => &[],
    }
}

fn canon(a: &str) -> String {
    roster::written_address(a)
}

#[derive(Clone, Debug, Default)]
pub struct Profile {
    pub listed: String,
    pub case: Case,
    pub now: Option<u64>,
    pub seats: Vec<(Item, Seat)>,
    pub starts: Vec<Option<u64>>,
    pub unqueried: usize,
    pub carried: Vec<Value>,
    pub says: Option<String>,
    pub pool_word: Option<String>,
    pub pool_quotes: Option<(String, Value)>,
    pub quotes: Vec<galeed_cli::v3::Locked>,
    pub held: Option<Vec<String>>,
    pub off: Vec<(u64, String)>,
}

use galeed_cli::v3::Locked;

pub fn weigh(p: &mut Profile) {
    let judged = |x: &Seat| x.state_name == STATES[4] || ruling_window(x);
    let versions = p.case.ledger.as_ref().filter(|_| p.seats.iter().any(|(_, x)| judged(x))).map(|(entries, _)| galeed_cli::v7::versions_of(entries));
    let own = |seat: &(Item, Seat)| versions.as_ref().filter(|_| judged(&seat.1)).map_or(Locked::Unproven, |v| weighed_on(v, p.pool_quotes.as_ref(), seat));
    p.quotes = p.seats.iter().map(own).collect();
}

fn weighed_on(versions: &[galeed_cli::v3::Version], covenant: Option<&(String, Value)>, (item, x): &(Item, Seat)) -> Locked {
    let guild = |pointer: &str| galeed_roster::pointer(pointer).map(|(_, at)| at.to_ascii_lowercase());
    let covenant = |pointer: &str| covenant.filter(|(q, _)| q.eq_ignore_ascii_case(pointer) || guild(q).is_some_and(|g| guild(pointer) == Some(g))).map(|(_, v)| v.clone());
    galeed_cli::v3::locked(&x.amanah_hash, versions, &covenant, &galeed_cli::v3::Terms { chain: item.chain_id, contract: x.venue_at(item), code_hash: &item.code_hash, token: &x.token, quote_hash: &x.read.quote_hash })
}

fn failed(p: &Profile) -> impl Iterator<Item = (&Seat, Locked)> {
    p.seats.iter().enumerate().map(|(i, (_, x))| (x, p.quotes.get(i).copied().unwrap_or_default())).filter(|(x, _)| x.state_name == STATES[4] || p.now.is_some_and(|now| overdue(x, now)))
}

fn lapsed(p: &Profile) -> impl Iterator<Item = &Seat> {
    failed(p).filter(|(x, own)| x.state_name == STATES[4] && *own != Locked::Apart).map(|(x, _)| x)
}

fn overdue_now(p: &Profile) -> impl Iterator<Item = &Seat> {
    failed(p).filter(|(x, own)| x.state_name != STATES[4] && *own != Locked::Apart).map(|(x, _)| x)
}

pub fn ruling_now(p: &Profile) -> impl Iterator<Item = &Seat> {
    let apart = |i: usize| p.quotes.get(i) == Some(&Locked::Apart);
    p.seats.iter().enumerate().filter(move |(i, (_, x))| ruling_window(x) && !apart(*i)).map(|(_, (_, x))| x)
}

pub fn quotes_apart(p: &Profile) -> impl Iterator<Item = &Seat> {
    failed(p).filter(|(_, own)| *own == Locked::Apart).map(|(x, _)| x)
}

pub fn quotes_unread(p: &Profile) -> usize {
    failed(p).filter(|(_, own)| *own == Locked::Unproven).count()
}

#[derive(Clone, Debug, Default)]
pub struct Counted(Vec<Profile>);

pub fn counted(data: &std::path::Path, acct: &str, read: Vec<Profile>) -> Counted {
    for (item, seat) in read.iter().flat_map(|p| &p.seats) {
        crate::money::learn(data, acct, item.chain_id, &seat.token);
    }
    Counted(read)
}

pub fn landed(was: &[Profile], Counted(read): Counted) -> Vec<Profile> {
    let same = |a: &(Item, Seat), b: &(Item, Seat)| a.0.chain_id == b.0.chain_id && a.1.case_id.eq_ignore_ascii_case(&b.1.case_id) && a.1.seat == b.1.seat && a.1.venue_at(&a.0).eq_ignore_ascii_case(b.1.venue_at(&b.0));
    read.into_iter()
        .map(|mut p| {
            let Some(old) = was.iter().find(|o| !p.whole() && o.listed.eq_ignore_ascii_case(&p.listed)) else { return p };
            if p.case.ledger.is_none() {
                return Profile { says: p.says, off: p.off, unqueried: p.unqueried.max(1), now: p.now.or(old.now), ..old.clone() };
            }
            for (i, x) in old.seats.iter().enumerate() {
                if !p.seats.iter().any(|y| same(x, y)) {
                    p.seats.push(x.clone());
                    p.starts.push(old.starts.get(i).copied().flatten());
                }
            }
            weigh(&mut p);
            p
        })
        .collect()
}

impl Profile {
    pub fn whole(&self) -> bool {
        self.unqueried == 0 && self.says.is_none() && self.off.is_empty()
    }

    pub fn keys(&self) -> Vec<String> {
        let mut keys = self.case.lineage.as_ref().map(|l| admission::lineage_keys(l, &[])).unwrap_or_default();
        for a in [self.listed.clone(), self.final_addr()] {
            let a = canon(&a);
            if !keys.contains(&a) {
                keys.push(a);
            }
        }
        keys
    }

    pub fn of_record(&self, addr: &str) -> bool {
        let addr = canon(addr);
        self.keys().contains(&addr)
    }

    pub fn final_addr(&self) -> String {
        self.case.lineage.as_ref().and_then(|l| str_at(l, admission::key::FINAL)).map(canon).unwrap_or_else(|| self.listed.clone())
    }

    pub fn entries(&self) -> Vec<(String, Value)> {
        self.case.ledger.as_ref().map(|(entries, _)| crate::gcases::entries_of(entries)).unwrap_or_default()
    }
}

#[allow(clippy::too_many_arguments)]
pub fn profile_on(line: &Line, chain: u64, registry: &str, pointer: &str, listed: &str) -> Profile {
    match profile_head(line, chain, registry, pointer, listed, None) {
        Ok(mut h) => {
            profile_found(&mut h, chain);
            profile_carried(&mut h, chain);
            weigh(&mut h.p);
            h.p
        }
        Err(p) => p,
    }
}

struct Head {
    p: Profile,
    net: Net,
    eps: Endpoints,
    record: Option<std::rc::Rc<galeed_cli::ledger::checked::Checked>>,
    keys: Vec<String>,
    subs: Vec<Item>,
    now: Option<Result<crate::chaintime::ChainNow, String>>,
    carried: Option<Result<galeed_venue::read::Sourced<galeed_venue::read::Logs>, galeed_venue::read::ReadError>>,
    asked: Vec<String>,
}

struct Shared {
    logs: Result<galeed_roster::Logs, String>,
    covenant: Result<Option<galeed_roster::Covenant>, String>,
    time: galeed_chain::chaintime::ChainTime,
    order: Vec<String>,
}

impl Shared {
    fn read(line: &Line, chain: u64, registry: &str, pointer: &str, members: &[String]) -> Result<Shared, String> {
        let (net, eps) = line.open(chain)?;
        let guild = galeed_roster::pointer(pointer).map(|(_, g)| g.to_string()).unwrap_or_default();
        let (covenant, ever) = match crate::roster::covenant_and_members_on(&net, &eps, chain, registry, &guild) {
            Ok((c, ever)) => (Ok(c), ever),
            Err(e) => (Err(e), Vec::new()),
        };
        let order = ever_then(&ever, members);
        let logs = admission::resolve_all_on(&net, &eps, chain, registry, &order);
        if let Ok(l) = &logs {
            let mut keys: Vec<String> = members.iter().flat_map(|m| admission::lineage_keys_of(l, m)).collect();
            keys.sort();
            keys.dedup();
            galeed_venue::deployment::codes_ahead(&net.wire, &eps, chain, &keys);
        }
        let time = galeed_chain::chaintime::chain_time(&net.wire, &eps, chain);
        Ok(Shared { logs, covenant, time, order })
    }
}

fn ever_then(ever: &[String], now: &[String]) -> Vec<String> {
    let mut order: Vec<String> = ever.iter().map(|a| canon(a)).collect();
    for a in now {
        let a = canon(a);
        if !order.contains(&a) {
            order.push(a);
        }
    }
    order
}

fn profile_head(line: &Line, chain: u64, registry: &str, pointer: &str, listed: &str, shared: Option<&Shared>) -> Result<Head, Profile> {
    let listed = canon(listed);
    let mut p = Profile { listed: listed.clone(), case: Case { candidate: listed, ..Case::default() }, ..Profile::default() };
    let (net, eps) = match line.open(chain) {
        Ok(x) => x,
        Err(e) => {
            p.says = Some(e);
            return Err(p);
        }
    };
    let resolved = match shared.map(|s| &s.logs) {
        Some(Ok(logs)) => admission::step_resolve_with(&mut p.case, &net, &eps, chain, registry, logs),
        Some(Err(e)) => Err(e.clone()),
        None => admission::step_resolve_on(&mut p.case, &net, &eps, chain, registry),
    };
    if let Err(e) = resolved {
        p.says = Some(e);
        return Err(p);
    }
    let guild = galeed_roster::pointer(pointer).map(|(_, g)| g.to_string()).unwrap_or_default();
    let covenant = match shared.map_or_else(|| crate::roster::covenant_on(&net, &eps, chain, registry, &guild), |s| s.covenant.clone()) {
        Ok(c) => c,
        Err(e) => {
            p.unqueried += 1;
            p.says.get_or_insert(e);
            None
        }
    };
    p.pool_word = covenant.as_ref().map(|c| c.sha256.clone());
    p.pool_quotes = covenant.as_ref().map(|c| (pointer.to_string(), c.quotes.clone().unwrap_or(Value::Obj(Vec::new()))));
    let guild_body = covenant.as_ref().map(|c| &c.raw);
    let record = net.record_for(&canon(&guild));
    if let Err(e) = admission::step_entries_fast(&mut p.case, &net, &eps, chain) {
        p.says = Some(e);
    }
    p.now = match shared {
        Some(s) => s.time.seconds,
        None => galeed_chain::chaintime::chain_time(&net.wire, &eps, chain).seconds,
    };
    let now = shared.map(|s| crate::chaintime::ChainNow::of_said(&s.time));
    let subs = subscriptions_of(&p, guild_body, pointer);
    let keys = if p.case.keys.is_empty() { vec![p.final_addr()] } else { p.case.keys.clone() };
    Ok(Head { p, net, eps, record, keys, subs, now, carried: None, asked: Vec::new() })
}

fn profile_found(h: &mut Head, chain: u64) {
    let Head { p, net, eps, record, keys, subs, now, .. } = h;
    let (net, eps) = (&*net, &*eps);
    let binding = crate::publish::Binding { index: &[], body: &Value::Null, quotes: &[], registry: None };
    let record_ref = record.as_deref().map(|r| r as &dyn galeed_chain::endpoints::Record);
    let found = match now.clone() {
        Some(now) => crate::publish::discover_at(net, eps, chain, keys, subs, &binding, record_ref, now),
        None => crate::publish::discover_on(net, eps, chain, keys, subs, &binding, record_ref),
    };
    if let Some(r) = record {
        r.save_said();
    }
    match found {
        Ok(f) => {
            p.unqueried += f.unqueried;
            p.seats = f.seats.into_iter().map(|(i, seat, _)| (i, seat)).collect();
            p.starts = p.seats.iter().map(|(i, seat)| if seat.sourcing.is_some() { seat.window_start } else { window_start_of(net, eps, chain, seat.venue_at(i), &seat.case_id, seat.seat) }).collect();
        }
        Err(e) => {
            p.unqueried += 1;
            p.says.get_or_insert_with(|| e.to_string());
        }
    }
}

fn profile_carried(h: &mut Head, chain: u64) {
    if h.carried.is_none() {
        if let Some((topics, from)) = carried_query(&h.p) {
            h.carried = Some(galeed_venue::read::events(&h.net.wire, &h.eps, chain, &carried_of(&topics, from)));
            h.asked = topics;
        }
    }
    let (carried, missed) = carried_rows(&h.net, &h.eps, chain, &h.p, h.record.as_deref().map(|r| r as &dyn galeed_chain::endpoints::Record), h.carried.as_ref(), &h.asked);
    if let Some(r) = &h.record {
        r.save_said();
    }
    h.p.carried = carried;
    h.p.unqueried += missed;
    galeed::marks::mark(galeed::marks::Feature::G7);
}

fn subscriptions_of(p: &Profile, guild_body: Option<&Value>, pointer: &str) -> Vec<Item> {
    let mut bodies: Vec<Value> = p
        .entries()
        .iter()
        .map(|(_, v)| v)
        .filter(|v| str_at(v, galeed::envelope::KEYS[1]) == Some(galeed::body::AMANAH))
        .filter_map(|v| v.get(galeed::envelope::KEYS[5]).cloned())
        .filter(|b| galeed_cli::v3::track_of(b) == n::TRACK_PERSONAL)
        .collect();
    if bodies.is_empty() {
        bodies.extend(p.case.docs.last().cloned());
    }
    let mut subs: Vec<Item> = Vec::new();
    for body in &bodies {
        for it in crate::watch::declared(body, n::TRACK_PERSONAL) {
            if !subs.contains(&it) {
                subs.push(it);
            }
        }
    }
    if let Some(g) = guild_body {
        for it in crate::watch::from_quote_keys(g, pointer) {
            if !subs.contains(&it) {
                subs.push(it);
            }
        }
    }
    subs
}

fn carried_query(p: &Profile) -> Option<(Vec<String>, u64)> {
    if p.seats.is_empty() {
        return None;
    }
    let keys: Vec<String> = if p.case.keys.is_empty() { vec![p.final_addr()] } else { p.case.keys.clone() };
    let mut topics: Vec<String> = keys.iter().filter_map(|k| galeed_venue::read::address_topic(k)).collect();
    topics.sort();
    topics.dedup();
    let from = if p.seats.iter().all(|(_, seat)| seat.block.is_some()) { p.seats.iter().filter_map(|(_, seat)| seat.block).min().unwrap_or(0) } else { 0 };
    (!topics.is_empty()).then_some((topics, from))
}

fn carried_of<'a>(topics: &'a [String], from: u64) -> galeed_venue::read::LogQuery<'a> {
    galeed_venue::read::LogQuery { contract: "", signature: galeed_venue::abi::ANCHORED, firsts: topics, from_block: from, ..galeed_venue::read::LogQuery::default() }
}

fn carried_groups(members: &[&Profile]) -> (Vec<(Vec<String>, u64)>, Vec<Option<usize>>) {
    let mut groups: Vec<(Vec<String>, u64)> = Vec::new();
    let mut of: Vec<Option<usize>> = Vec::new();
    for p in members {
        let Some((topics, from)) = carried_query(p) else {
            of.push(None);
            continue;
        };
        let room = groups.last().is_some_and(|(g, _)| g.len() + topics.iter().filter(|t| !g.contains(t)).count() <= galeed_chain::scan::SUBJECT_GROUP);
        if !room {
            groups.push((Vec::new(), from));
        }
        let last = groups.len() - 1;
        let (g, start) = &mut groups[last];
        for t in topics {
            if !g.contains(&t) {
                g.push(t);
            }
        }
        *start = (*start).min(from);
        of.push(Some(last));
    }
    (groups, of)
}

#[allow(clippy::type_complexity)]
fn carried_read(wire: &galeed_chain::endpoints::Nodes, eps: &Endpoints, chain: u64, members: &[&Profile]) -> Vec<Option<(Result<galeed_venue::read::Sourced<galeed_venue::read::Logs>, galeed_venue::read::ReadError>, Vec<String>)>> {
    let (groups, of) = carried_groups(members);
    let qs: Vec<galeed_venue::read::LogQuery> = groups.iter().map(|(t, from)| carried_of(t, *from)).collect();
    galeed_venue::read::events_ahead(wire, eps, chain, &qs.iter().collect::<Vec<_>>());
    let read: Vec<_> = qs.iter().map(|q| galeed_venue::read::events(wire, eps, chain, q)).collect();
    of.into_iter().map(|g| g.map(|g| (read[g].clone(), groups[g].0.clone()))).collect()
}

fn carried_txs_ahead(net: &Net, eps: &Endpoints, chain: u64, members: &[&Head]) {
    let mut txs: Vec<String> = members
        .iter()
        .flat_map(|h| match &h.carried {
            Some(Ok(logs)) => carried_txs_wanted(eps, chain, &h.p, &logs.value.ours, &h.asked, h.record.as_deref().map(|r| r as &dyn galeed_chain::endpoints::Record)),
            _ => Vec::new(),
        })
        .collect();
    txs.sort();
    txs.dedup();
    txs_ahead(net, eps, chain, &txs);
}

fn carried_at_venues<'a>(p: &Profile, mine: &[&'a Value]) -> Vec<(String, Vec<&'a Value>)> {
    let mut venues: Vec<String> = p.seats.iter().map(|(i, seat)| seat.venue_at(i).to_ascii_lowercase()).collect();
    venues.sort();
    venues.dedup();
    let from_of = |venue: &str| {
        let at_venue: Vec<Option<u64>> = p.seats.iter().filter(|(i, seat)| seat.venue_at(i).eq_ignore_ascii_case(venue)).map(|(_, seat)| seat.block).collect();
        if at_venue.iter().all(Option::is_some) { at_venue.iter().flatten().min().copied().unwrap_or(0) } else { 0 }
    };
    venues
        .into_iter()
        .map(|venue| {
            let from = from_of(&venue);
            let at: Vec<&Value> = mine.iter().copied().filter(|log| log.get("address").and_then(Value::as_str).is_some_and(|a| a.eq_ignore_ascii_case(&venue))).filter(|log| block_of(log).is_some_and(|b| b >= from)).collect();
            (venue, at)
        })
        .collect()
}

fn carried_txs_wanted(eps: &Endpoints, chain: u64, p: &Profile, logs: &[Value], asked: &[String], record: Option<&dyn galeed_chain::endpoints::Record>) -> Vec<String> {
    let Some((topics, _)) = carried_query(p) else { return Vec::new() };
    let (mine, _) = carried_mine(logs, &topics, asked);
    carried_at_venues(p, &mine)
        .into_iter()
        .flat_map(|(_, at)| at)
        .filter_map(|log| str_at(log, "transactionHash"))
        .filter(|tx| !galeed_scan::scan::transaction_kept(eps, chain, record, logs, tx))
        .map(str::to_string)
        .collect()
}

fn carried_rows(net: &Net, eps: &Endpoints, chain: u64, p: &Profile, record: Option<&dyn galeed_chain::endpoints::Record>, read: Option<&Result<galeed_venue::read::Sourced<galeed_venue::read::Logs>, galeed_venue::read::ReadError>>, asked: &[String]) -> (Vec<Value>, usize) {
    let mut rows = Vec::new();
    let mut missed = 0;
    let Some((topics, _)) = carried_query(p) else { return (rows, missed) };
    let Some(Ok(logs)) = read else {
        return (rows, 1);
    };
    if logs.value.not_ours > 0 {
        missed += 1;
    }
    let (mine, stray) = carried_mine(&logs.value.ours, &topics, asked);
    if stray {
        missed += 1;
    }
    txs_ahead(net, eps, chain, &carried_txs_wanted(eps, chain, p, &logs.value.ours, asked, record));
    for (venue, at_venue) in carried_at_venues(p, &mine) {
        let venue = &venue;
        for log in at_venue {
            let Some((hash, entry)) = galeed_venue::read::anchored_row(log) else { continue };
            let tx = str_at(log, "transactionHash").unwrap_or_default().to_string();
            let entry_v = entry.as_deref().and_then(|b| galeed::envelope::accept(b).ok()).map(|e| e.value.clone());
            let verdict = match tx_input(net, eps, chain, &tx, record, &logs.value.ours) {
                None => Some((key::WHY_UNREAD, None)),
                Some(input) => {
                    let on: Vec<(&str, u64)> = p
                        .seats
                        .iter()
                        .filter(|(i, seat)| seat.venue_at(i).eq_ignore_ascii_case(venue))
                        .filter(|(_, seat)| word_in(&input, &seat.case_id))
                        .map(|(_, seat)| (seat.case_id.as_str(), seat.seat))
                        .collect();
                    let named = entry_v.as_ref().and_then(|e| e.get(galeed::envelope::KEYS[5])).and_then(|b| b.get(n::B_SUBJECT_REF));
                    let (nid, nseat) = (named.and_then(|r| str_at(r, n::B_ID)).map(str::to_ascii_lowercase), named.and_then(|r| int_at(r, n::B_SEAT)));
                    let pick = on.iter().find(|(c, st)| Some(c.to_ascii_lowercase()) == nid && Some(*st) == nseat).or_else(|| on.iter().find(|(c, _)| Some(c.to_ascii_lowercase()) == nid)).or(on.first()).copied();
                    carry_verdict(entry_v.as_ref(), pick).map(|w| (w, pick))
                }
            };
            if let Some((why, pick)) = verdict {
                rows.push(obj(vec![
                    (key::CASE, pick.map_or(Value::Null, |(c, _)| s(c))),
                    (key::HASH, s(&hash)),
                    (key::TX, s(&tx)),
                    (key::VENUE, s(venue)),
                    (key::WHY, s(why)),
                ]));
            }
        }
    }
    (rows, missed)
}

fn carried_mine<'a>(logs: &'a [Value], own: &[String], asked: &[String]) -> (Vec<&'a Value>, bool) {
    let topic1 = |log: &Value| match log.get("topics") {
        Some(Value::Arr(t)) => t.get(1).and_then(Value::as_str).map(str::to_ascii_lowercase),
        _ => None,
    };
    let is_of = |keys: &[String], log: &Value| topic1(log).is_some_and(|t| keys.iter().any(|k| k.eq_ignore_ascii_case(&t)));
    let mine = logs.iter().filter(|log| is_of(own, log)).collect();
    (mine, logs.iter().any(|log| !is_of(own, log) && !is_of(asked, log)))
}

fn block_of(log: &Value) -> Option<u64> {
    log.get("blockNumber").and_then(Value::as_str).and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok())
}

fn window_start_of(net: &Net, eps: &Endpoints, chain: u64, venue: &str, case_id: &str, seat: u64) -> Option<u64> {
    let case = <[u8; 32]>::try_from(galeed::hexform::decode_form(case_id)).ok()?;
    galeed_venue::read::seat_of(&net.wire, eps, chain, venue, &case, seat).ok().and_then(|f| match f.value.face().get(galeed_venue::seat::field::WINDOW_START) {
        Some(Value::Int(x)) => Some(*x),
        _ => None,
    })
}

fn tx_input(net: &Net, eps: &Endpoints, chain: u64, tx: &str, record: Option<&dyn galeed_chain::endpoints::Record>, logs: &[Value]) -> Option<Vec<u8>> {
    if let Some(t) = galeed_scan::scan::proven_transaction(&net.wire, eps, chain, record, logs, tx) {
        return Some(t.input);
    }
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    net.read_value(eps, chain, galeed_scan::scan::TX_METHOD, tx_params(tx), &mut weakest).ok().and_then(|v| galeed_scan::txform::read(&v)).map(|t| t.input)
}

fn tx_params(tx: &str) -> Value {
    Value::Arr(vec![s(tx)])
}

fn txs_ahead(net: &Net, eps: &Endpoints, chain: u64, txs: &[String]) {
    let asks: Vec<galeed_chain::proved::Ask> = txs.iter().map(|t| (galeed_scan::scan::TX_METHOD.to_string(), tx_params(t))).collect();
    galeed_chain::proved::ask_ahead(&net.wire, &eps.of(chain)[..eps.of(chain).len().min(1)], &asks);
}

fn word_in(input: &[u8], word: &str) -> bool {
    <[u8; 32]>::try_from(galeed::hexform::decode_form(word)).is_ok_and(|w| galeed_scan::scan::contained(input, &w))
}

pub fn carry_verdict(entry: Option<&Value>, on: Option<(&str, u64)>) -> Option<&'static str> {
    let Some(e) = entry else { return Some(key::WHY_UNREAD) };
    let kind = str_at(e, galeed::envelope::KEYS[1]).unwrap_or_default();
    if kind != galeed::body::JUDGMENT && kind != galeed::body::RESIGNATION {
        return Some(key::WHY_TYPE);
    }
    let subject = e.get(galeed::envelope::KEYS[5]).and_then(|b| b.get(n::B_SUBJECT_REF));
    let id = subject.and_then(|r| str_at(r, n::B_ID)).map(str::to_ascii_lowercase);
    let seat = subject.and_then(|r| int_at(r, n::B_SEAT)).unwrap_or(0);
    match on {
        Some((case, s)) if id.as_deref() == Some(case.to_ascii_lowercase().as_str()) => (seat != s).then_some(key::WHY_SEAT),
        _ => Some(key::WHY_CASE),
    }
}


pub fn side_columns(report: &Value) -> Option<(usize, usize)> {
    Some((arr_at(report, key::EXCLUDED).len(), arr_at(report, key::DISCARDED).len()))
}


fn last_anchor_ts(report: &Value) -> Option<u64> {
    arr_at(report, n::K_ANCHORED).iter().flat_map(|r| arr_at(r, n::J_ANCHORS).iter().filter_map(|a| int_at(a, n::L_BLOCK_TIMESTAMP))).max()
}

pub fn anchor_age(p: &Profile) -> Option<u64> {
    let (now, last) = (p.now?, last_anchor_ts(p.case.report.as_ref()?)?);
    Some(now.saturating_sub(last))
}

pub fn silent_for(p: &Profile) -> Option<u64> {
    let last = [p.case.report.as_ref().and_then(last_anchor_ts), p.case.latest].into_iter().flatten().max()?;
    Some(p.now?.saturating_sub(last))
}

pub fn archive(p: &Profile) -> Value {
    let report = p.case.report.clone().unwrap_or(Value::Null);
    let head = p.entries().iter().filter_map(|(_, v)| int_at(v, galeed::envelope::KEYS[3])).max();
    let cols = p.case.report.as_ref().and_then(side_columns);
    let (excluded, discarded) = cols.map_or((Value::Null, Value::Null), |(e, d)| (Value::Int(e as u64), Value::Int(d as u64)));
    obj(vec![
        (key::ANCHOR_AGE, anchor_age(p).map_or(Value::Null, Value::Int)),
        (key::DISCARDED, discarded),
        (key::EXCLUDED, excluded),
        (key::HEAD_SEQ, head.map_or(Value::Null, Value::Int)),
        (key::LABEL, report.get(key::LABEL).cloned().unwrap_or(Value::Null)),
        (key::QUESTION, Value::Bool(cols.is_some_and(|(e, d)| e + d > 0))),
    ])
}

fn amanah_versions(entries: &[(String, Value)], guild: Option<&dyn Fn(&str) -> bool>) -> Vec<(u64, String, String, Value)> {
    entries
        .iter()
        .filter(|(_, v)| str_at(v, galeed::envelope::KEYS[1]) == Some(galeed::body::AMANAH))
        .filter_map(|(id, v)| {
            let body = v.get(galeed::envelope::KEYS[5])?.clone();
            let track = body.get(n::B_TRACK).and_then(|t| str_at(t, n::T_POINTER)).map(str::to_string);
            let hit = match (track.as_deref(), guild) {
                (None, None) => true,
                (Some(p), Some(of_guild)) => of_guild(p),
                _ => false,
            };
            if !hit {
                return None;
            }
            Some((int_at(&body, n::B_VERSION).unwrap_or(0), str_at(&body, n::B_TEXT_SHA256).unwrap_or_default().to_string(), id.clone(), body))
        })
        .collect()
}

pub fn double_pub(doc: &Value, personal: &[(u64, String, String, Value)]) -> Option<bool> {
    let (_, _, id, _) = personal.last()?;
    Some(doc_entry(doc).is_some_and(|d| crate::amanah::offers_latest(d, id)))
}


fn doc_entry(doc: &Value) -> Option<&str> {
    doc.get(n::J_AMANAH).and_then(|a| str_at(a, n::J_ENTRY_ID))
}

fn venue_keys(body: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (list, field) in [(crate::amanah::member::VENUES, n::B_CONTRACT), (crate::amanah::member::STANDARDS, n::S_CODE_HASH)] {
        for it in arr_at(body, list) {
            if let Some(k) = str_at(it, field) {
                let chain = int_at(it, n::B_CHAIN_ID).unwrap_or(0);
                let at = k.to_ascii_lowercase();
                out.push(format!("{chain}:{at}"));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

pub fn amanah_region(p: &Profile, guild_addr: &str, chains: &[u64], logs: &ro::Logs) -> Value {
    let entries = p.entries();
    let personal = amanah_versions(&entries, None);
    let at = ro::resolve_identity(logs, &canon(guild_addr)).final_addr;
    let of_guild = galeed_cli::v4::guild_pointer_test(chains.to_vec(), logs, &at);
    let guild = amanah_versions(&entries, Some(&of_guild));
    let row = |(v, t, id, _): &(u64, String, String, Value)| obj(vec![(key::ENTRY, s(id)), (key::TEXT, s(t)), (key::VERSION, Value::Int(*v))]);
    let (diff, added, removed) = match personal.len() {
        0 | 1 => (Vec::new(), Vec::new(), Vec::new()),
        k => {
            let (a, b) = (&personal[k - 2].3, &personal[k - 1].3);
            let names = |x: &Value| -> Vec<(String, Value)> {
                match x {
                    Value::Obj(m) => m.clone(),
                    _ => Vec::new(),
                }
            };
            let (ma, mb) = (names(a), names(b));
            let mut changed: Vec<String> = mb.iter().filter(|(k2, v)| ma.iter().find(|(x, _)| x == k2).map(|(_, w)| w) != Some(v)).map(|(k2, _)| k2.clone()).collect();
            changed.extend(ma.iter().filter(|(k2, _)| !mb.iter().any(|(x, _)| x == k2)).map(|(k2, _)| k2.clone()));
            changed.sort();
            let (va, vb) = (venue_keys(a), venue_keys(b));
            (changed, vb.iter().filter(|x| !va.contains(x)).cloned().collect(), va.iter().filter(|x| !vb.contains(x)).cloned().collect())
        }
    };
    let dp = p.case.docs.last().and_then(|d| double_pub(d, &personal));
    obj(vec![
        (key::CURRENT, personal.last().map_or(Value::Null, row)),
        (key::DIFF, Value::Arr(diff.iter().map(|x| s(x)).collect())),
        (key::DOUBLE_PUB, dp.map_or(Value::Null, Value::Bool)),
        (key::GUILD_TRACK, guild.last().map_or(Value::Null, row)),
        (key::HISTORY, Value::Arr(personal.iter().map(row).collect())),
        (key::VENUES_ADDED, Value::Arr(added.iter().map(|x| s(x)).collect())),
        (key::VENUES_REMOVED, Value::Arr(removed.iter().map(|x| s(x)).collect())),
    ])
}

fn held(p: &Profile) -> impl Iterator<Item = (&Seat, Option<u64>)> {
    p.seats.iter().enumerate().map(|(i, (_, x))| (x, p.starts.get(i).copied().flatten()))
}

fn in_flight(seat: &Seat) -> bool {
    seat.state_name == STATES[0] || seat.state_name == STATES[1]
}

pub fn ruling_window(seat: &Seat) -> bool {
    seat.state_name == STATES[1] && seat.window_end != 0
}

pub fn near_window(seat: &Seat, now: u64, near: u64) -> bool {
    ruling_window(seat) && galeed_chain::chaintime::window_open(now, seat.window_end) && seat.window_end - now <= near
}


pub fn overdue(seat: &Seat, now: u64) -> bool {
    ruling_window(seat) && !galeed_chain::chaintime::window_open(now, seat.window_end)
}

pub fn watch_region(p: &Profile, near: u64) -> Value {
    let mut venues: Vec<(String, Vec<crate::case_seats::Case>)> = Vec::new();
    for (i, seat) in &p.seats {
        if in_flight(seat) {
            let case = crate::case_seats::case(i.chain_id, seat.venue_at(i), &seat.case_id);
            match venues.iter_mut().find(|(x, _)| *x == case.1) {
                Some(row) => row.1.push(case),
                None => venues.push((case.1.clone(), vec![case])),
            }
        }
    }
    let case_row = |seat: &Seat| obj(vec![(key::CASE, s(&seat.case_id)), (key::WINDOW_END, Value::Int(seat.window_end))]);
    let (near_rows, over_rows) = match p.now {
        Some(now) => (
            Value::Arr(ruling_now(p).filter(|x| near_window(x, now, near)).map(case_row).collect()),
            Value::Arr(overdue_now(p).map(case_row).collect()),
        ),
        None => (Value::Null, Value::Null),
    };
    let disputed = held(p).filter(|(x, st)| disputed_ever(x, *st)).count();
    let unread = held(p).filter(|(_, st)| st.is_none()).count();
    let apart: Vec<Value> = quotes_apart(p).map(|x| s(&x.case_id)).collect();
    let by = [(key::QUOTES_APART, (!apart.is_empty()).then_some(Value::Arr(apart))), (key::QUOTES_UNREAD, Some(quotes_unread(p)).filter(|n| *n > 0).map(|n| Value::Int(n as u64)))];
    let mut face = vec![
        (key::DISPUTED, Value::Int(disputed as u64)),
        (key::STARTS_UNREAD, Value::Int(unread as u64)),
        (key::IN_FLIGHT, Value::Obj(venues.into_iter().map(|(v, c)| (v, Value::Int(crate::case_seats::count(c) as u64))).collect())),
        (key::LAPSED, Value::Arr(lapsed(p).map(|x| s(&x.case_id)).collect())),
        (key::NEAR, near_rows),
        (key::OVERDUE, over_rows),
        (key::SEATS, Value::Int(p.seats.len() as u64)),
        (key::UNQUERIED, Value::Int(p.unqueried as u64)),
    ];
    face.extend(by.into_iter().filter_map(|(k, v)| Some((k, v?))));
    face.sort_by_key(|(k, _)| *k);
    obj(face)
}

fn disputed_ever(seat: &Seat, start: Option<u64>) -> bool {
    seat.state_name == STATES[1] || seat.state_name == STATES[2] || (seat.accepted != 0 && start.is_some_and(|x| x != 0))
}

pub fn resign_form(seat: &Seat, start: Option<u64>, pool_word: Option<&str>) -> &'static str {
    if seat.accepted == 0 {
        return if pool_word.is_some_and(|w| w.eq_ignore_ascii_case(&seat.amanah_hash)) { key::RESIGN_DRAW } else { key::RESIGN_ORDER };
    }
    match start {
        Some(0) => key::RESIGN_BEFORE,
        Some(_) => key::RESIGN_DURING,
        None => key::RESIGN_UNREAD,
    }
}


pub fn identity_region(p: &Profile) -> Value {
    let pool_word = p.pool_word.as_deref();
    let entries = p.entries();
    let body_of = |v: &Value| v.get(galeed::envelope::KEYS[5]).cloned().unwrap_or(Value::Null);
    let successions: Vec<Value> = entries
        .iter()
        .map(|(_, v)| v)
        .filter(|v| str_at(v, galeed::envelope::KEYS[1]) == Some(galeed::body::SUCCESSION))
        .map(|v| {
            let b = body_of(v);
            obj(vec![(key::KIND, b.get(n::T_KIND).cloned().unwrap_or(Value::Null)), (key::TO, b.get(n::B_TO).cloned().unwrap_or(Value::Null))])
        })
        .collect();
    let resignations: Vec<Value> = entries
        .iter()
        .map(|(_, v)| v)
        .filter(|v| str_at(v, galeed::envelope::KEYS[1]) == Some(galeed::body::RESIGNATION))
        .map(|v| {
            let b = body_of(v);
            let case = b.get(n::B_SUBJECT_REF).and_then(|r| str_at(r, n::B_ID)).unwrap_or_default().to_string();
            let form = held(p).find(|(x, _)| x.case_id.eq_ignore_ascii_case(&case) && x.state_name == STATES[3]).map(|(x, st)| resign_form(x, st, pool_word));
            obj(vec![(key::CASE, s(&case)), (key::CATEGORY, b.get(n::B_CATEGORY).cloned().unwrap_or(Value::Null)), (key::FORM, form.map_or(Value::Null, s))])
        })
        .collect();
    let keys: Vec<String> = p.case.keys.clone();
    let registry: Vec<Value> = p
        .case
        .logs
        .as_ref()
        .map(|logs| {
            logs.declarations
                .iter()
                .filter(|d| keys.contains(&d.emitter))
                .map(|d| obj(vec![(key::FROM, s(&d.emitter)), (key::TO, s(&d.to))]))
                .collect()
        })
        .unwrap_or_default();
    obj(vec![(key::REGISTRY, Value::Arr(registry)), (key::RESIGNATIONS, Value::Arr(resignations)), (key::SUCCESSIONS, Value::Arr(successions))])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sum {
    pub chain: u64,
    pub token: String,
    pub of: Key,
    pub units: u128,
}

pub fn amounts_on(p: &Profile) -> Vec<Sum> {
    let mut sums: Vec<Sum> = Vec::new();
    for (item, seat) in &p.seats {
        let Some(a) = seat.amount.value() else { continue };
        let of = crate::standards::amount_words(&seat.code, seat.rungs);
        match sums.iter_mut().find(|s| s.chain == item.chain_id && s.of == of && s.token.eq_ignore_ascii_case(&seat.token)) {
            Some(r) => r.units = r.units.saturating_add(a),
            None => sums.push(Sum { chain: item.chain_id, token: seat.token.to_ascii_lowercase(), of, units: a }),
        }
    }
    sums
}

fn amount_of(k: Key) -> Option<&'static str> {
    match k {
        Key::AmountDepositBond => Some("deposit"),
        Key::AmountClaimed => Some("claimed"),
        _ => None,
    }
}

pub fn numbers(p: &Profile) -> Value {
    let mut sums: Vec<(String, Key, u128)> = Vec::new();
    let mut unread: u64 = 0;
    for (_, seat) in &p.seats {
        let Some(a) = seat.amount.value() else {
            unread += 1;
            continue;
        };
        let of = crate::standards::amount_words(&seat.code, seat.rungs);
        match sums.iter_mut().find(|(t, k, _)| t.eq_ignore_ascii_case(&seat.token) && *k == of) {
            Some(r) => r.2 = r.2.saturating_add(a),
            None => sums.push((seat.token.to_ascii_lowercase(), of, a)),
        }
    }
    let row = |(t, k, a): (String, Key, u128)| obj([vec![(key::AMOUNT, s(&a.to_string()))], amount_of(k).map(|w| (key::AMOUNT_OF, s(w))).into_iter().collect(), vec![(key::TOKEN, s(&t))]].concat());
    obj(vec![
        (key::AMOUNTS, Value::Arr(sums.into_iter().map(row).collect())),
        (key::CASES, Value::Int(crate::case_seats::count(p.seats.iter().map(|(i, x)| crate::case_seats::case(i.chain_id, x.venue_at(i), &x.case_id))) as u64)),
        (key::AMOUNTS_UNREAD, Value::Int(unread)),
    ])
}

#[derive(Clone, Debug, PartialEq)]
pub struct Signal {
    pub judge: String,
    pub kind: &'static str,
    pub name: &'static str,
    pub value: Value,
}

impl Signal {
    pub fn face(&self) -> Value {
        obj(vec![(n::K_JUDGE, s(&self.judge)), (n::K_KIND, s(self.kind)), (n::K_NAME, s(self.name)), (n::K_VALUE, self.value.clone())])
    }
}

pub fn signals(p: &Profile) -> Vec<Signal> {
    let pool_word = p.pool_word.as_deref();
    let judge = p.final_addr();
    let mut out = Vec::new();
    let mut push = |kind: &'static str, name: &'static str, value: Value| out.push(Signal { judge: judge.clone(), kind, name, value });
    if let Some(l) = p.case.report.as_ref().and_then(|r| r.get(key::LABEL)).cloned() {
        push(n::KIND_REMINDER, n::SIGNAL_AUDIT_LABEL, l);
    }
    push(n::KIND_REMINDER, n::SIGNAL_LAPSES, Value::Int(lapsed(p).count() as u64));
    if let Some(a) = anchor_age(p) {
        push(n::KIND_REMINDER, n::SIGNAL_ANCHOR_AGE, Value::Int(a));
    }
    if p.now.is_some() {
        push(n::KIND_REMINDER, key::S_OVERDUE, Value::Int(overdue_now(p).count() as u64));
    }
    for form in RESIGN_FORMS {
        let c = held(p).filter(|(x, st)| x.state_name == STATES[3] && resign_form(x, *st, pool_word) == form).count();
        push(n::KIND_REMINDER, form, Value::Int(c as u64));
    }
    let disputed = held(p).filter(|(x, st)| disputed_ever(x, *st)).count();
    push(n::KIND_REMINDER, key::S_DISPUTE_RATE, s(&format!("{disputed}/{}", p.seats.len())));
    push(n::KIND_NUMBER, n::SIGNAL_SEATS, Value::Int(p.seats.len() as u64));
    push(n::KIND_NUMBER, key::S_AMOUNT, numbers(p).get(key::AMOUNTS).cloned().unwrap_or(Value::Null));
    out
}

pub fn sortable(kind: &str) -> bool {
    kind == n::KIND_REMINDER
}


pub fn kind_of(name: &str) -> &'static str {
    if name == n::SIGNAL_SEATS || name == key::S_AMOUNT { n::KIND_NUMBER } else { n::KIND_REMINDER }
}

pub fn roster_order(profiles: &[Profile], draft: Option<&roster::Draft>) -> Vec<usize> {
    let rank = |p: &Profile| -> (usize, String) {
        let me = roster::written_address(&p.listed);
        let judges = draft.map_or(&[][..], |d| &d.judges[..]);
        let verifiers = draft.map_or(&[][..], |d| &d.verifiers[..]);
        if let Some(i) = judges.iter().position(|j| roster::written_address(&j.addr) == me) {
            return (i, String::new());
        }
        if let Some(i) = verifiers.iter().position(|v| roster::written_address(&v.addr) == me) {
            return (judges.len() + i, String::new());
        }
        (judges.len() + verifiers.len(), me)
    };
    let mut idx: Vec<((usize, String), usize)> = profiles.iter().enumerate().map(|(i, p)| (rank(p), i)).collect();
    idx.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    idx.into_iter().map(|(_, i)| i).collect()
}

pub fn in_roster_order<'a>(profiles: &'a [Profile], draft: Option<&roster::Draft>) -> impl Iterator<Item = &'a Profile> {
    roster_order(profiles, draft).into_iter().map(move |i| &profiles[i])
}

pub fn sort_by<T>(rows: &mut [T], name: &str, sig: impl Fn(&T) -> &[Signal]) -> bool {
    if !sortable(kind_of(name)) {
        return false;
    }
    let rank = |row: &T| -> (bool, u64, String) {
        match sig(row).iter().find(|x| x.name == name).map(|x| &x.value) {
            Some(Value::Int(v)) => (false, *v, String::new()),
            Some(Value::Str(t)) => (false, t.split('/').next().and_then(|a| a.parse().ok()).unwrap_or(0), t.clone()),
            _ => (true, 0, String::new()),
        }
    };
    rows.sort_by(|a, b| rank(b).cmp(&rank(a)));
    true
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Board {
    pub seats: usize,
    pub labels: Vec<(String, usize)>,
    pub lapses: usize,
    pub apart: usize,
    pub near: Option<usize>,
    pub successions: Option<usize>,
    pub complaints: (usize, usize),
    pub verifiers: Vec<(String, Option<u64>)>,
}

pub fn label_counts(profiles: &[Profile]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for p in profiles {
        let l = p.case.report.as_ref().and_then(|r| str_at(r, key::LABEL)).unwrap_or(key::UNAUDITED).to_string();
        match out.iter_mut().find(|(x, _)| *x == l) {
            Some(r) => r.1 += 1,
            None => out.push((l, 1)),
        }
    }
    out.sort();
    out
}


pub fn now_of(profiles: &[Profile]) -> Option<u64> {
    profiles.iter().find_map(|p| p.now)
}

pub const UNREAD: &str = "quality-unread";

pub fn ledger_at(data: &std::path::Path, guild: &str, judges: &[crate::roster::Judge], chain_now: Option<u64>) -> Result<Option<Vec<Value>>, String> {
    chain_now.map(|t| crate::panel::ledger_rows(data, guild, judges, t)).transpose()
}

pub fn pool_pointer(data: &std::path::Path, account: &str, chain: u64) -> Result<String, String> {
    let at = crate::roster::on_chain(data, account, None)?;
    Ok(galeed_roster::pointer_string(chain, &crate::roster::written_address(&at)))
}

pub fn profiles_on(wire: &crate::publish::Wire, pointer: &str, who: &[String], chains: &[u64], others: &[crate::publish::Wire]) -> Vec<Profile> {
    profiles_held(wire, pointer, who, chains, others).0
}

pub fn other_lines(data: &std::path::Path, guild: &str, chain: u64) -> Vec<crate::publish::Wire> {
    crate::panel::guild_chains(data, guild, chain).into_iter().filter(|c| *c != chain).map(|c| crate::endpoints::read_line(data, guild, c)).collect()
}

fn unaudited(p: &Profile) -> Option<String> {
    (p.case.ledger.is_none() && !p.case.no_ledger).then(|| p.says.clone().unwrap_or_else(|| crate::publish::CHAIN_UNREAD.to_string()))
}

fn off_on(p: &mut Profile, chain: u64, why: String) {
    if !p.off.iter().any(|(c, _)| *c == chain) {
        p.off.push((chain, why));
    }
}

fn found_beside(heads: &mut [Result<Head, Profile>], w: &crate::publish::Wire) {
    let chain = w.chain_id;
    for h in heads.iter_mut() {
        let p = h.as_mut().map_or_else(|p| p, |h| &mut h.p);
        if let Some(why) = unaudited(p) {
            off_on(p, chain, why);
        }
    }
    let mut ready: Vec<&mut Head> = heads.iter_mut().filter_map(|h| h.as_mut().ok()).filter(|h| h.subs.iter().any(|i| i.chain_id == chain)).collect();
    if ready.is_empty() {
        return;
    }
    let off = |ready: &mut Vec<&mut Head>, why: &str| ready.iter_mut().for_each(|h| off_on(&mut h.p, chain, why.to_string()));
    let line = crate::publish::Line::Wire(w);
    let (ahead, eps) = match line.open(chain) {
        Ok(x) => x,
        Err(why) => return off(&mut ready, &why),
    };
    let now = match crate::chaintime::ChainNow::read_said(&ahead.wire, &eps, chain) {
        Ok(now) => now,
        Err(why) => return off(&mut ready, &why),
    };
    let who: Vec<(&[String], &[Item])> = ready.iter().map(|h| (h.keys.as_slice(), h.subs.as_slice())).collect();
    crate::publish::discovery_ahead(&ahead, &eps, chain, &who);
    for h in ready {
        let (net, eps) = match line.open(chain) {
            Ok(x) => x,
            Err(why) => {
                off_on(&mut h.p, chain, why);
                continue;
            }
        };
        let case = std::mem::take(&mut h.p.case);
        let mut there = Head { p: Profile { listed: h.p.listed.clone(), case, ..Profile::default() }, net, eps, record: h.record.clone(), keys: h.keys.clone(), subs: h.subs.clone(), now: Some(Ok(now)), carried: None, asked: Vec::new() };
        profile_found(&mut there, chain);
        profile_carried(&mut there, chain);
        let got = there.p;
        h.p.case = got.case;
        h.p.seats.extend(got.seats);
        h.p.starts.extend(got.starts);
        h.p.carried.extend(got.carried);
        if got.unqueried > 0 || got.says.is_some() {
            off_on(&mut h.p, chain, got.says.unwrap_or_else(|| crate::publish::CHAIN_UNREAD.to_string()));
        }
    }
}

pub fn profiles_held(wire: &crate::publish::Wire, pointer: &str, who: &[String], chains: &[u64], others: &[crate::publish::Wire]) -> (Vec<Profile>, Result<galeed_cli::v7::Pool, String>) {
    let line = crate::publish::Line::Wire(wire);
    let chain = wire.chain_id;
    let mut profiles: Vec<Profile> = {
        let members: Vec<String> = who.iter().map(|a| canon(a)).collect();
        let _round = galeed_chain::phase::open();
        let shared = Shared::read(&line, chain, &wire.registry, pointer, &members).ok();
        galeed_scan::scan::expect(shared.as_ref().map_or(&members, |s| &s.order));
        let mut heads: Vec<Result<Head, Profile>> = who.iter().map(|a| profile_head(&line, chain, &wire.registry, pointer, a, shared.as_ref())).collect();
        let ready = |heads: &[Result<Head, Profile>]| heads.iter().position(Result::is_ok);
        if let Some(first) = ready(&heads) {
            let Ok(h) = &heads[first] else { unreachable!() };
            let who: Vec<(&[String], &[Item])> = heads.iter().filter_map(|h| h.as_ref().ok()).map(|h| (h.keys.as_slice(), h.subs.as_slice())).collect();
            crate::publish::discovery_ahead(&h.net, &h.eps, chain, &who);
        }
        for h in heads.iter_mut().filter_map(|h| h.as_mut().ok()) {
            profile_found(h, chain);
        }
        if let Some(first) = ready(&heads) {
            let at = |h: &Head| shared.as_ref().and_then(|s| s.order.iter().position(|a| *a == canon(&h.p.listed))).unwrap_or(usize::MAX);
            let mut ready_at: Vec<usize> = (0..heads.len()).filter(|i| heads[*i].is_ok()).collect();
            ready_at.sort_by_key(|i| heads[*i].as_ref().map_or(usize::MAX, at));
            let Ok(h) = &heads[first] else { unreachable!() };
            let members: Vec<&Profile> = ready_at.iter().filter_map(|i| heads[*i].as_ref().ok()).map(|h| &h.p).collect();
            let read = carried_read(&h.net.wire, &h.eps, chain, &members);
            for (i, got) in ready_at.into_iter().zip(read) {
                if let (Ok(h), Some((logs, asked))) = (&mut heads[i], got) {
                    h.carried = Some(logs);
                    h.asked = asked;
                }
            }
        }
        if let Some(first) = ready(&heads) {
            let Ok(h) = &heads[first] else { unreachable!() };
            let members: Vec<&Head> = heads.iter().filter_map(|h| h.as_ref().ok()).collect();
            carried_txs_ahead(&h.net, &h.eps, chain, &members);
        }
        for h in heads.iter_mut().filter_map(|h| h.as_mut().ok()) {
            profile_carried(h, chain);
        }
        for w in others {
            found_beside(&mut heads, w);
        }
        heads.into_iter().map(|h| h.map_or_else(|p| p, |h| h.p)).collect()
    };
    let copies = |p: &Profile| p.case.ledger.as_ref().map(|(entries, _)| copies_of(entries)).unwrap_or_default();
    let pool = line.open(chain).and_then(|(net, eps)| {
        let all: Vec<String> = profiles.iter().flat_map(copies).collect();
        galeed_cli::v7::Pool::read_held(&net, &eps, chain, &wire.registry, pointer, &all).map_err(|face| crate::publish::says_of(&face))
    });
    if let Ok(pool) = &pool {
        for p in &mut profiles {
            p.held = Some(copies(p).into_iter().filter(|c| pool.holds(chains, c)).collect());
        }
    }
    crate::guildaudit::overlay(&mut profiles, wire);
    profiles.iter_mut().for_each(weigh);
    (profiles, pool)
}

pub fn copies_of(entries: &[Vec<u8>]) -> Vec<String> {
    galeed_cli::v7::versions_of(entries).into_iter().map(|v| v.track).filter(|t| t != galeed_cli::names::TRACK_PERSONAL).collect()
}

pub fn board(data: &std::path::Path, guild: &str, draft: &roster::Draft, profiles: &[Profile], watch: Option<&[Value]>, now: Option<u64>, near: u64) -> Result<Board, String> {
    let complaints = crate::complaints::book(data, guild)?;
    let open = complaints.iter().filter(|c| c.disposition.is_empty()).count();
    let subs = crate::panel::subs(data, guild)?;
    Ok(Board {
        seats: draft.judges.len(),
        labels: label_counts(profiles),
        lapses: profiles.iter().map(|p| lapsed(p).count()).sum(),
        apart: profiles.iter().map(|p| quotes_apart(p).filter(|x| x.state_name == STATES[4]).count()).sum(),
        near: now.map(|now| profiles.iter().map(|p| ruling_now(p).filter(|x| near_window(x, now, near)).count()).sum()),
        successions: watch.map(|rows| rows.iter().filter(|r| str_at(r, crate::tenure::key::STATE) == Some(crate::tenure::STATE_OPEN)).count()),
        complaints: (open, complaints.len() - open),
        verifiers: {
            let rows = ledger_at(data, guild, &draft.judges, now)?;
            subs.iter()
                .filter(|x| x.released.is_none())
                .map(|x| {
                    let a = roster::written_address(&x.addr);
                    let keys = crate::panel::verifier_keys(data, guild, &a)?;
                    let busy = rows.as_ref().map(|rows| {
                        rows.iter().find(|r| str_at(r, crate::panel::key::VERIFIER).is_some_and(|v| keys.contains(&v.to_ascii_lowercase()))).and_then(|r| int_at(r, crate::panel::key::IN_FLIGHT)).unwrap_or(0)
                    });
                    Ok((a, busy))
                })
                .collect::<Result<_, String>>()?
        },
    })
}

impl Board {
    pub fn lapses_note(&self) -> String {
        if self.apart == 0 { String::new() } else { crate::lang::fill1(crate::lang::Key::QualityQuotesApart, &self.apart.to_string()) }
    }

    pub fn face(&self) -> Value {
        let mut face = vec![
            (crate::complaints::key::CLOSED, Value::Int(self.complaints.1 as u64)),
            (key::LABELS, Value::Obj(self.labels.iter().map(|(l, c)| (l.clone(), Value::Int(*c as u64))).collect())),
            (key::LAPSED, Value::Int(self.lapses as u64)),
            (key::NEAR, self.near.map_or(Value::Null, |n| Value::Int(n as u64))),
            (crate::complaints::key::OPEN, Value::Int(self.complaints.0 as u64)),
            (key::SEATS, Value::Int(self.seats as u64)),
            (key::SUCCESSIONS, self.successions.map_or(Value::Null, |n| Value::Int(n as u64))),
            (key::VERIFIERS, Value::Obj(self.verifiers.iter().map(|(a, c)| (a.clone(), c.map_or(Value::Null, Value::Int))).collect())),
        ];
        if self.apart > 0 {
            face.push((key::QUOTES_APART, Value::Int(self.apart as u64)));
            face.sort_by_key(|(k, _)| *k);
        }
        obj(face)
    }
}

pub fn roster_members(draft: &roster::Draft) -> Vec<Judge> {
    draft.judges.clone()
}

#[derive(Clone, Debug, Default)]
pub struct Desk {
    pub profiles: Vec<Profile>,
    pub candidate: String,
    pub sort: Option<String>,
    pub open: Option<usize>,
    pub says: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failing_on_a_quote_not_his_is_left_out_by_name_and_one_not_compared_still_counts() {
        let lapse = |n: u8| (Item::default(), Seat { case_id: format!("0x{n}"), state_name: STATES[4].into(), ..Seat::default() });
        let late = |n: u8| (Item::default(), Seat { case_id: format!("0x{n}"), state_name: STATES[1].into(), window_end: 5, ..Seat::default() });
        let mut p = Profile { now: Some(1_000), seats: vec![lapse(1), lapse(2), lapse(3), late(4), late(5)], quotes: vec![Locked::Own, Locked::Apart, Locked::Unproven, Locked::Apart, Locked::Own], ..Profile::default() };
        p.starts = vec![None; 5];
        let ids = |v: &Value, k: &str| arr_at(v, k).iter().map(|x| x.as_str().map(str::to_string).or_else(|| str_at(x, key::CASE).map(str::to_string)).unwrap_or_default()).collect::<Vec<_>>();
        let w = watch_region(&p, 0);
        assert_eq!((ids(&w, key::LAPSED), ids(&w, key::OVERDUE), ids(&w, key::QUOTES_APART)), (vec!["0x1".to_string(), "0x3".into()], vec!["0x5".into()], vec!["0x2".into(), "0x4".into()]), "victim: a member marked for contracts he never offered");
        assert_eq!(w.get(key::QUOTES_UNREAD), Some(&Value::Int(1)), "one not compared is counted and said so");
        let count = |name: &str| signals(&p).into_iter().find(|x| x.name == name).map(|x| x.value);
        assert_eq!((count(n::SIGNAL_LAPSES), count(key::S_OVERDUE)), (Some(Value::Int(2)), Some(Value::Int(1))));
        let soon = |n: u8| (Item::default(), Seat { case_id: format!("0x{n}"), state_name: STATES[1].into(), window_end: 1_050, ..Seat::default() });
        let near = Profile { now: Some(1_000), seats: vec![soon(6), soon(7), soon(8)], quotes: vec![Locked::Apart, Locked::Own, Locked::Unproven], starts: vec![None; 3], ..Profile::default() };
        assert_eq!(ids(&watch_region(&near, 100), key::NEAR), ["0x7", "0x8"], "victim: a guild told a member is about to miss a ruling on terms he never offered");
        assert_eq!(crate::silence::warnings(&near, crate::silence::Options::default()).iter().map(|w| w.case.clone()).collect::<Vec<_>>(), ["0x7", "0x8"], "nor is it warned of his silence there");
        let unread = Profile { quotes: Vec::new(), ..p.clone() };
        assert_eq!((ids(&watch_region(&unread, 0), key::LAPSED).len(), quotes_unread(&unread), quotes_apart(&unread).count()), (3, 5, 0), "his ledger not read: all counted, all said");
        weigh(&mut p);
        assert!(p.quotes.iter().all(|x| *x == Locked::Unproven), "no ledger in hand compares nothing");
    }

    #[test]
    fn a_copy_taken_from_the_guild_on_another_network_is_weighed_by_the_guilds_covenant() {
        let guild = "0x00000000000000000000000000000000000000b2";
        let quote = |fee: &str| {
            let mut q = crate::amanah::Quote::blank(&crate::amanah::quote_key(1, "0xaa", Some("0xtok")), "(uint256 fee)");
            q.cells = vec![fee.into()];
            let b = q.encode().unwrap();
            (galeed::hexform::encode(&b), galeed::hexform::encode(&galeed::cryptox::keccak256(&b)))
        };
        let quotes = |hex: &str| obj(vec![(crate::amanah::quote_key(1, "0xaa", Some("0xtok")).as_str(), s(hex))]);
        let ((now, now_hash), (_, other_hash), (old, _)) = (quote("7"), quote("9"), quote("5"));
        let covenant = Some((format!("galeed:guild:1:{guild}"), quotes(&now)));
        let copy = galeed_cli::v3::Version { entry_id: "0xe1".into(), text_sha256: format!("0x{}", "11".repeat(32)), version: Value::Int(1), track: format!("galeed:guild:10:{guild}"), quotes: quotes(&old), standards: Vec::new() };
        let on = |hash: &str| weighed_on(std::slice::from_ref(&copy), covenant.as_ref(), &(Item { chain_id: 1, contract: "0xaa".into(), ..Item::default() }, Seat { amanah_hash: copy.text_sha256.clone(), token: "0xtok".into(), state_name: STATES[4].into(), read: galeed_venue::seat::Seat { quote_hash: hash.into(), ..Default::default() }, ..Seat::default() }));
        assert_eq!((on(&other_hash), on(&now_hash)), (Locked::Apart, Locked::Own), "victim: a member marked for a contract he never offered, his copy taken where the guild publishes on two networks");
    }

    #[test]
    fn the_silence_age_takes_the_later_of_the_audit_and_the_fast_reading() {
        let report = |ts: u64| Value::Obj(vec![(n::K_ANCHORED.into(), Value::Arr(vec![Value::Obj(vec![(n::J_ANCHORS.into(), Value::Arr(vec![Value::Obj(vec![(n::L_BLOCK_TIMESTAMP.into(), Value::Int(ts))])]))])]))]);
        let mut p = Profile { now: Some(1_000), ..Profile::default() };
        p.case.report = Some(report(100));
        p.case.latest = Some(900);
        assert_eq!(silent_for(&p), Some(100), "快读读到的锚晚于旧审计:按快读的");
        p.case.latest = Some(50);
        assert_eq!(silent_for(&p), Some(900), "审计的末锚更晚:按审计的");
        p.case.latest = None;
        assert_eq!(silent_for(&p), Some(900), "没有快读的数:按审计的");
        p.case.report = None;
        assert_eq!(silent_for(&p), None, "两样都没有:不出数");
        p.case.latest = Some(400);
        assert_eq!(silent_for(&p), Some(600), "只有快读的数");
    }

    #[test]
    fn u3_the_carried_question_does_not_grow_with_the_members() {
        let member = |n: usize, keys: usize| {
            let mut p = Profile { listed: format!("0x{n:040x}"), ..Profile::default() };
            p.case.keys = (0..keys).map(|k| format!("0x{:040x}", n * 100 + k)).collect();
            p.seats = vec![(Item::default(), Seat { block: Some(10 + n as u64), ..Seat::default() })];
            p
        };
        for n in [2usize, 20] {
            let ms: Vec<Profile> = (1..=n).map(|i| member(i, 1)).collect();
            let (groups, of) = carried_groups(&ms.iter().collect::<Vec<_>>());
            assert_eq!(groups.len(), 1, "{n} members");
            assert_eq!(groups[0].0.len(), n);
            assert_eq!(groups[0].1, 11, "the earliest seat of the group");
            assert!(of.iter().all(|g| *g == Some(0)));
        }
        let ms: Vec<Profile> = (1..=33).map(|i| member(i, 1)).collect();
        let (groups, _) = carried_groups(&ms.iter().collect::<Vec<_>>());
        assert_eq!(groups.iter().map(|g| g.0.len()).collect::<Vec<_>>(), vec![galeed_chain::scan::SUBJECT_GROUP, 1]);
        let mut ms: Vec<Profile> = (1..=31).map(|i| member(i, 1)).collect();
        ms.push(member(40, 2));
        ms.push(Profile { listed: "0x00000000000000000000000000000000000000ff".into(), ..Profile::default() });
        let (groups, of) = carried_groups(&ms.iter().collect::<Vec<_>>());
        assert_eq!(groups.iter().map(|g| g.0.len()).collect::<Vec<_>>(), vec![31, 2], "a member's two keys stay together");
        assert_eq!(of[31], Some(1));
        assert_eq!(of[32], None, "no seat, no question");
        let topic = |k: &str| galeed_venue::read::address_topic(k).unwrap();
        let log = |k: &str| Value::Obj(vec![("topics".into(), Value::Arr(vec![Value::Str("0x01".into()), Value::Str(topic(k))]))]);
        let (a, b, stranger) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000b2", "0x00000000000000000000000000000000000000c3");
        let asked = vec![topic(a), topic(b)];
        let logs = vec![log(a), log(b)];
        let (mine, stray) = carried_mine(&logs, &[topic(a)], &asked);
        assert_eq!((mine.len(), stray), (1, false), "the other member's anchor is not this judge's");
        let with_stranger = vec![log(a), log(stranger)];
        let (mine, stray) = carried_mine(&with_stranger, &[topic(a)], &asked);
        assert_eq!((mine.len(), stray), (1, true), "a key not asked says the answer was not this question's");
    }

    #[test]
    fn the_carried_log_questions_counted_on_nodes_do_not_grow_with_seats_or_members() {
        use galeed_chain::rpc::{Ask, Batched, Endpoint, Trouble};
        use galeed_chain::wire::W;
        use std::sync::{Arc, Mutex};
        struct Counting(String, Arc<Mutex<usize>>);
        fn answer(m: &str) -> Result<W, Trouble> {
            let text = match m {
                "eth_blockNumber" => "\"0x100\"",
                "eth_chainId" => "\"0x7a69\"",
                "eth_getLogs" => "[]",
                _ => "null",
            };
            galeed_chain::wire::parse(text.as_bytes()).ok_or(Trouble::Transport(galeed_chain::rpc::Broke::Short))
        }
        impl Endpoint for Counting {
            fn call(&mut self, m: &str, _: &galeed_chain::json::Value) -> Result<W, Trouble> {
                if m == "eth_getLogs" {
                    *self.1.lock().unwrap() += 1;
                }
                answer(m)
            }
            fn call_batch(&mut self, asks: &[Ask<'_>]) -> Option<Result<Batched, Trouble>> {
                *self.1.lock().unwrap() += asks.iter().filter(|(m, _)| *m == "eth_getLogs").count();
                Some(Ok(asks.iter().map(|(m, _)| Some(answer(m))).collect()))
            }
            fn name(&self) -> String {
                self.0.clone()
            }
            fn place(&self) -> String {
                self.0.clone()
            }
        }
        let member = |n: usize, seats: usize| {
            let mut p = Profile { listed: format!("0x{n:040x}"), ..Profile::default() };
            p.case.keys = vec![format!("0x{n:040x}")];
            p.seats = (0..seats).map(|v| (Item { contract: format!("0x{:040x}", 0xee00 + v), ..Item::default() }, Seat { block: Some(10 + v as u64), ..Seat::default() })).collect();
            p
        };
        let count = |members: &[Profile]| {
            galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
            let logs: Vec<Arc<Mutex<usize>>> = vec![Arc::new(Mutex::new(0)), Arc::new(Mutex::new(0))];
            let l = logs.clone();
            let nodes = galeed_chain::endpoints::Nodes::new(move |name| {
                let i = usize::from(name == "y");
                (name.to_string(), Ok(galeed_chain::endpoints::remembering(name, Box::new(Counting(name.to_string(), l[i].clone())))))
            });
            let eps = Endpoints::from_json(br#"{"formatVersion":1,"chains":[{"chainId":31337,"endpoints":["x","y"]}]}"#).unwrap();
            let _a = galeed_chain::action::open(None);
            let read = carried_read(&nodes, &eps, 31337, &members.iter().collect::<Vec<_>>());
            assert!(read.iter().all(|r| matches!(r, Some((Ok(_), _)))), "every member read");
            logs.iter().map(|n| *n.lock().unwrap()).collect::<Vec<usize>>()
        };
        let two = count(&[member(1, 2)]);
        let twenty = count(&[member(1, 20)]);
        assert_eq!(two, twenty, "2 seats and 20 seats ask alike");
        assert_eq!(twenty, vec![1, 1], "one question a node");
        assert_eq!(count(&[member(1, 20), member(2, 20), member(3, 20)]), vec![1, 1], "three members of 20 seats: one group, one question a node");
    }

    #[test]
    fn a_member_that_did_not_read_keeps_what_was_read_before_and_a_whole_reading_replaces_it() {
        let seats = |ids: &[&str]| ids.iter().map(|id| (Item { chain_id: 1, contract: "0xee".into(), ..Item::default() }, Seat { case_id: id.to_string(), ..Seat::default() })).collect::<Vec<_>>();
        let member = |who: &str, ids: &[&str], ledger: bool, unqueried: usize| Profile { listed: who.into(), seats: seats(ids), starts: vec![Some(7); ids.len()], unqueried, says: (unqueried > 0).then(|| "nodes".to_string()), case: Case { ledger: ledger.then(|| (Vec::new(), String::new())), ..Case::default() }, ..Profile::default() };
        let ids = |p: &Profile| p.seats.iter().map(|(_, s)| s.case_id.clone()).collect::<Vec<_>>();
        let was = vec![member("0xa1", &["0x1", "0x2"], true, 0), member("0xb2", &["0x3"], true, 0)];
        let got = landed(&was, Counted(vec![member("0xA1", &[], false, 1), member("0xb2", &["0x4"], true, 0)]));
        assert_eq!((ids(&got[0]), got[0].starts.len(), got[0].whole(), got[0].says.as_deref()), (vec!["0x1".to_string(), "0x2".into()], 2, false, Some("nodes")), "victim: a guild whose cases vanish because one member's node did not answer");
        assert_eq!((ids(&got[1]), got[1].whole()), (vec!["0x4".to_string()], true));
        let part = landed(&was, Counted(vec![member("0xa1", &["0x2", "0x9"], true, 1)]));
        assert_eq!((ids(&part[0]), part[0].starts.len()), (vec!["0x2".to_string(), "0x9".into(), "0x1".into()], 3), "read in part: what was read before is added");
        assert!(ids(&landed(&was, Counted(vec![member("0xa1", &[], true, 0)]))[0]).is_empty(), "read whole and none: none");
    }

    #[test]
    fn a_member_not_audited_is_unread_on_every_added_chain_and_an_audited_one_only_where_its_covenant_points() {
        const HERE: u64 = 1;
        const THERE: u64 = 10;
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let w = |chain: u64| crate::publish::Wire::of_nodes(chain, &["http://127.0.0.1:1", "http://localhost:1"]).with_registry(format!("0x{}", "dd".repeat(20)));
        let head = |who: &str, ledger: bool, no_ledger: bool, says: Option<&str>, on: &[u64]| {
            let (net, eps) = crate::publish::Line::Wire(&w(HERE)).open(HERE).unwrap();
            let case = Case { ledger: ledger.then(|| (Vec::new(), String::new())), no_ledger, ..Case::default() };
            let subs = on.iter().map(|c| Item { chain_id: *c, contract: format!("0x{}", "ee".repeat(20)), ..Item::default() }).collect();
            let seats = vec![(Item { chain_id: HERE, ..Item::default() }, Seat::default())];
            Head { p: Profile { listed: who.into(), case, says: says.map(str::to_string), seats, ..Profile::default() }, net, eps, record: None, keys: vec![format!("0x{}", "a1".repeat(20))], subs, now: None, carried: None, asked: Vec::new() }
        };
        let not_read = "no-audit-this-round:reading=unavailable:what=logs";
        let mut heads: Vec<Result<Head, Profile>> = vec![
            Ok(head("unaudited", false, false, Some(not_read), &[HERE])),
            Ok(head("unaudited-naming", false, false, Some(not_read), &[HERE, THERE])),
            Err(Profile { listed: "unresolved".into(), says: Some("nodes".into()), ..Profile::default() }),
            Ok(head("audited", true, false, None, &[HERE])),
            Ok(head("no-ledger-yet", false, true, Some(n::EXCLUDE_NO_LINEAGE), &[HERE])),
        ];
        found_beside(&mut heads, &w(THERE));
        let off: Vec<(String, Vec<(u64, String)>, usize)> = heads.into_iter().map(|h| h.map_or_else(|p| p, |h| h.p)).map(|p| (p.listed, p.off, p.seats.len())).collect();
        let unread = |why: &str| vec![(THERE, why.to_string())];
        assert_eq!(off[0], ("unaudited".to_string(), unread(not_read), 1), "victim: a guild that lets a member go because its cases on the added chain look like none");
        assert_eq!(off[1], ("unaudited-naming".to_string(), unread(not_read), 1), "one line a chain");
        assert_eq!(off[2], ("unresolved".to_string(), unread("nodes"), 0));
        assert_eq!(off[3], ("audited".to_string(), Vec::new(), 1), "victim: a guild told a chain was not read where its member has no venue");
        assert_eq!(off[4], ("no-ledger-yet".to_string(), Vec::new(), 1), "read, and it keeps no ledger");
    }

    #[test]
    fn the_carried_transactions_asked_do_not_grow_with_the_registry_anchors() {
        let (key, venue, registry) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000ee", "0x00000000000000000000000000000000000000dd");
        let mut p = Profile { listed: key.into(), ..Profile::default() };
        p.case.keys = vec![key.into()];
        p.seats = vec![(Item { contract: venue.into(), ..Item::default() }, Seat { block: Some(10), ..Seat::default() })];
        let topic = galeed_venue::read::address_topic(key).unwrap();
        let log = |at: &str, block: u64, n: u64| {
            Value::Obj(vec![
                ("address".into(), Value::Str(at.into())),
                ("blockNumber".into(), Value::Str(format!("0x{block:x}"))),
                ("topics".into(), Value::Arr(vec![Value::Str("0x01".into()), Value::Str(topic.clone())])),
                ("transactionHash".into(), Value::Str(format!("0x{n:064x}"))),
            ])
        };
        let eps = Endpoints::default();
        for n in [0u64, 3, 119] {
            let mut logs: Vec<Value> = (0..n).map(|i| log(registry, 5 + i, 1000 + i)).collect();
            logs.extend((0..4u64).map(|i| log(venue, 10 + i, i)));
            logs.push(log(venue, 9, 99));
            let wanted = carried_txs_wanted(&eps, 1, &p, &logs, &[topic.clone()], None);
            assert_eq!(wanted.len(), 4, "{n} registry anchors: the venue's four from the seat on");
        }
    }

    #[test]
    fn a_guild_version_made_before_a_hand_over_is_the_guilds() {
        let (old, new, other) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000b2", "0x00000000000000000000000000000000000000c3");
        let version = |pointer: &str| {
            let track = Value::Obj(vec![(n::T_POINTER.to_string(), Value::Str(pointer.to_string()))]);
            let body = Value::Obj(vec![(n::B_TEXT_SHA256.to_string(), Value::Str("0x01".into())), (n::B_TRACK.to_string(), track), (n::B_VERSION.to_string(), Value::Int(1))]);
            ("0xe1".to_string(), Value::Obj(vec![(galeed::envelope::KEYS[1].to_string(), Value::Str(galeed::body::AMANAH.into())), (galeed::envelope::KEYS[5].to_string(), body)]))
        };
        let logs = ro::Logs {
            declarations: vec![ro::Declaration { emitter: old.into(), block_number: 1, log_index: 0, to: new.into() }],
            accessions: vec![ro::Accession { emitter: new.into(), block_number: 1, log_index: 1, holder: old.into(), root: old.into() }],
            ..ro::Logs::default()
        };
        let of_guild = galeed_cli::v4::guild_pointer_test(vec![1], &logs, new);
        assert_eq!(amanah_versions(&[version(&ro::pointer_string(1, old))], Some(&of_guild)).len(), 1, "made before the hand-over");
        assert_eq!(amanah_versions(&[version(&ro::pointer_string(1, new))], Some(&of_guild)).len(), 1, "made after it");
        assert!(amanah_versions(&[version(&ro::pointer_string(1, other))], Some(&of_guild)).is_empty(), "another guild's");
    }

    #[test]
    fn a_document_agrees_when_it_offers_the_latest_personal_version() {
        let doc = |id: &str| Value::Obj(vec![(n::J_AMANAH.into(), Value::Obj(vec![(n::J_ENTRY_ID.into(), Value::Str(id.into()))]))]);
        let v = |i: u64, id: &str| (i, String::new(), id.to_string(), Value::Null);
        let personal = vec![v(1, "0xaa"), v(2, "0xbb")];
        assert_eq!(double_pub(&doc("0xBB"), &personal), Some(true), "letter case aside");
        assert_eq!(double_pub(&doc("0xaa"), &personal), Some(false), "the document still offers the older version");
        assert_eq!(double_pub(&Value::Obj(vec![]), &personal), Some(false), "a document offering nothing");
        assert_eq!(double_pub(&doc("0xbb"), &[]), None);
    }

    #[test]
    fn roster_order_ignores_read_order() {
        let a = ["0x1111111111111111111111111111111111111111", "0x2222222222222222222222222222222222222222", "0x3333333333333333333333333333333333333333"];
        let v = "0x5555555555555555555555555555555555555555";
        let mut draft = roster::Draft::default();
        draft.judges = a.iter().map(|x| roster::Judge { addr: x.to_string(), since: String::new(), carried: Vec::new() }).collect();
        draft.verifiers = vec![roster::Verifier { addr: v.to_string(), ..roster::Verifier::default() }];
        let read = |x: &str| Profile { listed: x.to_string(), ..Profile::default() };
        let profiles = vec![read("0x9999999999999999999999999999999999999999"), read(v), read(a[2]), read(a[1]), read("0x8888888888888888888888888888888888888888"), read(&a[0].to_ascii_uppercase().replace("0X", "0x"))];
        assert_eq!(roster_order(&profiles, Some(&draft)), vec![5, 3, 2, 1, 4, 0]);
        let mut shuffled = profiles.clone();
        shuffled.reverse();
        let listed = |ps: &[Profile], d| roster_order(ps, d).into_iter().map(|i| ps[i].listed.clone()).collect::<Vec<_>>();
        assert_eq!(listed(&shuffled, Some(&draft)), listed(&profiles, Some(&draft)), "读入次序不承载次序");
        assert_eq!(listed(&shuffled, None), listed(&profiles, None));
    }

    fn seat(state: usize, accepted: u64, word: &str) -> Seat {
        Seat { state_name: STATES[state].to_string(), accepted, amanah_hash: word.to_string(), ..Seat::default() }
    }

    #[test]
    fn the_four_resignation_forms_come_from_the_seat_alone() {
        let pool = "0xpool";
        assert_eq!(resign_form(&seat(3, 0, "0xmine"), Some(0), Some(pool)), key::RESIGN_ORDER, "没同意、指名来的:拒单");
        assert_eq!(resign_form(&seat(3, 0, pool), Some(0), Some(pool)), key::RESIGN_DRAW, "没同意、池里抽来的:拒抽");
        assert_eq!(resign_form(&seat(3, 9, pool), Some(0), Some(pool)), key::RESIGN_BEFORE, "同意过、窗没起:争议前");
        assert_eq!(resign_form(&seat(3, 9, pool), Some(5), Some(pool)), key::RESIGN_DURING, "同意过、窗起过:争议中");
        assert_eq!(resign_form(&seat(3, 9, pool), None, Some(pool)), key::RESIGN_UNREAD, "窗起点读不出:不替判官挑形");
    }

    #[test]
    fn the_pool_word_is_the_profiles_own_reading() {
        let pool = "0xpool";
        let mut p = Profile { seats: vec![(Item::default(), seat(3, 0, pool))], starts: vec![Some(0)], ..Profile::default() };
        let count = |p: &Profile, form: &str| signals(p).into_iter().find(|s| s.name == form).map(|s| s.value);
        assert_eq!(count(&p, key::RESIGN_ORDER), Some(Value::Int(1)), "没读到判法:算指名");
        p.pool_word = Some(pool.to_string());
        assert_eq!(count(&p, key::RESIGN_DRAW), Some(Value::Int(1)), "本档读到的判法字:算池抽");
        assert_eq!(count(&p, key::RESIGN_ORDER), Some(Value::Int(0)));
    }

    fn entry(kind: &str, case: &str, seat_no: u64) -> Value {
        obj(vec![
            (galeed::envelope::KEYS[1], s(kind)),
            (galeed::envelope::KEYS[5], obj(vec![(n::B_SUBJECT_REF, obj(vec![(n::B_ID, s(case)), (n::B_SEAT, Value::Int(seat_no))]))])),
        ])
    }

    #[test]
    fn a_carried_entry_must_be_a_ruling_or_resignation_on_that_case_and_seat() {
        let on = Some(("0xCase", 0));
        assert_eq!(carry_verdict(Some(&entry(galeed::body::JUDGMENT, "0xcase", 0)), on), None, "案号大小写不计");
        assert_eq!(carry_verdict(Some(&entry(galeed::body::AMANAH, "0xcase", 0)), on), Some(key::WHY_TYPE));
        assert_eq!(carry_verdict(Some(&entry(galeed::body::RESIGNATION, "0xother", 0)), on), Some(key::WHY_CASE));
        assert_eq!(carry_verdict(Some(&entry(galeed::body::JUDGMENT, "0xcase", 1)), on), Some(key::WHY_SEAT));
        assert_eq!(carry_verdict(None, on), Some(key::WHY_UNREAD));
        assert_eq!(carry_verdict(Some(&entry(galeed::body::JUDGMENT, "0xcase", 0)), None), Some(key::WHY_CASE), "入参里认不出案即不当相符");
    }

    #[test]
    fn display_only_numbers_never_sort() {
        assert!(sortable(kind_of(n::SIGNAL_LAPSES)));
        assert!(!sortable(kind_of(n::SIGNAL_SEATS)));
        assert!(!sortable(kind_of(key::S_AMOUNT)));
        let mut rows = vec![vec![Signal { judge: "a".into(), kind: n::KIND_NUMBER, name: n::SIGNAL_SEATS, value: Value::Int(1) }], vec![Signal { judge: "b".into(), kind: n::KIND_NUMBER, name: n::SIGNAL_SEATS, value: Value::Int(9) }]];
        assert!(!sort_by(&mut rows, n::SIGNAL_SEATS, |r| r.as_slice()));
        assert_eq!(rows[0][0].judge, "a", "一行也不动");
    }
}
