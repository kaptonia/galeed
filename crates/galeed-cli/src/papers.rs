use crate::cmd::{self, Misuse, Opts, Spec, Verb};
use crate::ledger;
use crate::logs;
use crate::keysource;
use crate::names as n;
use crate::net::Net;
use galeed::audit;
use galeed::hexform;
use galeed::json::{self, Value};
use galeed::sign;
use galeed_chain::consensus::SOURCING_SINGLE;
use galeed_papers::current::Current;
use galeed_papers::doc::{self, Kind};
use galeed_papers::door::{self, Bench, Inputs, Ledger};
use galeed_papers::{face, literals, pair, payload};
use galeed_roster as ro;
use std::ffi::OsString;


pub(crate) const NOTE_SIGN: Spec = Spec { single: &[n::O_START_BLOCK, n::O_KEY, n::O_VAULT, n::O_AS, n::O_CASE, n::O_VERIFIER, n::O_PROTOCOL, n::O_SCOPE, n::O_ISSUED, n::O_DEADLINE, n::O_NOW, n::O_OUT, n::O_DATA, n::O_BASIS, n::O_REGISTRY, n::O_CHAIN, n::O_REPLAY, n::O_RECORD, n::O_PROXY], multi: &[n::O_RPC, n::O_DOC], dirs: &[], switches: &[] };
pub(crate) const PASS_SIGN: Spec = Spec { single: &[n::O_KEY, n::O_VAULT, n::O_AS, n::O_NOTE, n::O_FROM, n::O_TO, n::O_DATA, n::O_DIR], multi: &[n::O_ORDER, n::O_OUT], dirs: &[], switches: &[] };
pub(crate) const REPORT_SIGN: Spec = Spec { single: &[n::O_KEY, n::O_VAULT, n::O_AS, n::O_NOTE, n::O_PROTOCOL, n::O_MANIFEST, n::O_AT, n::O_NOW, n::O_TEXT, n::O_OUT], multi: &[], dirs: &[], switches: &[] };
pub(crate) const REFUSAL_SIGN: Spec = Spec { single: &[n::O_KEY, n::O_VAULT, n::O_AS, n::O_DATA, n::O_NOTE, n::O_PASS, n::O_AT, n::O_NOW, n::O_PLACE, n::O_ORDER, n::O_OUT, n::O_CURRENT, n::O_START_BLOCK, n::O_REPLAY, n::O_RECORD], multi: &[n::O_PHOTO, n::O_RPC], dirs: &[], switches: &[] };
pub(crate) const NOTE_ONLY: Spec = Spec { single: &[n::O_NOTE], multi: &[], dirs: &[], switches: &[] };
pub(crate) const PASS_ONLY: Spec = Spec { single: &[n::O_PASS], multi: &[], dirs: &[], switches: &[] };
pub(crate) const REPORT_ONLY: Spec = Spec { single: &[n::O_REPORT], multi: &[], dirs: &[], switches: &[] };
pub(crate) const REFUSAL_ONLY: Spec = Spec { single: &[n::O_REFUSAL], multi: &[], dirs: &[], switches: &[] };
pub(crate) const PAIR: Spec = Spec { single: &[n::O_NOTE, n::O_REPORT, n::O_CURRENT], multi: &[], dirs: &[], switches: &[] };
pub(crate) const PAIR_REFUSAL: Spec = Spec { single: &[n::O_NOTE, n::O_PASS, n::O_REFUSAL, n::O_CURRENT], multi: &[], dirs: &[], switches: &[] };
pub(crate) const QR_ENCODE: Spec = Spec { single: &[n::O_PASS, n::O_NOTE], multi: &[], dirs: &[], switches: &[] };
pub(crate) const QR_DECODE: Spec = Spec { single: &[n::O_PAYLOAD, n::O_PASS_OUT, n::O_NOTE_OUT], multi: &[], dirs: &[], switches: &[] };
pub(crate) const DOOR: Spec = Spec { single: &[n::O_BENCH_UNRESOLVED, n::O_START_BLOCK, n::O_NOTE, n::O_PASS, n::O_NOW, n::O_CURRENT, n::O_AUDIT, n::O_ROOT, n::O_BASIS, n::O_LEDGER, n::O_DATA, n::O_AS, n::O_KITS, n::O_REPLAY, n::O_RECORD, n::O_BENCH, n::O_VAULT, n::O_PROXY, n::O_JUDGE, n::O_CONTRACT, n::O_CASE, n::O_REGISTRY], multi: &[n::O_RPC], dirs: &[], switches: &[n::O_BENCH_UNRESOLVED] };
pub(crate) const RESOLVE_BENCH: Spec = Spec { single: &[n::O_NO_POINTER, n::O_LOGS, n::O_CHAIN, n::O_GUILD], multi: &[], dirs: &[], switches: &[n::O_NO_POINTER] };

pub fn sign_doc(kind: Kind, key: &galeed::cryptox::Privkey, seat: &str, members: Vec<(&str, Value)>) -> Result<Vec<u8>, Value> {
    let mut m: Vec<(String, Value)> = members.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    m.push((n::D_KIND.to_string(), cmd::s(kind.literal())));
    let unsigned = json::canonical(&Value::Obj(m.clone())).map_err(|t| cmd::refused_by(crate::codes::Reason::Canonical, t.name(), vec![]))?;
    let s = sign::sign_as(key, &unsigned, seat, kind.literal()).map_err(|d| cmd::refused(crate::codes::Reason::Domain, vec![(n::K_TOKEN, cmd::s(&d.0))]))?;
    m.push((n::D_SIG.to_string(), Value::Str(hexform::encode(&s.sig))));
    json::canonical(&Value::Obj(m)).map_err(|t| cmd::refused_by(crate::codes::Reason::Canonical, t.name(), vec![]))
}

pub fn checked(kind: Kind, key: &galeed::cryptox::Privkey, seat: &str, members: Vec<(&str, Value)>, self_check: bool) -> Result<Vec<u8>, Value> {
    let bytes = sign_doc(kind, key, seat, members)?;
    if self_check {
        if let Err(r) = doc::check(kind, &bytes) {
            return Err(cmd::refusing(face::rejected(&r), crate::codes::Reason::Doc, None));
        }
    }
    Ok(bytes)
}

pub fn pass_doc(key: &galeed::cryptox::Privkey, verifier: &str, note: &[u8], from: u64, to: u64, order: &str) -> Result<Vec<u8>, Value> {
    let window = Value::Obj(vec![(n::D_FROM.to_string(), Value::Int(from)), (n::D_TO.to_string(), Value::Int(to))]);
    let members = vec![
        (n::D_NOTE_HASH, Value::Str(hexform::encode(&doc::doc_id(note)))),
        (n::D_ORDER_REF, Value::Str(order.to_string())),
        (n::D_VERIFIER, Value::Str(verifier.to_string())),
        (n::D_WINDOW, window),
    ];
    checked(Kind::Pass, key, galeed::literals::SEAT_VERIFIER, members, pass_self_check())
}

pub fn report_doc(key: &galeed::cryptox::Privkey, verifier: &str, note: &[u8], protocol: &str, manifest: &str, at: u64, note_md: &str) -> Result<Vec<u8>, Value> {
    let members = vec![
        (n::D_AT, Value::Int(at)),
        (n::D_MANIFEST, Value::Str(manifest.to_string())),
        (n::D_NOTE_HASH, Value::Str(hexform::encode(&doc::doc_id(note)))),
        (n::D_NOTE_MD, Value::Str(note_md.to_string())),
        (n::D_PROTOCOL, Value::Str(protocol.to_string())),
        (n::D_VERIFIER, Value::Str(verifier.to_string())),
    ];
    checked(Kind::Report, key, galeed::literals::SEAT_VERIFIER, members, report_self_check())
}

#[allow(clippy::too_many_arguments)]
pub fn refusal_doc(key: &galeed::cryptox::Privkey, verifier: &str, note: &[u8], pass: &[u8], at: u64, place: &str, order: &str, given: Vec<String>, current: &str) -> Result<Vec<u8>, Value> {
    if !pass_under_current(pass, current) {
        return Err(cmd::refused_by(crate::codes::Reason::DeskRule, n::R_PASS_LEFT_KEY, vec![(n::K_DETAIL, cmd::s(&current.to_ascii_lowercase()))]));
    }
    let members = vec![
        (n::D_AT, Value::Int(at)),
        (n::D_NOTE_HASH, Value::Str(hexform::encode(&doc::doc_id(note)))),
        (n::D_ORDER_REF, Value::Str(order.to_string())),
        (n::D_PASS_HASH, Value::Str(hexform::encode(&doc::doc_id(pass)))),
        (n::D_PHOTOS, Value::Arr(photos(given).into_iter().map(Value::Str).collect())),
        (n::D_PLACE_MD, Value::Str(place.to_string())),
        (n::D_VERIFIER, Value::Str(verifier.to_string())),
    ];
    checked(Kind::Refusal, key, galeed::literals::SEAT_VERIFIER, members, true)
}

pub fn pass_under_current(pass: &[u8], current: &str) -> bool {
    doc::accept(Kind::Pass, pass).ok().and_then(|(v, _)| v.get(n::D_VERIFIER).and_then(Value::as_str).map(|p| p.eq_ignore_ascii_case(current.trim()))).unwrap_or(false)
}


fn moment(o: &Opts, name: &'static str) -> Result<u64, Misuse> {
    cmd::moment(o, name)
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conflict {
    Party,
    Successor,
    Own,
}

impl Conflict {
    pub fn name(self) -> &'static str {
        match self {
            Conflict::Party => n::CF_PARTY,
            Conflict::Successor => n::CF_SUCCESSOR,
            Conflict::Own => n::CF_OWN,
        }
    }
}

pub fn conflict_of(verifier: &str, parties: &[String], party_logs: &ro::Logs, own: &[String]) -> Option<Conflict> {
    let is = |a: &str| a.eq_ignore_ascii_case(verifier.trim());
    if own.iter().any(|k| is(k)) {
        return Some(Conflict::Own);
    }
    if parties.iter().any(|p| is(p)) {
        return Some(Conflict::Party);
    }
    let holds = |p: &String| ro::record_keys(party_logs, &p.to_ascii_lowercase()).iter().any(|a| is(a));
    parties.iter().any(holds).then_some(Conflict::Successor)
}


pub fn case_seat(case: &Value) -> Option<(u64, String, [u8; 32], u64)> {
    if case.get(n::B_KIND).and_then(Value::as_str) != Some(galeed::body::KIND_EVM) {
        return None;
    }
    let chain = match case.get(n::B_CHAIN_ID) {
        Some(Value::Int(c)) => *c,
        _ => return None,
    };
    let contract = case.get(n::B_CONTRACT).and_then(Value::as_str).filter(|a| hexform::is_hex20(a))?.to_ascii_lowercase();
    let id: [u8; 32] = case.get(n::B_ID).and_then(Value::as_str).filter(|i| hexform::is_hex32(i)).map(hexform::decode_form)?.try_into().ok()?;
    let seat = match case.get(n::B_SEAT) {
        Some(Value::Int(s)) => *s,
        _ => 0,
    };
    Some((chain, contract, id, seat))
}

fn note_chain(o: &Opts, note: &[u8]) -> Result<u64, Misuse> {
    match json::read_open(note).and_then(|v| v.get(n::D_CASE).cloned()).as_ref().and_then(case_seat) {
        Some((chain, ..)) => Ok(chain),
        None => cmd::chain(o),
    }
}

pub fn note_conflict(net: &Net, case: &Value, verifier: &str, own: &[String], registry: &str) -> Result<Result<Option<Conflict>, Value>, Misuse> {
    let Some((chain, contract, id, seat)) = case_seat(case) else { return Ok(Ok(None)) };
    let eps = net.endpoints(&[chain])?;
    let parties: Vec<String> = match galeed_venue::read::seat_of(&net.wire, &eps, chain, &contract, &id, seat) {
        Ok(s) => s.value.parties.iter().map(|p| p.to_ascii_lowercase()).collect(),
        Err(e) => return Ok(Err(cmd::read_refused(crate::codes::Reason::VenueRead, &e, vec![(n::K_CONTRACT, cmd::s(&contract))]))),
    };
    let logs = match crate::v4::identity_logs(net, &eps, chain, registry, 0, &parties) {
        Ok((l, _)) => l,
        Err(face) => return Ok(Err(face)),
    };
    Ok(Ok(conflict_of(verifier, &parties, &logs, own)))
}

pub fn producer_basis(logs: &ro::Logs, chain: u64, registry: &str, judge: &str) -> (String, Vec<Value>) {
    let id = ro::resolve_identity(logs, &judge.to_ascii_lowercase());
    crate::v4::member_basis(logs, chain, registry, judge, &id)
}


pub fn producer_input(net: &Net, chain: u64, registry: &str, judge: &str) -> Result<Result<(String, ledger::Scanned), Value>, Misuse> {
    let eps = net.endpoints(&[chain])?;
    let logs = match crate::v4::identity_logs(net, &eps, chain, registry, 0, &[judge.to_string()]) {
        Ok((l, _)) => l,
        Err(face) => return Ok(Err(face)),
    };
    let id = ro::resolve_identity(&logs, &judge.to_ascii_lowercase());
    let first = producer_basis(&logs, chain, registry, judge);
    Ok(crate::v4::reader_scan_from(net, &logs, chain, registry, judge, &id, first)?.map(|(root, _, scanned)| (root, scanned)))
}

pub const MISSING_ROOT: &str = "root";
pub const MISSING_CHAIN: &str = "chain";
pub const MISSING_REGISTRY: &str = "registry";
pub const MISSING_LEDGER_BYTES: &str = "ledger-bytes";
pub const MISSING_FOREIGN: &str = "ledger-foreign";
pub const MISSING_BASIS: &str = "basis";
pub const MISSING_SCAN: &str = "scan";
pub const MISSING_ALL: [&str; 7] = [MISSING_ROOT, MISSING_CHAIN, MISSING_REGISTRY, MISSING_LEDGER_BYTES, MISSING_FOREIGN, MISSING_BASIS, MISSING_SCAN];

pub struct DoorHeld {
    pub pile: ledger::Pile,
    pub docs: Vec<(String, Vec<u8>)>,
}

impl DoorHeld {
    pub fn named(&self) -> Vec<(String, &[u8])> {
        self.pile.entries.iter().map(|b| (hexform::encode(&galeed::cryptox::sha256(b)), b.as_slice())).collect()
    }
}

pub struct DoorRead {
    pub ledger: Ledger,
    pub notes: Vec<(&'static str, Value)>,
    pub missing: Option<&'static str>,
    pub root: Option<String>,
    pub registry_sourcing: Option<&'static str>,
    pub held: Option<DoorHeld>,
    pub single: bool,
    pub undecided: Option<&'static str>,
    pub unread: Option<crate::v4::ReaderChains>,
}

impl DoorRead {
    pub fn absent(missing: &'static str) -> DoorRead {
        DoorRead { ledger: Ledger::Absent, notes: Vec::new(), missing: Some(missing), root: None, registry_sourcing: None, held: None, single: false, undecided: None, unread: None }
    }
}

fn judge_record(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, registry: &str, judge: &str) -> Result<(ro::Logs, Vec<String>, &'static str), Value> {
    let (logs, weakest) = crate::v4::identity_docs(net, eps, chain, registry, 0, &[judge.to_string()])?;
    let mut keys = ro::record_keys(&logs, judge);
    if !keys.iter().any(|k| k.eq_ignore_ascii_case(judge)) {
        keys.push(judge.to_string());
    }
    Ok((logs, keys, weakest))
}

fn judge_docs(logs: &ro::Logs, keys: &[String]) -> Vec<(String, Vec<u8>)> {
    let mut pubs: Vec<&ro::Publication> = logs.publications.iter().filter(|p| keys.contains(&p.emitter.to_ascii_lowercase())).collect();
    pubs.sort_by_key(|p| (p.block_number, p.log_index));
    pubs.into_iter()
        .filter_map(crate::logs::published)
        .filter(|(_, _, v)| v.get(n::J_KIND).and_then(Value::as_str) == Some(n::KIND_JUDGE_DOC))
        .map(|(_, bytes, v)| (v.get(n::J_AMANAH).and_then(|a| a.get(n::J_ENTRY_ID)).and_then(Value::as_str).unwrap_or_default().to_string(), bytes))
        .filter(|(id, _)| !id.is_empty())
        .collect()
}

pub fn door_read(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, registry: &str, judge: &str, lineage: Lineage, ask: Option<&crate::door_fast::Ask>) -> DoorRead {
    let judge = judge.trim().to_ascii_lowercase();
    if !hexform::is_hex20(&judge) {
        return DoorRead::absent(MISSING_ROOT);
    }
    let registry = registry.trim().to_ascii_lowercase();
    if !hexform::is_hex20(&registry) {
        return DoorRead::absent(MISSING_REGISTRY);
    }
    let (logs, keys, sourcing) = match judge_record(net, eps, chain, &registry, &judge) {
        Ok(x) => x,
        Err(_) => return DoorRead::absent(MISSING_CHAIN),
    };
    let sourced = |missing: &'static str| DoorRead { registry_sourcing: Some(sourcing), ..DoorRead::absent(missing) };
    let docs = judge_docs(&logs, &keys);
    let id = ro::resolve_identity(&logs, &judge);
    let first = producer_basis(&logs, chain, &registry, &judge);
    let once = || -> Result<Scanned1, DoorRead> {
        let (asked_root, scanned, seen) = match crate::v4::reader_scan_seen(net, &logs, chain, &registry, &judge, &id, first.clone()) {
            Ok(Ok((root, _, scanned, seen))) => (root, scanned, seen),
            Ok(Err(_)) => return Err(sourced(MISSING_BASIS)),
            Err(_) => return Err(sourced(MISSING_SCAN)),
        };
        let pile = ledger::Pile {
            names: Vec::new(),
            entries: match &scanned {
                ledger::Scanned::Input { value, .. } => ledger::carried_ledger(value).map(|(_, e)| e).unwrap_or_default(),
                ledger::Scanned::Failed(_) => Vec::new(),
            },
        };
        let failed = matches!(scanned, ledger::Scanned::Failed(_));
        let (ledger, notes, single) = scanned_ledger(scanned);
        let (ledger, root) = match ledger {
            Ledger::Given(input) => match rooted(input) {
                Some(input) => {
                    let root = input.root.clone();
                    (Ledger::Given(input), root)
                }
                None => return Err(door_missed(MISSING_LEDGER_BYTES, seen, |m| sourced(m))),
            },
            other => (other, asked_root),
        };
        Ok(Scanned1 { ledger, notes, single, pile, failed, root, seen })
    };
    let read = match ask {
        None => once(),
        Some(ask) => match crate::door_fast::read(net, ask, once, |r| match r {
            Ok(Scanned1 { ledger: Ledger::Given(input), .. }) => Some(input),
            _ => None,
        }) {
            crate::door_fast::Fast::Read(r) => r,
            crate::door_fast::Fast::Undecided(why) => return DoorRead { undecided: Some(why), ..sourced(MISSING_SCAN) },
        },
    };
    let Scanned1 { ledger, notes, single, pile, failed, root, seen } = match read {
        Ok(r) => r,
        Err(absent) => return absent,
    };
    if let Ledger::Given(input) = &ledger {
        if !lineage(input, &pile.entries).contains(&judge) {
            return door_missed(MISSING_FOREIGN, seen, |m| DoorRead { root: Some(root.clone()), ..sourced(m) });
        }
    }
    if failed && seen.asked() > 1 {
        return door_missed(MISSING_SCAN, seen, |m| DoorRead { notes: notes.clone(), root: Some(root.clone()), ..sourced(m) });
    }
    let missing = failed.then_some(MISSING_SCAN);
    DoorRead { ledger, notes, missing, root: Some(root), registry_sourcing: Some(sourcing), held: Some(DoorHeld { pile, docs }), single, undecided: None, unread: None }
}

struct Scanned1 {
    ledger: Ledger,
    notes: Vec<(&'static str, Value)>,
    single: bool,
    pile: ledger::Pile,
    failed: bool,
    root: String,
    seen: crate::v4::ReaderChains,
}

pub fn door_missed(missing: &'static str, seen: crate::v4::ReaderChains, said: impl Fn(&'static str) -> DoorRead) -> DoorRead {
    if crate::v4::all_read(&seen) {
        return said(missing);
    }
    DoorRead { undecided: Some(N_CHAINS_UNREAD), unread: Some(seen), ..said(MISSING_SCAN) }
}

pub type Lineage = fn(&audit::Input, &[Vec<u8>]) -> std::collections::BTreeSet<String>;

pub fn door_lineage(input: &audit::Input, held: &[Vec<u8>]) -> std::collections::BTreeSet<String> {
    let _ = held;
    audit::lineage_of(input)
}

pub fn rooted(mut i: audit::Input) -> Option<audit::Input> {
    i.root = genesis_root(audit::carried(&i))?;
    Some(i)
}

pub fn genesis_root<'a>(pile: impl IntoIterator<Item = &'a [u8]>) -> Option<String> {
    let mut found: Vec<String> = pile
        .into_iter()
        .filter(|b| galeed::envelope::accept(b).is_ok())
        .filter_map(|b| json::read_open(b))
        .filter(|v| v.get(galeed::envelope::KEY_SEQ) == Some(&Value::Int(0)))
        .filter_map(|v| v.get(galeed::envelope::KEY_JUDGE).and_then(Value::as_str).map(str::to_ascii_lowercase))
        .collect();
    found.sort();
    found.dedup();
    (found.len() == 1).then(|| found.remove(0))
}

pub fn case_bench(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, registry: &str, case: &Value, input: &audit::Input) -> Bench {
    match bench_seat(net, eps, chain, case) {
        Some((word, seating)) => door_bench(net, eps, chain, registry, input, &word, &seating),
        None => Bench::Unresolved,
    }
}

pub fn bench_seat(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, case: &Value) -> Option<(String, galeed_papers::bench::Seating)> {
    let int = |k: &str| match case.get(k) {
        Some(Value::Int(i)) => Some(*i),
        _ => None,
    };
    let text = |k: &str| case.get(k).and_then(Value::as_str).map(|a| a.trim().to_ascii_lowercase()).unwrap_or_default();
    let (Some(case_chain), Some(seat)) = (int(n::B_CHAIN_ID), int(n::B_SEAT)) else { return None };
    let (contract, id) = (text(n::B_CONTRACT), text(n::B_ID));
    let case_id: [u8; 32] = hexform::is_hex32(&id).then(|| hexform::decode_form(&id).try_into().ok()).flatten()?;
    if case_chain != chain || !hexform::is_hex20(&contract) {
        return None;
    }
    let face = galeed_venue::read::seat_of(&net.wire, eps, chain, &contract, &case_id, seat).ok()?;
    let seating = seating_of(net, eps, chain, &contract, &face.value.judge, &id, seat)?;
    Some((face.value.amanah_hash.to_ascii_lowercase(), seating))
}

pub fn door_bench(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, registry: &str, input: &audit::Input, word: &str, seating: &galeed_papers::bench::Seating) -> Bench {
    let view = galeed_papers::view::View::of(input);
    let (word, seating) = (word.to_string(), *seating);
    let covenant = galeed_papers::bench::covenant_for(&view, &word, galeed_papers::bench::Track::Named, &seating).or_else(|| galeed_papers::bench::covenant_for(&view, &word, galeed_papers::bench::Track::Pool, &seating));
    let Some(e) = covenant else { return Bench::Unresolved };
    let b = e.body.get(n::B_BENCH).cloned();
    if matches!(galeed_papers::bench::bench_input(b.as_ref(), &ro::Logs::default(), chain), Bench::Absent) {
        return Bench::Absent;
    }
    let registry = registry.trim().to_ascii_lowercase();
    let mut who: Vec<String> = match &b {
        Some(Value::Str(p)) => ro::pointer(p).map(|(_, g)| vec![g.to_ascii_lowercase()]).unwrap_or_default(),
        Some(Value::Arr(a)) => a.iter().filter_map(|x| x.as_str().map(str::to_ascii_lowercase)).collect(),
        _ => Vec::new(),
    };
    loop {
        let Ok((logs, _)) = crate::v4::identity_logs(net, eps, chain, &registry, 0, &who) else { return Bench::Unresolved };
        let got = galeed_papers::bench::bench_input(b.as_ref(), &logs, chain);
        let before = who.len();
        if let Bench::Resolved(list) = &got {
            for a in list {
                if !who.contains(a) {
                    who.push(a.clone());
                }
            }
        }
        if who.len() == before {
            break got;
        }
    }
}

fn seating_of(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, contract: &str, judge: &str, case_id: &str, seat: u64) -> Option<galeed_papers::bench::Seating> {
    let topic = galeed_venue::read::address_topic(judge)?;
    let cases = vec![case_id.to_ascii_lowercase()];
    let q = galeed_venue::read::LogQuery { second: &cases, ..galeed_venue::read::LogQuery::of(contract, galeed_venue::abi::SEATED, Some(&topic), 0) };
    let logs = galeed_venue::read::events(&net.wire, eps, chain, &q).ok()?;
    let log = logs.value.ours.iter().filter(|l| !galeed_venue::read::stray(l, &q)).find(|l| {
        let data = l.get("data").and_then(Value::as_str).map(hexform::decode_form).unwrap_or_default();
        data.len() >= 32 && data[..24].iter().all(|b| *b == 0) && u64::from_be_bytes(data[24..32].try_into().unwrap_or([0xff; 8])) == seat
    })?;
    let block = log.get("blockNumber").and_then(Value::as_str).and_then(galeed_chain::chaintime::hex_quantity)?;
    let ts = kept_block_time(net, eps, chain, block, std::slice::from_ref(log))?;
    Some(galeed_papers::bench::Seating { chain_id: chain, block_number: block, block_timestamp: ts })
}

pub fn kept_block_time(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, block: u64, bound: &[Value]) -> Option<u64> {
    use galeed_chain::chaintime::{block_params, hex_quantity, BLOCK_METHOD, TIMESTAMP};
    let params = block_params(block);
    let record = net.record_for("");
    let kept = record.as_deref().map(|r| {
        let k = galeed_scan::kept::Kept::new(eps, r);
        k.following(chain, bound);
        k
    });
    if let Some(v) = kept.as_ref().and_then(|k| k.fact(chain, BLOCK_METHOD, &params)) {
        return v.get(TIMESTAMP).and_then(Value::as_str).and_then(hex_quantity);
    }
    let t = galeed_chain::chaintime::block_time(&net.wire, eps, chain, block);
    if let Some(k) = &kept {
        k.heard(chain, BLOCK_METHOD, &params, &t.reading);
    }
    if let Some(r) = &record {
        r.save_said();
    }
    t.seconds
}

pub fn door_current(net: Option<(&Net, &galeed_chain::endpoints::Endpoints)>, chain: u64, note: &[u8]) -> Current {
    let verifier = json::read_open(note).and_then(|v| v.get(n::D_VERIFIER).and_then(Value::as_str).map(str::to_string));
    match (net, verifier) {
        (Some((net, eps)), Some(v)) => crate::v4::current_of(net, eps, chain, &v).map_or(Current::Unresolved, Current::Key),
        _ => Current::Unresolved,
    }
}

pub fn judges_in_contract(bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(bytes);
    let b = text.as_bytes();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i + 42 <= b.len() {
        let boundary_before = i == 0 || !b[i - 1].is_ascii_alphanumeric();
        let boundary_after = b.get(i + 42).is_none_or(|c| !c.is_ascii_alphanumeric());
        if boundary_before && boundary_after && b[i] == b'0' && (b[i + 1] == b'x' || b[i + 1] == b'X') && b[i + 2..i + 42].iter().all(u8::is_ascii_hexdigit) {
            let a = text[i..i + 42].to_ascii_lowercase();
            if !out.contains(&a) {
                out.push(a);
            }
            i += 42;
        } else {
            i += 1;
        }
    }
    out
}

#[derive(Debug)]
pub enum KeepFault {
    NoPlace,
    Store(galeed_store::codes::Trouble),
}

pub fn note_path(data: &std::path::Path, account: &str, note_hash: &str) -> Option<std::path::PathBuf> {
    Some(galeed_store::places::papers_dir(data, account)?.join(galeed_store::places::fixed::NOTES).join(format!("{}{}", note_hash.to_ascii_lowercase(), json::FILE_EXT)))
}

pub fn keep_note(data: &std::path::Path, account: &str, bytes: &[u8]) -> Result<String, KeepFault> {
    let id = hexform::encode(&doc::doc_id(bytes));
    let at = note_path(data, account, &id).ok_or(KeepFault::NoPlace)?;
    if let Some(parent) = at.parent() {
        galeed_store::local::create_dir_all(parent).map_err(|e| KeepFault::Store(galeed_store::codes::Trouble::io(&parent.display().to_string(), &e)))?;
    }
    galeed_store::local::write(&at, bytes).map_err(|e| KeepFault::Store(galeed_store::codes::Trouble::io(&at.display().to_string(), &e)))?;
    Ok(id)
}

pub fn dispatch_body(note: &[u8]) -> Result<Value, Value> {
    let id = entry_note_id(note)?;
    let case_id = json::read_open(note).and_then(|v| v.get(n::D_CASE).and_then(|c| c.get(n::B_ID)).and_then(Value::as_str).map(str::to_ascii_lowercase)).filter(|i| hexform::is_hex32(i));
    Ok(dispatch_body_of(&hexform::encode(&id), case_id.as_deref()))
}

pub fn dispatch_body_of(note_hash: &str, case_id: Option<&str>) -> Value {
    let mut m = vec![(n::D_NOTE_HASH.to_string(), Value::Str(note_hash.to_string()))];
    if let Some(case_id) = case_id.filter(|c| !c.trim().is_empty()) {
        m.push((n::B_SUBJECT_REF.to_string(), Value::Obj(vec![(n::B_ID.to_string(), Value::Str(case_id.to_string()))])));
    }
    m.sort_by(|a, b| a.0.cmp(&b.0));
    Value::Obj(m)
}

pub(crate) fn note_sign(o: &Opts) -> Verb {
    let held = match keysource::signing(o, galeed::literals::SEAT_JUDGE)? {
        Ok(h) => h,
        Err(refusal) => return Ok(refusal),
    };
    let data = cmd::path(o.req(n::O_DATA)?)?;
    let root = crate::ledger::account_root(&data, &held.address);
    let dir = galeed_store::places::ledger_dir(&data, &root).ok_or_else(|| Misuse::flag(n::O_DATA, crate::ledger::no_place(&root)))?;
    let members = vec![
        (n::D_CASE, cmd::read_json(o.req(n::O_CASE)?)?),
        (n::D_DEADLINE, Value::Int(cmd::int(o.req(n::O_DEADLINE)?)?)),
        (n::D_ISSUED, Value::Int(moment(o, n::O_ISSUED)?)),
        (n::D_JUDGE, Value::Str(held.address.clone())),
        (n::D_PROTOCOL, cmd::s(cmd::text(o.req(n::O_PROTOCOL)?)?)),
        (n::D_SCOPE_MD, Value::Str(cmd::read_text(o.req(n::O_SCOPE)?)?)),
        (n::D_VERIFIER, cmd::s(cmd::text(o.req(n::O_VERIFIER)?)?)),
    ];
    let gate = match crate::exit::gate_verb_said(o, crate::exit::Verb::PapersNoteSign, &root, &dir)? {
        Ok(sourcing) => sourcing,
        Err(refusal) => return Ok(refusal),
    };
    let case = &members[0].1;
    if let Some((there, ..)) = case_seat(case) {
        let verifier = cmd::address(o.req(n::O_VERIFIER)?)?;
        let said = cmd::chain(o)?;
        let kept = crate::net::home_kept(o).into_iter().find(|c| there != said && c.chain_id == there);
        let (net, registry) = match kept {
            Some(c) => (Net::wide(o, said)?, hexform::encode(&c.registry)),
            None => (Net::from(o)?, cmd::address(o.req(n::O_REGISTRY)?)?),
        };
        let own = ledger::lineage_keys(&dir, &root);
        match note_conflict(&net, case, &verifier, &own, &registry)? {
            Ok(None) => {}
            Ok(Some(c)) => return Ok(cmd::refused_by(crate::codes::Reason::Conflict, c.name(), vec![(n::D_VERIFIER, cmd::s(&verifier))])),
            Err(face) => return Ok(face),
        }
    }
    let bytes = match checked(Kind::Note, &held.key, held.seat, members, note_self_check()) {
        Ok(b) => b,
        Err(refusal) => return Ok(refusal),
    };
    match keep_note(&data, &root, &bytes) {
        Ok(_) => {}
        Err(KeepFault::NoPlace) => return Err(Misuse::flag(n::O_DATA, crate::ledger::no_place(&root))),
        Err(KeepFault::Store(t)) => return Ok(ledger::store_refused(t.face())),
    }
    cmd::write(o.req(n::O_OUT)?, &bytes)?;
    Ok(crate::exit::says_sourcing(face::accepted(&doc::doc_id(&bytes)), gate))
}

fn note_self_check() -> bool {
    true
}


pub(crate) fn pass_sign(o: &Opts) -> Verb {
    if o.get(n::O_DATA).is_some() {
        return crate::app_own::by_app(n::P_PASS_SIGN, o);
    }
    if o.many(n::O_ORDER).len() > 1 {
        return Err(Misuse::flags(&[n::O_ORDER, n::O_DATA], crate::out::Said::OnlyWith));
    }
    if o.get(n::O_DIR).is_some() {
        return Err(Misuse::flags(&[n::O_DIR, n::O_DATA], crate::out::Said::OnlyWith));
    }
    let held = match keysource::signing(o, galeed::literals::SEAT_VERIFIER)? {
        Ok(h) => h,
        Err(refusal) => return Ok(refusal),
    };
    let note = cmd::read(o.req(n::O_NOTE)?)?;
    let order = o.many(n::O_ORDER).first().map(|x| cmd::text(x).map(str::to_string)).transpose()?.unwrap_or_default();
    let (from, to) = (cmd::int(o.req(n::O_FROM)?)?, cmd::int(o.req(n::O_TO)?)?);
    let out = pass_outs(o, 1)?.pop().ok_or_else(|| Misuse::flag(n::O_OUT, crate::out::Said::Missing))?;
    let bytes = match pass_doc(&held.key, &held.address, &note, from, to, &order) {
        Ok(b) => b,
        Err(refusal) => return Ok(refusal),
    };
    cmd::write_path(&out, &bytes).map_err(|_| Misuse::flag(n::O_OUT, crate::out::Said::Unwritable))?;
    Ok(face::accepted(&doc::doc_id(&bytes)))
}

pub fn pass_outs(o: &Opts, passes: usize) -> Result<Vec<std::path::PathBuf>, Misuse> {
    let given = o.many(n::O_OUT);
    if given.is_empty() {
        return Ok(Vec::new());
    }
    if given.len() != passes {
        return Err(Misuse::flag(n::O_OUT, crate::out::Said::NotShape));
    }
    given
        .iter()
        .map(|a| {
            let p = cmd::path(a)?;
            cmd::claim_kind(&p, cmd::OutputKind::File).map_err(|_| Misuse::flag(n::O_OUT, crate::out::Said::Unwritable))?;
            Ok(p)
        })
        .collect()
}

fn pass_self_check() -> bool {
    true
}


pub(crate) fn report_sign(o: &Opts) -> Verb {
    let held = match keysource::signing(o, galeed::literals::SEAT_VERIFIER)? {
        Ok(h) => h,
        Err(refusal) => return Ok(refusal),
    };
    let note = cmd::read(o.req(n::O_NOTE)?)?;
    let text = o.get(n::O_TEXT).map(|t| cmd::read_text(t)).transpose()?.unwrap_or_default();
    let (manifest, protocol, at) = (cmd::text(o.req(n::O_MANIFEST)?)?.to_string(), cmd::text(o.req(n::O_PROTOCOL)?)?.to_string(), moment(o, n::O_AT)?);
    let bytes = match report_doc(&held.key, &held.address, &note, &protocol, &manifest, at, &text) {
        Ok(b) => b,
        Err(refusal) => return Ok(refusal),
    };
    cmd::write(o.req(n::O_OUT)?, &bytes)?;
    Ok(face::accepted(&doc::doc_id(&bytes)))
}

fn report_self_check() -> bool {
    true
}


pub(crate) fn refusal_sign(o: &Opts) -> Verb {
    if o.get(n::O_DATA).is_some() {
        return crate::app_own::by_app(n::P_REFUSAL_SIGN, o);
    }
    let held = match keysource::signing(o, galeed::literals::SEAT_VERIFIER)? {
        Ok(h) => h,
        Err(refusal) => return Ok(refusal),
    };
    let note = cmd::read(o.req(n::O_NOTE)?)?;
    let pass = cmd::read(o.req(n::O_PASS)?)?;
    let place = o.get(n::O_PLACE).map(|p| cmd::read_text(p)).transpose()?.unwrap_or_default();
    let order = o.get(n::O_ORDER).map(|x| cmd::text(x).map(str::to_string)).transpose()?.unwrap_or_default();
    let given: Vec<String> = o.many(n::O_PHOTO).iter().map(|p| cmd::text(p).map(str::to_string)).collect::<Result<_, _>>()?;
    let current = match current_flag(o)? {
        Some(Current::Key(k)) => k,
        Some(Current::Unresolved) => return Err(Misuse::flag(n::O_CURRENT, crate::out::Said::NotShape)),
        None if o.many(n::O_RPC).is_empty() => return Err(Misuse::flag(n::O_CURRENT, crate::out::Said::Missing)),
        None => {
            let net = Net::from(o)?;
            let chain = note_chain(o, &note)?;
            let eps = net.endpoints(&[chain]).ok();
            match door_current(eps.as_ref().map(|e| (&net, e)), chain, &note) {
                Current::Key(k) => k,
                Current::Unresolved => return Ok(cmd::refused_by(crate::codes::Reason::Read, n::O_CURRENT, vec![])),
            }
        }
    };
    let bytes = match refusal_doc(&held.key, &held.address, &note, &pass, moment(o, n::O_AT)?, &place, &order, given, &current) {
        Ok(b) => b,
        Err(refusal) => return Ok(refusal),
    };
    cmd::write(o.req(n::O_OUT)?, &bytes)?;
    Ok(face::accepted(&doc::doc_id(&bytes)))
}

pub fn photos(mut given: Vec<String>) -> Vec<String> {
    given.sort_unstable_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    given.dedup();
    given
}


fn check_table(verb: &str) -> (Kind, &'static str, &'static Spec) {
    match verb {
        n::P_PASS_CHECK => (Kind::Pass, n::O_PASS, &PASS_ONLY),
        n::P_REPORT_CHECK => (Kind::Report, n::O_REPORT, &REPORT_ONLY),
        n::P_REFUSAL_CHECK => (Kind::Refusal, n::O_REFUSAL, &REFUSAL_ONLY),
        _ => (Kind::Note, n::O_NOTE, &NOTE_ONLY),
    }
}


pub(crate) fn note_check(o: &Opts) -> Verb {
    check(n::P_NOTE_CHECK, o)
}

pub(crate) fn pass_check(o: &Opts) -> Verb {
    check(n::P_PASS_CHECK, o)
}

pub(crate) fn report_check(o: &Opts) -> Verb {
    check(n::P_REPORT_CHECK, o)
}

pub(crate) fn refusal_check(o: &Opts) -> Verb {
    check(n::P_REFUSAL_CHECK, o)
}

pub mod withdrawal {
    pub const NOTE: &str = "note";
    pub const REPORT: &str = "report";
    pub const STATEMENT: &str = "statement";
}

pub fn report_bytes(raw: Vec<u8>) -> Vec<u8> {
    let Some(galeed::json::Value::Obj(m)) = galeed::json::read_open(&raw) else { return raw };
    let mut keys: Vec<&str> = m.iter().map(|(k, _)| k.as_str()).collect();
    keys.sort_unstable();
    if keys != [withdrawal::NOTE, withdrawal::REPORT, withdrawal::STATEMENT] {
        return raw;
    }
    let report = m.iter().find(|(k, _)| k == withdrawal::REPORT).and_then(|(_, v)| v.as_str()).map(galeed::hexform::decode_form);
    match report {
        Some(b) if !b.is_empty() => b,
        _ => raw,
    }
}

mod refusal_parts {
    pub const NOTE: &str = "note";
    pub const PASS: &str = "pass";
    pub const REFUSAL: &str = "refusal";
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefusalFile {
    Alone(Vec<u8>),
    Bundle { note: Vec<u8>, pass: Vec<u8>, refusal: Vec<u8> },
}

impl RefusalFile {
    pub fn of(raw: &[u8]) -> Option<RefusalFile> {
        use refusal_parts::{NOTE, PASS, REFUSAL};
        let v = match json::read_open(raw) {
            Some(v) if v.get(PASS).is_some() || v.get(REFUSAL).is_some() => v,
            _ => return Some(RefusalFile::Alone(raw.to_vec())),
        };
        let part = |k: &str| v.get(k).and_then(Value::as_str).and_then(hexform::decode).filter(|b| !b.is_empty());
        Some(RefusalFile::Bundle { note: part(NOTE)?, pass: part(PASS)?, refusal: part(REFUSAL)? })
    }

    pub fn refusal(&self) -> &[u8] {
        match self {
            RefusalFile::Alone(b) | RefusalFile::Bundle { refusal: b, .. } => b,
        }
    }
}

pub fn refusal_bundle(note: &[u8], pass: &[u8], refusal: &[u8]) -> Result<Vec<u8>, String> {
    let part = |k: &str, b: &[u8]| (k.to_string(), Value::Str(hexform::encode(b)));
    json::canonical(&Value::Obj(vec![part(refusal_parts::NOTE, note), part(refusal_parts::PASS, pass), part(refusal_parts::REFUSAL, refusal)])).map_err(|t| t.name().to_string())
}

fn refusal_bytes(raw: Vec<u8>) -> Vec<u8> {
    RefusalFile::of(&raw).map_or(raw, |f| f.refusal().to_vec())
}

fn check(verb: &str, o: &Opts) -> Verb {
    let (kind, opt, _) = check_table(verb);
    let b = cmd::read(o.req(opt)?)?;
    let b = match verb {
        n::P_REPORT_CHECK => report_bytes(b),
        n::P_REFUSAL_CHECK => refusal_bytes(b),
        _ => b,
    };
    Ok(match doc::check(kind, &b) {
        Ok(id) => face::accepted(&id),
        Err(r) => cmd::refusing(face::rejected(&r), crate::codes::Reason::Doc, None),
    })
}

pub(crate) fn note_entry(o: &Opts) -> Verb {
    let note = cmd::read(o.req(n::O_NOTE)?)?;
    Ok(match dispatch_body(&note) {
        Ok(body) => cmd::obj(vec![(n::K_BODY, body), (n::K_ENTRY_TYPE, cmd::s(literals::DISPATCH)), (n::K_OK, Value::Bool(true))]),
        Err(refusal) => refusal,
    })
}

fn entry_note_id(note: &[u8]) -> Result<[u8; 32], Value> {
    doc::check(Kind::Note, note).map_err(|r| cmd::refusing(face::rejected(&r), crate::codes::Reason::Doc, None))
}


fn current_flag(o: &Opts) -> Result<Option<Current>, Misuse> {
    o.get(n::O_CURRENT).map(|c| cmd::text(c).and_then(|t| Current::parse(t).ok_or_else(|| Misuse::flag(n::O_CURRENT, crate::out::Said::NotShape)))).transpose()
}

pub(crate) fn pair_cmd(o: &Opts) -> Verb {
    let (note, report) = (cmd::read(o.req(n::O_NOTE)?)?, report_bytes(cmd::read(o.req(n::O_REPORT)?)?));
    let current = current_flag(o)?.ok_or_else(|| Misuse::flag(n::O_CURRENT, crate::out::Said::Missing))?;
    Ok(face::verdict(&pair::pair(&note, &report, &current)))
}

pub(crate) fn pair_refusal_cmd(o: &Opts) -> Verb {
    let given = cmd::read(o.req(n::O_REFUSAL)?)?;
    let (refusal, bundled) = match RefusalFile::of(&given) {
        Some(RefusalFile::Bundle { note, pass, refusal }) => (refusal, Some((note, pass))),
        _ => (given, None),
    };
    let own = |flag: &'static str, held: Option<Vec<u8>>| match (o.get(flag), held) {
        (None, Some(b)) => Ok(b),
        _ => cmd::read(o.req(flag)?),
    };
    let (note, pass) = bundled.unzip();
    let (note, pass) = (own(n::O_NOTE, note)?, own(n::O_PASS, pass)?);
    let current = current_flag(o)?.ok_or_else(|| Misuse::flag(n::O_CURRENT, crate::out::Said::Missing))?;
    Ok(face::verdict(&refusal_pairing(&note, &pass, &refusal, &current)))
}

fn refusal_pairing(note: &[u8], pass: &[u8], refusal: &[u8], current: &Current) -> pair::Verdict {
    pair::pair_refusal(note, pass, refusal, current)
}


pub(crate) fn qr_encode(o: &Opts) -> Verb {
    let (pass, note) = (cmd::read(o.req(n::O_PASS)?)?, cmd::read(o.req(n::O_NOTE)?)?);
    Ok(match encode_pair(&pass, &note) {
        Ok(text) => encoded(face::payload(&text)),
        Err(f) => cmd::refusing(face::failed(&f), crate::codes::Reason::Doc, None),
    })
}

fn encoded(face: Value) -> Value {
    match face {
        Value::Obj(members) => Value::Obj(std::iter::once((n::K_OK.to_string(), Value::Bool(true))).chain(members).collect()),
        other => other,
    }
}

fn encode_pair(pass: &[u8], note: &[u8]) -> Result<String, payload::Fail> {
    payload::encode(pass, note)
}


pub(crate) fn qr_decode(o: &Opts) -> Verb {
    let b = cmd::read(o.req(n::O_PAYLOAD)?)?;
    Ok(match payload::decode(&b) {
        Ok(d) => {
            if let Some(p) = o.get(n::O_PASS_OUT) {
                cmd::write(p, &d.pass)?;
            }
            if let Some(p) = o.get(n::O_NOTE_OUT) {
                cmd::write(p, &d.note)?;
            }
            face::decoded(&d.pass, &d.note)
        }
        Err(f) => cmd::refusing(face::failed(&f), crate::codes::Reason::Doc, None),
    })
}

pub(crate) fn door_cmd(o: &Opts) -> Verb {
    let note = cmd::read(o.req(n::O_NOTE)?)?;
    let pass = o.get(n::O_PASS).map(|p| cmd::read(p)).transpose()?;
    let now = o.get(n::O_NOW).map(|x| cmd::int(x)).transpose()?;
    let asked_case = o.get(n::O_CASE).map(|c| cmd::word(c)).transpose()?;
    if asked_case.is_some() && (o.get(n::O_BENCH).is_some() || o.on(n::O_BENCH_UNRESOLVED)?) {
        return Err(Misuse::flags(&[n::O_CASE, n::O_BENCH, n::O_BENCH_UNRESOLVED], crate::out::Said::AtMostOne));
    }
    let given = current_flag(o)?;
    let judge = door_judge(o)?;
    let ways = [o.get(n::O_AUDIT).is_some(), o.get(n::O_BASIS).is_some(), judge.is_some()];
    if ways.iter().filter(|w| **w).count() > 1 {
        return Err(Misuse::flags(&[n::O_AUDIT, n::O_BASIS, n::O_JUDGE, n::O_CONTRACT], crate::out::Said::AtMostOne));
    }
    let chain = note_chain(o, &note)?;
    let open = || -> Result<Option<(Net, galeed_chain::endpoints::Endpoints)>, Misuse> {
        let net = Net::from(o)?;
        Ok(net.endpoints(&[chain]).ok().map(|e| (net, e)))
    };
    let case = json::read_open(&note).and_then(|v| v.get(n::D_CASE).cloned()).unwrap_or(Value::Null);
    let named = asked_case.as_ref().is_some_and(|asked| case.get(n::B_ID).and_then(Value::as_str).is_some_and(|id| id.eq_ignore_ascii_case(asked)));
    let seat_on = |line: &Option<(Net, galeed_chain::endpoints::Endpoints)>| match line {
        Some((net, eps)) if named => bench_seat(net, eps, chain, &case),
        _ => None,
    };
    let mut seat = None;
    let (ledger, notes, line, single) = match (o.get(n::O_AUDIT), o.get(n::O_BASIS), &judge) {
        (Some(a), _, _) => (audit_ledger(&cmd::read(a)?), vec![(n::K_LEDGER, cmd::s(n::N_AUDIT_FILE))], None, false),
        (None, Some(b), _) => {
            let line = open()?;
            seat = seat_on(&line);
            let (ledger, notes, single) = match chain_ledger(o, b, &crate::door_fast::Ask::of(&note, seat.clone()))? {
                Ok(read) => read,
                Err(why) => return Ok(undecided(why)),
            };
            (ledger, notes, line, single)
        }
        (None, None, Some(judge)) => {
            let line = open()?;
            seat = seat_on(&line);
            let registry = o.get(n::O_REGISTRY).map(|r| cmd::address(r)).transpose()?.unwrap_or_else(|| crate::chain::REGISTRY.to_ascii_lowercase());
            let read = match &line {
                Some((net, eps)) => door_read(net, eps, chain, &registry, judge, door_lineage, Some(&crate::door_fast::Ask::of(&note, seat.clone()))),
                None => DoorRead::absent(MISSING_CHAIN),
            };
            if let Some(face) = undecided_read(&read) {
                return Ok(face);
            }
            let mut notes = read.notes;
            if notes.is_empty() {
                notes.push((n::K_LEDGER, cmd::s(n::N_ABSENT)));
            }
            if let Some(m) = read.missing {
                notes.push((n::K_DETAIL, cmd::s(m)));
            }
            if let Some(r) = &read.root {
                notes.push((n::K_ROOT, cmd::s(r)));
            }
            if let Some((net, _)) = &line {
                kits_note(net, &mut notes);
            }
            (read.ledger, notes, line, read.single)
        }
        (None, None, None) => (Ledger::Absent, vec![(n::K_LEDGER, cmd::s(n::N_ABSENT))], None, false),
    };
    let read_off_chain = matches!(ledger, Ledger::Given(_) | Ledger::Invalid);
    if let (true, Some((_, eps))) = (read_off_chain, &line) {
        let single = door_single(single, eps, chain);
        let place = door_place(&note, pass.as_deref());
        let told = match (o.get(n::O_DATA), single) {
            (None, true) => Err(n::O_DATA.to_string()),
            (None, false) => Ok(true),
            (Some(d), _) => {
                let seat = o.get(n::O_AS).map(|a| cmd::address(a)).transpose()?;
                crate::exit::decided_at(&crate::exit::door_told_at(&cmd::path(d)?, seat.as_deref()), &place, single)
            }
        };
        match told {
            Ok(true) => {}
            Ok(false) => return Ok(cmd::refused_by(crate::codes::Reason::DeskRule, crate::exit::R_ONE_WITNESS, Vec::new())),
            Err(why) => return Ok(cmd::refused_by(crate::codes::Reason::DeskRule, crate::exit::R_ONE_WITNESS, vec![(n::K_DETAIL, cmd::s(&why))])),
        }
    }
    let bench = match asked_case {
        None => bench_of(o)?,
        Some(_) => match (&line, &ledger, &seat) {
            (Some((net, eps)), Ledger::Given(input), Some((word, seating))) => {
                let registry = o.get(n::O_REGISTRY).map(|r| cmd::address(r)).transpose()?.unwrap_or_else(|| crate::chain::REGISTRY.to_ascii_lowercase());
                door_bench(net, eps, chain, &registry, input, word, seating)
            }
            _ => Bench::Unresolved,
        },
    };
    let current = match given {
        Some(c) => c,
        None if line.is_some() => door_current(line.as_ref().map(|(n, e)| (n, e)), chain, &note),
        None => Current::Unresolved,
    };
    let result = door::decide(&Inputs { note: &note, pass: pass.as_deref(), now, ledger, bench, current });
    Ok(door_answer(result, cmd::obj(notes)))
}

fn door_judge(o: &Opts) -> Result<Option<String>, Misuse> {
    match (o.get(n::O_JUDGE), o.get(n::O_CONTRACT)) {
        (Some(_), Some(_)) => Err(Misuse::flags(&[n::O_JUDGE, n::O_CONTRACT], crate::out::Said::AtMostOne)),
        (Some(j), None) => cmd::address(j).map(Some),
        (None, Some(c)) => match judges_in_contract(&cmd::read(c)?).as_slice() {
            [one] => Ok(Some(one.clone())),
            [] => Err(Misuse::flag(n::O_CONTRACT, crate::out::Said::NotShape)),
            _ => Err(Misuse::flag(n::O_CONTRACT, crate::out::Said::OneOf)),
        },
        (None, None) => Ok(None),
    }
}

fn audit_ledger(b: &[u8]) -> Ledger {
    match json::read_open(b).as_ref().and_then(audit::read_input) {
        Some(i) => Ledger::Given(i),
        None => Ledger::Invalid,
    }
}


fn chain_ledger(o: &Opts, basis_arg: &OsString, ask: &crate::door_fast::Ask) -> Result<Result<(Ledger, Vec<(&'static str, Value)>, bool), &'static str>, Misuse> {
    let root = ledger::root(o)?;
    let basis = door_basis(cmd::read_json(basis_arg)?);
    let net = Net::from(o)?;
    let mut failed: Option<Misuse> = None;
    let read = crate::door_fast::read(
        &net,
        ask,
        || match ledger::scan_input(&net, &basis, &root) {
            Ok(scanned) => Some(scanned_ledger(scanned)),
            Err(m) => {
                failed = Some(m);
                None
            }
        },
        |r| match r {
            Some((Ledger::Given(input), _, _)) => Some(input),
            _ => None,
        },
    );
    if let Some(m) = failed {
        return Err(m);
    }
    match read {
        crate::door_fast::Fast::Read(Some((ledger, mut notes, single))) => {
            kits_note(&net, &mut notes);
            Ok(Ok((ledger, notes, single)))
        }
        crate::door_fast::Fast::Read(None) => Ok(Ok((Ledger::Absent, vec![(n::K_LEDGER, cmd::s(n::N_ABSENT))], false))),
        crate::door_fast::Fast::Undecided(why) => Ok(Err(why)),
    }
}

pub fn kits_note(net: &Net, notes: &mut Vec<(&'static str, Value)>) {
    if let Some(k) = net.kits_used() {
        notes.push((n::K_KITS, cmd::s(if k == 0 { n::N_KITS_NONE } else { n::N_KITS_SOME })));
    }
}

pub fn undecided(why: &'static str) -> Value {
    cmd::refused_by(crate::codes::Reason::DeskRule, crate::door_fast::R_DOOR_UNDECIDED, vec![(n::K_DETAIL, cmd::s(why))])
}

pub const N_CHAINS_UNREAD: &str = "chains-unread";

pub fn undecided_read(read: &DoorRead) -> Option<Value> {
    let why = read.undecided?;
    Some(match &read.unread {
        Some(seen) => cmd::with(undecided(why), n::K_READER_CHAINS, seen.face()),
        None => undecided(why),
    })
}

fn door_basis(given: Value) -> Value {
    given
}


pub fn store_refused(face: Value) -> (Ledger, Vec<(&'static str, Value)>) {
    (Ledger::Absent, vec![(n::K_LEDGER, cmd::s(n::N_STORE_REFUSED)), (n::K_STORE, face)])
}

pub fn scanned_ledger(scanned: ledger::Scanned) -> (Ledger, Vec<(&'static str, Value)>, bool) {
    match scanned {
        ledger::Scanned::Failed(face) => (Ledger::Absent, vec![(n::K_LEDGER, cmd::s(n::N_SCAN_FAILED)), (n::K_SCAN, face)], false),
        ledger::Scanned::Input { value, sourcing, .. } => {
            let ledger = match audit::read_input(&value) {
                Some(i) => Ledger::Given(i),
                None => Ledger::Invalid,
            };
            (ledger, vec![(n::K_LEDGER, cmd::s(n::N_SCANNED)), (n::K_SOURCING, cmd::s(sourcing))], sourcing == SOURCING_SINGLE)
        }
    }
}

pub fn door_single(single: bool, eps: &galeed_chain::endpoints::Endpoints, chain: u64) -> bool {
    single && galeed_chain::endpoints::distinct_places(eps.of(chain).iter().map(String::as_str)) >= 2
}


pub fn door_place(note: &[u8], pass: Option<&[u8]>) -> String {
    let bytes = [note, pass.unwrap_or_default()].concat();
    format!("{}/{}", n::P_DOOR, hexform::encode(&galeed::cryptox::sha256(&bytes)))
}

fn bench_of(o: &Opts) -> Result<Bench, Misuse> {
    match (o.get(n::O_BENCH), o.on(n::O_BENCH_UNRESOLVED)?) {
        (Some(_), true) => Err(Misuse::flags(&[n::O_BENCH, n::O_BENCH_UNRESOLVED], crate::out::Said::AtMostOne)),
        (Some(b), false) => Bench::read(&cmd::read(b)?).ok_or_else(|| Misuse::flag(n::O_BENCH, crate::out::Said::NotShape)),
        (None, true) => Ok(Bench::Unresolved),
        (None, false) => Ok(Bench::Absent),
    }
}


pub fn door_answer(result: Value, notes: Value) -> Value {
    cmd::obj(vec![(n::K_NOTES, notes), (n::K_RESULT, result)])
}


pub(crate) fn resolve_bench(o: &Opts) -> Verb {
    let logs = logs::file(o)?;
    let pointer = match (o.get(n::O_CHAIN), o.get(n::O_GUILD), o.on(n::O_NO_POINTER)?) {
        (_, Some(g), false) => Some((cmd::chain(o)?, cmd::text(g)?.to_string())),
        (None, None, true) => None,
        _ => return Err(Misuse::flags(&[n::O_CHAIN, n::O_GUILD, n::O_NO_POINTER], crate::out::Said::Together)),
    };
    let three = bench_three(&logs, pointer);
    Ok(cmd::obj(vec![(
        n::K_BENCH,
        match three {
            ro::BenchThree::Null => Value::Null,
            ro::BenchThree::Unresolved => cmd::s(n::BENCH_UNRESOLVED),
            ro::BenchThree::Sorted(list) => Value::Arr(list.iter().map(|a| cmd::s(a)).collect()),
        },
    )]))
}

fn bench_three(logs: &ro::Logs, pointer: Option<(u64, String)>) -> ro::BenchThree {
    ro::bench_three(logs, pointer.as_ref().map(|(c, g)| (*c, g.as_str())))
}


#[cfg(test)]
mod conflict_tests {
    use super::*;

    const A: &str = "0x00000000000000000000000000000000000000a1";
    const B: &str = "0x00000000000000000000000000000000000000b2";
    const C: &str = "0x00000000000000000000000000000000000000c3";
    const J: &str = "0x00000000000000000000000000000000000000d4";

    fn succeeded(from: &str, to: &str) -> ro::Logs {
        ro::Logs {
            declarations: vec![ro::Declaration { emitter: from.into(), block_number: 3, log_index: 0, to: to.into() }],
            accessions: vec![ro::Accession { emitter: to.into(), block_number: 3, log_index: 1, holder: from.into(), root: from.into() }],
            ..ro::Logs::default()
        }
    }

    #[test]
    fn a_verifier_in_any_of_the_three_conflicts_is_named() {
        let parties = vec![A.to_string()];
        let none = ro::Logs::default();
        assert_eq!(conflict_of(A, &parties, &none, &[J.into()]), Some(Conflict::Party));
        assert_eq!(conflict_of(&A.to_ascii_uppercase().replace("0X", "0x"), &parties, &none, &[]), Some(Conflict::Party), "大小写不改是谁");
        assert_eq!(conflict_of(B, &parties, &succeeded(A, B), &[]), Some(Conflict::Successor));
        assert_eq!(conflict_of(J, &parties, &none, &[J.into()]), Some(Conflict::Own));
        assert_eq!(conflict_of(C, &parties, &succeeded(A, B), &[J.into()]), None);
    }

    #[test]
    fn the_seat_of_a_case_without_one_is_zero() {
        let id = format!("0x{}", "11".repeat(32));
        let case = |seat: Option<u64>| {
            let mut m = vec![("chainId".to_string(), Value::Int(31337)), ("contract".to_string(), Value::Str(A.into())), ("id".to_string(), Value::Str(id.clone())), ("kind".to_string(), Value::Str("evm".into()))];
            if let Some(s) = seat {
                m.push(("seat".to_string(), Value::Int(s)));
            }
            Value::Obj(m)
        };
        assert_eq!(case_seat(&case(None)).map(|c| c.3), Some(0));
        assert_eq!(case_seat(&case(Some(2))).map(|c| c.3), Some(2));
        assert_eq!(case_seat(&Value::Obj(vec![("kind".to_string(), Value::Str("hash".into()))])), None);
    }

    #[test]
    fn a_verifier_reads_a_rotated_judge_at_the_root_its_document_names() {
        let registry = "0x00000000000000000000000000000000000000e5";
        let basis = crate::basisgen::reader_window(31337, registry, &[A.to_string()], 9);
        let doc = crate::v3::judge_doc(B, 5, &format!("0x{}", "22".repeat(32)), A, basis, &crate::v3::Card::default()).unwrap();
        let mut logs = succeeded(A, B);
        let word = hexform::encode(&galeed::cryptox::keccak256(&doc));
        logs.publications.push(ro::Publication { emitter: B.into(), block_number: 4, log_index: 0, document: doc, word });
        let (root, parts) = producer_basis(&logs, 31337, registry, B);
        assert_eq!(root, A, "根是文档写的创世钥,不是派单上的新钥");
        let window: String = parts.iter().map(json::canonical_text).collect();
        assert!(window.contains(A) && window.contains(B), "窗含派单之钥,文档的基准补上创世钥:{window}");
        let (bare, _) = producer_basis(&ro::Logs::default(), 31337, registry, C);
        assert_eq!(bare, C, "没有文档即以判官自身为根");
    }
}

#[cfg(test)]
mod t161_tests {
    use super::*;

    fn key(k: u8) -> galeed::cryptox::Privkey {
        let mut b = [0u8; 32];
        b[31] = k;
        galeed::cryptox::Privkey::from_bytes(&b).expect("a scalar in range")
    }

    fn address(k: &galeed::cryptox::Privkey) -> String {
        hexform::encode(&k.address())
    }

    fn note(judge: &galeed::cryptox::Privkey, verifier: &str, case: Value) -> Vec<u8> {
        let members = vec![
            (n::D_CASE, case),
            (n::D_DEADLINE, Value::Int(2_000)),
            (n::D_ISSUED, Value::Int(1_000)),
            (n::D_JUDGE, Value::Str(address(judge))),
            (n::D_PROTOCOL, Value::Str(format!("0x{}", "22".repeat(32)))),
            (n::D_SCOPE_MD, Value::Str(String::new())),
            (n::D_VERIFIER, Value::Str(verifier.to_string())),
        ];
        checked(Kind::Note, judge, galeed::literals::SEAT_JUDGE, members, true).expect("a note")
    }

    fn evm(id: &str) -> Value {
        json::read_open(format!("{{\"chainId\":1,\"codeHash\":\"0x{}\",\"contract\":\"0x{}\",\"id\":\"{id}\",\"kind\":\"evm\",\"seat\":0}}", "33".repeat(32), "44".repeat(20)).as_bytes()).unwrap()
    }

    #[test]
    fn a_dispatch_body_carries_the_case_the_note_names() {
        let (j, v) = (key(1), key(2));
        let id = format!("0x{}", "ab".repeat(32));
        let n1 = note(&j, &address(&v), evm(&id));
        let body = dispatch_body(&n1).expect("a body");
        assert_eq!(body.get(n::D_NOTE_HASH).and_then(Value::as_str), Some(hexform::encode(&doc::doc_id(&n1)).as_str()));
        assert_eq!(body.get(n::B_SUBJECT_REF).and_then(|s| s.get(n::B_ID)).and_then(Value::as_str), Some(id.as_str()));
        let hash = json::read_open(format!("{{\"kind\":\"hash\",\"sha256\":\"0x{}\"}}", "55".repeat(32)).as_bytes()).unwrap();
        let n2 = note(&j, &address(&v), hash);
        assert_eq!(dispatch_body(&n2).unwrap().get(n::B_SUBJECT_REF), None, "a case without an id carries no case cell");
        assert!(dispatch_body(b"{}").is_err(), "bytes that are no note are refused");
        assert_eq!(dispatch_body_of("0xaa", Some("  ")), dispatch_body_of("0xaa", None), "an empty case id is no case");
    }

    #[test]
    fn a_kept_note_lands_where_its_readers_look() {
        let data = std::env::temp_dir().join(format!("galeed-keep-note-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let (j, v) = (key(1), key(2));
        let bytes = note(&j, &address(&v), evm(&format!("0x{}", "01".repeat(32))));
        let id = keep_note(&data, &address(&j), &bytes).expect("kept");
        assert_eq!(id, hexform::encode(&doc::doc_id(&bytes)));
        let at = note_path(&data, &address(&j), &id.to_ascii_uppercase().replace("0X", "0x")).expect("a place");
        assert_eq!(std::fs::read(&at).ok(), Some(bytes), "read back under its id, in any letter case");
        assert!(note_path(&data, "not-an-address", &id).is_none() && matches!(keep_note(&data, "not-an-address", b"{}"), Err(KeepFault::NoPlace)));
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_refusal_record_is_signed_only_on_a_pass_under_the_current_key() {
        let (j, v, w) = (key(1), key(2), key(3));
        let n1 = note(&j, &address(&v), evm(&format!("0x{}", "01".repeat(32))));
        let pass = pass_doc(&v, &address(&v), &n1, 1, 2, "").expect("a pass");
        assert!(pass_under_current(&pass, &address(&v).to_ascii_uppercase().replace("0X", "0x")));
        assert!(!pass_under_current(&pass, &address(&w)) && !pass_under_current(b"{}", &address(&v)));
        assert!(refusal_doc(&v, &address(&v), &n1, &pass, 5, "", "", vec![], &address(&v)).is_ok());
        let left = refusal_doc(&v, &address(&v), &n1, &pass, 5, "", "", vec![], &address(&w)).expect_err("left key");
        assert_eq!(left.get(n::K_TOKEN).and_then(Value::as_str), Some(n::R_PASS_LEFT_KEY), "{left:?}");
        assert_eq!(left.get(n::K_REASON).and_then(Value::as_str), Some("E_DESK_RULE"));
    }

    #[test]
    fn a_contract_names_its_judges_by_literal_address() {
        let a = "0x".to_string() + &"ab".repeat(20);
        let b = "0x".to_string() + &"CD".repeat(20);
        let text = format!("判官 {a},另见 {b};{a} 再提一次;0x{} 太长;x{a}", "1".repeat(41));
        assert_eq!(judges_in_contract(text.as_bytes()), vec![a, b.to_ascii_lowercase()]);
        assert!(judges_in_contract(b"no address").is_empty());
    }

    #[test]
    fn a_ledger_root_is_its_one_genesis_signer() {
        assert_eq!(genesis_root(std::iter::empty::<&[u8]>()), None);
        assert_eq!(genesis_root([b"{}".as_slice()]), None, "bytes the core refuses root nothing");
    }
}

#[cfg(test)]
mod door_missed_tests {
    use super::*;

    fn seen(read: &[u64], unread: &[u64]) -> crate::v4::ReaderChains {
        crate::v4::ReaderChains { read: read.iter().copied().collect(), unread: unread.iter().map(|c| (*c, galeed_chain::consensus::SOURCING_UNAVAILABLE.to_string())).collect() }
    }

    #[test]
    fn a_door_says_no_ledger_or_a_stranger_s_only_when_every_chain_asked_was_read() {
        let all = seen(&[1, 10], &[]);
        let bytes = door_missed(MISSING_LEDGER_BYTES, all.clone(), DoorRead::absent);
        assert_eq!((bytes.missing, bytes.undecided), (Some(MISSING_LEDGER_BYTES), None), "各链都读成而没有创世条:缺账本字节");
        let foreign = door_missed(MISSING_FOREIGN, all, DoorRead::absent);
        assert_eq!((foreign.missing, foreign.undecided), (Some(MISSING_FOREIGN), None), "各链都读成而世系里没有这位判官:外账");
        for missing in [MISSING_LEDGER_BYTES, MISSING_FOREIGN] {
            let short = door_missed(missing, seen(&[10], &[1]), DoorRead::absent);
            assert_eq!((short.missing, short.undecided), (Some(MISSING_SCAN), Some(N_CHAINS_UNREAD)), "{missing}:有一条链没读到,答未读全");
            assert_eq!(short.unread.map(|u| u.unread.keys().copied().collect::<Vec<_>>()), Some(vec![1]), "点名没读到的链");
        }
    }
}
