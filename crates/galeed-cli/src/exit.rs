use crate::cmd::{self, Misuse, Opts};
use crate::names as n;
use crate::net::Net;
use galeed::json::Value;
use crate::ledger::Pile;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    Anchor,
    VenueRule,
    VenueResign,
    JudgeDocPublish,
    DispatchIssue,
    DispatchExport,
    VerdictExport,
    BundleExport,
}

impl Exit {
    pub const ALL: [Exit; 8] = [
        Exit::Anchor,
        Exit::VenueRule,
        Exit::VenueResign,
        Exit::JudgeDocPublish,
        Exit::DispatchIssue,
        Exit::DispatchExport,
        Exit::VerdictExport,
        Exit::BundleExport,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Exit::Anchor => "anchor",
            Exit::VenueRule => "venue-rule",
            Exit::VenueResign => "venue-resign",
            Exit::JudgeDocPublish => "judge-doc-publish",
            Exit::DispatchIssue => "dispatch-issue",
            Exit::DispatchExport => "dispatch-export",
            Exit::VerdictExport => "verdict-export",
            Exit::BundleExport => "bundle-export",
        }
    }
}

pub const R_BEHIND: &str = "behind-chain";
pub const R_UNREADABLE: &str = "chain-unreadable";
pub const R_BROKEN: &str = "broken-chain";
pub const K_EXIT: &str = "exit";
pub const K_MISSING: &str = "missing";
pub const K_WHY: &str = "why";
pub const K_CHAIN: &str = "chainId";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    Unset,
    Unreachable,
    Disagreed,
    Limited,
    NoLabel,
    NoBasis,
    Refused,
}

impl Unread {
    pub const ALL: [Unread; 7] = [Unread::Unset, Unread::Unreachable, Unread::Disagreed, Unread::Limited, Unread::NoLabel, Unread::NoBasis, Unread::Refused];

    pub fn name(self) -> &'static str {
        match self {
            Unread::Unset => "unset",
            Unread::Unreachable => "unreachable",
            Unread::Disagreed => "disagreed",
            Unread::Limited => "limited",
            Unread::NoLabel => "no-label",
            Unread::NoBasis => "no-basis",
            Unread::Refused => "scan-refused",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Gate {
    Pass(Value),
    Behind { missing: Vec<String>, report: Value },
    Unreadable { why: Unread, chain: Option<u64>, who: Vec<(String, String)> },
    Broken(Value),
}

impl Gate {
    pub fn refusal(&self) -> Option<&'static str> {
        match self {
            Gate::Pass(_) => None,
            Gate::Behind { .. } => Some(R_BEHIND),
            Gate::Unreadable { .. } => Some(R_UNREADABLE),
            Gate::Broken(_) => Some(R_BROKEN),
        }
    }

    pub fn face(&self, exit: Exit) -> Option<Value> {
        let reason = self.refusal()?;
        let mut more = vec![(K_EXIT, cmd::s(exit.name()))];
        match self {
            Gate::Behind { missing, .. } => more.push((K_MISSING, Value::Arr(missing.iter().map(|m| cmd::s(m)).collect()))),
            Gate::Unreadable { why, chain, who } => {
                more.push((K_WHY, cmd::s(why.name())));
                if let Some(c) = chain {
                    more.push((K_CHAIN, Value::Int(*c)));
                }
                if !who.is_empty() {
                    more.push((galeed_chain::consensus::K_WHO, galeed_chain::consensus::who_face(who)));
                }
            }
            _ => {}
        }
        Some(cmd::refused_by(crate::codes::Reason::GateRefused, reason, more))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub behind: Vec<String>,
    pub unread: Option<(Unread, Option<u64>)>,
    pub after_send: bool,
    pub recheck: Option<String>,
    pub who: Vec<(String, String)>,
    pub told: Vec<String>,
}

const STATE_FILE: &str = galeed_store::places::fixed::EXIT_STATE;
const ST_BEHIND: &str = "behind";
const ST_UNREAD: &str = "unread";
const ST_CHAIN: &str = "chainId";
const ST_AFTER_SEND: &str = "afterSend";
const ST_RECHECK: &str = "recheckFailed";
const ST_WHO: &str = galeed_chain::consensus::K_WHO;
const ST_TOLD: &str = "told";

fn state_path(data: &Path, addr: &str) -> Option<std::path::PathBuf> {
    galeed_store::places::papers_dir(data, addr).map(|p| p.join(STATE_FILE))
}

pub fn state(data: &Path, addr: &str) -> State {
    static KEPT: std::sync::Mutex<Vec<(std::path::PathBuf, (u64, std::time::SystemTime), State)>> = std::sync::Mutex::new(Vec::new());
    let Some(p) = state_path(data, addr) else { return State::default() };
    let at = std::fs::metadata(&p).ok().and_then(|m| Some((m.len(), m.modified().ok()?)));
    let Some(at) = at else { return state_read(data, addr) };
    if let Some((_, _, s)) = KEPT.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(q, a, _)| *q == p && *a == at) {
        return s.clone();
    }
    let s = state_read(data, addr);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    kept.retain(|(q, _, _)| *q != p);
    kept.push((p, at, s.clone()));
    s
}

fn state_read(data: &Path, addr: &str) -> State {
    state_path(data, addr).map(|p| state_read_at(&p)).unwrap_or_default()
}

fn state_read_at(p: &Path) -> State {
    let Some(v) = galeed_store::local::read(p).ok().and_then(|b| galeed::json::read_open(&b)) else { return State::default() };
    let behind = match v.get(ST_BEHIND) {
        Some(Value::Arr(a)) => a.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        _ => Vec::new(),
    };
    let unread = v.get(ST_UNREAD).and_then(Value::as_str).and_then(|w| Unread::ALL.into_iter().find(|u| u.name() == w)).map(|u| {
        let chain = match v.get(ST_CHAIN) {
            Some(Value::Int(c)) => Some(*c),
            _ => None,
        };
        (u, chain)
    });
    let recheck = v.get(ST_RECHECK).and_then(Value::as_str).map(str::to_string);
    let who = v.get(ST_WHO).map(|w| galeed_chain::consensus::who_in(&Value::Obj(vec![(ST_WHO.to_string(), w.clone())]))).unwrap_or_default();
    let told = match v.get(ST_TOLD) {
        Some(Value::Arr(a)) => a.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        _ => Vec::new(),
    };
    State { behind, unread, after_send: v.get(ST_AFTER_SEND) == Some(&Value::Bool(true)), recheck, who, told }
}

pub fn keep(data: &Path, addr: &str, s: &State) -> Result<(), String> {
    keep_at(&state_path(data, addr).ok_or_else(|| n::R_NO_KEY.to_string())?, s)
}

fn keep_at(at: &Path, s: &State) -> Result<(), String> {
    let mut m = vec![
        (ST_AFTER_SEND.to_string(), Value::Bool(s.after_send)),
        (ST_BEHIND.to_string(), Value::Arr(s.behind.iter().map(|h| Value::Str(h.clone())).collect())),
    ];
    if let Some((u, chain)) = s.unread {
        if let Some(c) = chain {
            m.push((ST_CHAIN.to_string(), Value::Int(c)));
        }
        m.push((ST_UNREAD.to_string(), Value::Str(u.name().to_string())));
        if !s.who.is_empty() {
            m.push((ST_WHO.to_string(), galeed_chain::consensus::who_face(&s.who)));
        }
    }
    if let Some(why) = &s.recheck {
        m.push((ST_RECHECK.to_string(), Value::Str(why.clone())));
    }
    if !s.told.is_empty() {
        m.push((ST_TOLD.to_string(), Value::Arr(s.told.iter().map(|t| Value::Str(t.clone())).collect())));
    }
    m.sort_by(|a, b| a.0.cmp(&b.0));
    galeed_store::local::write(at, &galeed::json::canonical(&Value::Obj(m)).map_err(|t| t.name().to_string())?).map_err(|e| e.to_string())
}

pub const R_ONE_WITNESS: &str = "one-witness";

pub fn decided(told: &mut Vec<String>, place: &str, single: bool) -> bool {
    if let Some(i) = told.iter().position(|x| x == place) {
        told.remove(i);
        return true;
    }
    if single {
        told.push(place.to_string());
        return false;
    }
    true
}

static TOLD: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

pub fn with_told<R>(f: impl FnOnce(&mut Vec<String>) -> R) -> R {
    f(&mut TOLD.lock().unwrap_or_else(|e| e.into_inner()))
}

pub fn door_told_at(data: &Path, seat: Option<&str>) -> std::path::PathBuf {
    seat.map(|s| crate::ledger::account_root(data, &s.to_ascii_lowercase()))
        .filter(|a| galeed_store::places::identity_dir(data, a).is_some_and(|d| d.is_dir()))
        .and_then(|a| state_path(data, &a))
        .unwrap_or_else(|| galeed_store::places::machine_room(data).join(STATE_FILE))
}

pub fn decided_at(at: &Path, place: &str, single: bool) -> Result<bool, String> {
    let mut st = state_read_at(at);
    let before = st.told.clone();
    let go = decided(&mut st.told, place, single);
    if st.told != before {
        keep_at(at, &st).map_err(|e| format!("{}: {e}", at.display()))?;
    }
    Ok(go)
}

pub fn behind(data: &Path, addr: &str) -> bool {
    !state(data, addr).behind.is_empty()
}

pub fn settle(data: &Path, addr: &str, g: &Gate, after_send: bool, unread_as_behind: bool) -> Result<(), String> {
    let mut s = state(data, addr);
    s.recheck = None;
    match g {
        Gate::Pass(_) => {
            s.behind.clear();
            s.unread = None;
            s.who.clear();
            s.after_send = false;
        }
        Gate::Behind { missing, .. } => {
            s.behind = missing.clone();
            s.unread = None;
            s.who.clear();
            s.after_send = after_send;
        }
        Gate::Unreadable { why, chain, who } => {
            s.unread = Some((*why, *chain));
            if unread_as_behind {
                s.behind = vec![why.name().to_string()];
            }
            s.who = who.clone();
        }
        Gate::Broken(_) => {}
    }
    keep(data, addr, &s)?;
    match g {
        Gate::Pass(_) => crate::vault_own::port().mark_behind(data, addr, None),
        Gate::Behind { missing, .. } => crate::vault_own::port().mark_behind(data, addr, Some(missing.len())),
        _ => {}
    }
    Ok(())
}

pub fn data_of(ledger: &Path, account: &str) -> Option<std::path::PathBuf> {
    let same = |a: &std::path::Path, b: &std::path::Path| a == b || std::fs::canonicalize(a).ok().zip(std::fs::canonicalize(b).ok()).is_some_and(|(x, y)| x == y);
    galeed_store::local::root_of(ledger)
        .into_iter()
        .chain(ledger.ancestors().nth(3).map(std::path::Path::to_path_buf))
        .find(|d| galeed_store::places::ledger_dir(d, account).is_some_and(|l| same(&l, ledger)))
}

pub fn judge(report: Value, held: &std::collections::BTreeSet<String>) -> Gate {
    if galeed::audit::broken_chain(&report) {
        return Gate::Broken(report);
    }
    let label = report.get("label").and_then(Value::as_str).unwrap_or_default();
    if label.is_empty() {
        return Gate::Unreadable { why: Unread::NoLabel, chain: None, who: Vec::new() };
    }
    let mut missing: Vec<String> = Vec::new();
    for id in galeed_send::scanx::on_chain_of(&report) {
        if !held.contains(&id.to_ascii_lowercase()) && !missing.contains(&id) {
            missing.push(id);
        }
    }
    if missing.is_empty() {
        Gate::Pass(report)
    } else {
        Gate::Behind { missing, report }
    }
}


pub fn held(pile: &Pile) -> std::collections::BTreeSet<String> {
    pile.entries.iter().filter_map(|b| galeed::envelope::accept(b).ok()).map(|e| galeed::hexform::encode(&e.entry_id)).collect()
}

pub fn unread_of(face: &Value) -> Unread {
    named_unread(face).unwrap_or_else(|| chain_unread(face))
}


fn named_unread(face: &Value) -> Option<Unread> {
    if galeed::audit::is_no_label(face) {
        return Some(Unread::NoLabel);
    }
    match face.get(n::K_REASON).and_then(Value::as_str) {
        Some(r) if r == crate::codes::Reason::NoBasis.as_str() => Some(Unread::NoBasis),
        Some(r) if r == crate::codes::Reason::DeskRule.as_str() => Some(Unread::Refused),
        Some(r) if SCAN_REFUSALS.contains(&r) => Some(Unread::Refused),
        _ => None,
    }
}

const SCAN_REFUSALS: [&str; 4] = [galeed_scan::scan::KINDS[2], galeed_scan::scan::KINDS[3], galeed_scan::scan::PAST_HEAD, galeed_scan::scan::UNDEPLOYED];

fn chain_unread(face: &Value) -> Unread {
    match reading_in(face) {
        Some(galeed_chain::consensus::SOURCING_DISAGREED) => Unread::Disagreed,
        Some(r) if r == Unread::Limited.name() => Unread::Limited,
        _ => Unread::Unreachable,
    }
}

fn reading_in(face: &Value) -> Option<&str> {
    if let Some(r) = face.get("reading").and_then(Value::as_str) {
        return Some(r);
    }
    match face {
        Value::Obj(m) => m.iter().find_map(|(_, v)| reading_in(v)),
        Value::Arr(a) => a.iter().find_map(reading_in),
        _ => None,
    }
}

pub fn check(net: &Net, basis: &Value, root: &str, pile: &Pile) -> Result<Gate, Misuse> {
    gate_of(crate::ledger::scan_input(net, basis, root)?, pile)
}

pub fn check_witnessed(net: &Net, basis: &Value, root: &str, pile: &Pile) -> Result<(Gate, bool), Misuse> {
    let scanned = crate::ledger::scan_input(net, basis, root)?;
    let single = matches!(&scanned, crate::ledger::Scanned::Input { sourcing, .. } if *sourcing == galeed_chain::consensus::SOURCING_SINGLE);
    Ok((gate_of(scanned, pile)?, single))
}

fn gate_of(scanned: crate::ledger::Scanned, pile: &Pile) -> Result<Gate, Misuse> {
    Ok(match scanned {
        crate::ledger::Scanned::Failed(face) => Gate::Unreadable { why: unread_of(&face), chain: None, who: galeed_chain::consensus::who_in(&face) },
        crate::ledger::Scanned::Input { value, .. } => judge(galeed::audit::read_input(&value).map_or_else(galeed::audit::no_label, |i| galeed::audit::audit(&i)), &held(pile)),
    })
}

pub fn registry_docs(net: &Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, registry: &str, keys: &[String]) -> Result<Vec<Value>, Value> {
    let (logs, _) = crate::v4::registry_docs(net, eps, chain, registry, keys, 0)?;
    Ok(judge_docs(&logs, keys))
}

pub fn judge_docs(logs: &galeed_roster::Logs, keys: &[String]) -> Vec<Value> {
    keys.iter()
        .map(|k| k.to_ascii_lowercase())
        .filter_map(|k| match galeed_roster::judge_of(logs, &k) {
            galeed_roster::JudgeReading::Judge { document, .. } => Some(document.raw.clone()),
            _ => None,
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub fn basis(net: &Net, dir: &Path, docs: &[Value], root: &str, amanah: Option<&Value>, registry: Option<(u64, &str)>) -> Result<Result<Value, Value>, Misuse> {
    let mut docs = docs.to_vec();
    let registry_docs_read = registry.filter(|(c, r)| !r.is_empty() && !galeed_chain::nodes::undeployed(*c, r));
    if let (true, Some((chain, r))) = (docs.is_empty(), registry_docs_read) {
        let eps = net.endpoints(&[chain])?;
        let keys = crate::ledger::lineage_keys(dir, root);
        match registry_docs(net, &eps, chain, r, &keys) {
            Ok(found) => docs = found,
            Err(face) => return Ok(Err(face)),
        }
    }
    let chain = match registry {
        Some((c, _)) => c,
        None => match docs.iter().filter_map(crate::basisgen::doc_basis).flat_map(|b| crate::basisgen::chain_ids_of(&[b])).next() {
            Some(c) => c,
            None => return Ok(Err(cmd::refused(crate::codes::Reason::NoBasis, vec![(n::K_DOC, Value::Int(docs.len() as u64))]))),
        },
    };
    crate::basisgen::seat_basis(net, dir, root, chain, registry.map(|(_, r)| r).filter(|r| !r.is_empty()), &docs, amanah)
}

pub fn chain_head(read: Result<Value, Value>) -> Result<u64, Value> {
    match read {
        Ok(v) => v.as_str().and_then(galeed_chain::chaintime::hex_quantity).ok_or_else(|| crate::cmd::obj(vec![("reading", crate::cmd::s(galeed_chain::consensus::SOURCING_UNAVAILABLE)), ("green", Value::Bool(false)), ("value", v)])),
        Err(face) => Err(face),
    }
}


pub fn gate_verb(o: &Opts, verb: Verb, root: &str, dir: &Path) -> Result<Option<Value>, Misuse> {
    Ok(gate_verb_said(o, verb, root, dir)?.err())
}

pub fn says_sourcing(answer: Value, gate: &'static str) -> Value {
    if answer.get(n::K_OK) != Some(&Value::Bool(true)) {
        return answer;
    }
    let had = match answer.get(n::K_SOURCING).and_then(Value::as_str) {
        Some(x) if x == galeed_chain::consensus::SOURCING_SINGLE => galeed_chain::consensus::SOURCING_SINGLE,
        Some(x) if x == galeed_chain::logs::SOURCING_INDEXED => galeed_chain::logs::SOURCING_INDEXED,
        _ => galeed_chain::consensus::SOURCING_AGREED,
    };
    cmd::with(answer, n::K_SOURCING, cmd::s(galeed_venue::read::weaker(had, gate)))
}

pub fn gate_verb_said(o: &Opts, verb: Verb, root: &str, dir: &Path) -> Result<Result<&'static str, Value>, Misuse> {
    match verb.exit() {
        Some(x) => gate_said(o, x, root, dir),
        None => Ok(Ok(galeed_chain::consensus::SOURCING_AGREED)),
    }
}

pub fn pile_or_empty(dir: &Path) -> Result<Pile, Value> {
    if !galeed_store::local::exists(dir) {
        return Ok(Pile::default());
    }
    crate::ledger::pile(&dir.to_path_buf())
}

pub const GATE_SINGLE: [&str; 5] = [n::O_BASIS, n::O_REGISTRY, n::O_CHAIN, n::O_REPLAY, n::O_RECORD];

pub fn gate(o: &Opts, exit: Exit, root: &str, dir: &Path) -> Result<Option<Value>, Misuse> {
    Ok(gate_said(o, exit, root, dir)?.err())
}

pub fn gate_said(o: &Opts, exit: Exit, root: &str, dir: &Path) -> Result<Result<&'static str, Value>, Misuse> {
    let (g, scan, sourcing) = match reading(o, root, dir)? {
        Ok(r) => r,
        Err(face) => return Ok(Err(face)),
    };
    if let Some(data) = data_of(dir, root) {
        if let Err(why) = settle(&data, root, &g, false, false) {
            return Ok(Err(cmd::refused(crate::codes::Reason::Store, vec![(n::K_TOKEN, cmd::s(&why))])));
        }
    }
    Ok(match g.face(exit) {
        Some(f) => Err(match scan {
            Some(face) => cmd::with(f, n::K_SCAN, face),
            None => f,
        }),
        None => Ok(sourcing),
    })
}

fn reading(o: &Opts, root: &str, dir: &Path) -> Result<Result<(Gate, Option<Value>, &'static str), Value>, Misuse> {
    let unread = galeed_chain::consensus::SOURCING_SINGLE;
    let chain = cmd::chain(o)?;
    if o.many(n::O_RPC).is_empty() && !crate::net::rows_over(o, chain)?.iter().any(|r| r.chain == chain) {
        return Ok(Ok((Gate::Unreadable { why: Unread::Unset, chain: Some(chain), who: Vec::new() }, None, unread)));
    }
    let net = Net::wide(o, chain)?;
    let pile = match pile_or_empty(dir) {
        Ok(p) => p,
        Err(face) => return Ok(Err(crate::ledger::store_refused(face))),
    };
    let basis = match o.get(n::O_BASIS) {
        Some(b) => cmd::read_json(b)?,
        None => {
            let mut docs: Vec<Value> = o.many(n::O_DOC).iter().map(|d| cmd::read_json(d)).collect::<Result<_, _>>()?;
            if let Some(d) = o.get(n::O_DOC).filter(|_| docs.is_empty()) {
                docs.push(cmd::read_json(d)?);
            }
            let registry = match o.get(n::O_REGISTRY) {
                Some(r) => Some((cmd::chain(o)?, cmd::text(r)?.to_ascii_lowercase())),
                None => None,
            };
            match basis(&net, dir, &docs, root, None, registry.as_ref().map(|(c, r)| (*c, r.as_str())))? {
                Ok(b) => b,
                Err(face) if face.get(n::K_REASON).and_then(Value::as_str) == Some(crate::codes::Reason::Store.as_str()) => return Ok(Err(face)),
                Err(face) => return Ok(Ok((Gate::Unreadable { why: unread_of(&face), chain: None, who: galeed_chain::consensus::who_in(&face) }, Some(face), unread))),
            }
        }
    };
    Ok(Ok(match crate::ledger::scan_input(&net, &basis, root)? {
        crate::ledger::Scanned::Failed(face) => (Gate::Unreadable { why: unread_of(&face), chain: None, who: galeed_chain::consensus::who_in(&face) }, Some(face), unread),
        scanned => {
            let sourcing = match &scanned {
                crate::ledger::Scanned::Input { sourcing, .. } if *sourcing == galeed_chain::consensus::SOURCING_AGREED => galeed_chain::consensus::SOURCING_AGREED,
                _ => galeed_chain::consensus::SOURCING_SINGLE,
            };
            (gate_of(scanned, &pile)?, None, sourcing)
        }
    }))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    V1Init,
    V1Amanah,
    V1Judgment,
    V1Resignation,
    V1Annotation,
    V1Succession,
    V1ClearDelegation,
    V1Keybinding,
    V1Dispatch,
    V1Anchor,
    V1Audit,
    V1Proofkit,
    V1Show,
    V1Verify,
    V1Export,
    V1Import,
    V1KitFetch,
    V1AnchorPending,
    KeyNew,
    KeyImport,
    KeyExport,
    KeyList,
    KeyDelete,
    VaultStatus,
    VaultBackup,
    VaultInit,
    PapersNoteSign,
    PapersNoteCheck,
    PapersNoteEntry,
    PapersPassSign,
    PapersPassCheck,
    PapersReportSign,
    PapersReportCheck,
    PapersPair,
    PapersRefusalSign,
    PapersRefusalCheck,
    PapersPairRefusal,
    PapersQrEncode,
    PapersQrDecode,
    PapersDoor,
    PapersResolveBench,
    PapersServiceCheck,
    PapersServiceOf,
    PapersServing,
    V3AmanahResolve,
    V3RegistryDoc,
    V3JudgeDocPublish,
    V3TermsVerify,
    V3VenueCheck,
    V3VenueOutcome,
    V3VenueDiscover,
    V3VenueAcceptAuto,
    V3VenueCommit,
    V3QuoteEncode,
    V3JudgmentExport,
    V3Disclaim,
    RosterBuild,
    RosterCovenantPublish,
    RosterGuildCardPublish,
    RosterDiff,
    RosterFetch,
    RosterRouterDeploy,
    RosterVerify,
    RosterProposalStatus,
    BenchBenchReport,
    ZikaronFind,
    ZikaronKits,
    HandOver,
    TakeOver,
    Mcp,
}

impl Verb {
    pub const ALL: [Verb; 70] = [
        Verb::V1Init,
        Verb::V1Amanah,
        Verb::V1Judgment,
        Verb::V1Resignation,
        Verb::V1Annotation,
        Verb::V1Succession,
        Verb::V1ClearDelegation,
        Verb::V1Keybinding,
        Verb::V1Dispatch,
        Verb::V1Anchor,
        Verb::V1Audit,
        Verb::V1Proofkit,
        Verb::V1Show,
        Verb::V1Verify,
        Verb::V1Export,
        Verb::V1Import,
        Verb::V1KitFetch,
        Verb::V1AnchorPending,
        Verb::KeyNew,
        Verb::KeyImport,
        Verb::KeyExport,
        Verb::KeyList,
        Verb::KeyDelete,
        Verb::VaultStatus,
        Verb::VaultBackup,
        Verb::VaultInit,
        Verb::PapersNoteSign,
        Verb::PapersNoteCheck,
        Verb::PapersNoteEntry,
        Verb::PapersPassSign,
        Verb::PapersPassCheck,
        Verb::PapersReportSign,
        Verb::PapersReportCheck,
        Verb::PapersPair,
        Verb::PapersRefusalSign,
        Verb::PapersRefusalCheck,
        Verb::PapersPairRefusal,
        Verb::PapersQrEncode,
        Verb::PapersQrDecode,
        Verb::PapersDoor,
        Verb::PapersResolveBench,
        Verb::PapersServiceCheck,
        Verb::PapersServiceOf,
        Verb::PapersServing,
        Verb::V3AmanahResolve,
        Verb::V3RegistryDoc,
        Verb::V3JudgeDocPublish,
        Verb::V3TermsVerify,
        Verb::V3VenueCheck,
        Verb::V3VenueOutcome,
        Verb::V3VenueDiscover,
        Verb::V3VenueAcceptAuto,
        Verb::V3VenueCommit,
        Verb::V3QuoteEncode,
        Verb::V3JudgmentExport,
        Verb::V3Disclaim,
        Verb::RosterBuild,
        Verb::RosterCovenantPublish,
        Verb::RosterGuildCardPublish,
        Verb::RosterDiff,
        Verb::RosterFetch,
        Verb::RosterRouterDeploy,
        Verb::RosterVerify,
        Verb::RosterProposalStatus,
        Verb::BenchBenchReport,
        Verb::ZikaronFind,
        Verb::ZikaronKits,
        Verb::HandOver,
        Verb::TakeOver,
        Verb::Mcp,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Verb::V1Init => n::V_INIT,
            Verb::V1Amanah => n::V_AMANAH,
            Verb::V1Judgment => n::V_JUDGMENT,
            Verb::V1Resignation => n::V_RESIGNATION,
            Verb::V1Annotation => n::V_ANNOTATION,
            Verb::V1Succession => n::V_SUCCESSION,
            Verb::V1ClearDelegation => n::V_CLEAR_DELEGATION,
            Verb::V1Keybinding => n::V_KEYBINDING,
            Verb::V1Dispatch => n::V_DISPATCH,
            Verb::V1Anchor => n::V_ANCHOR,
            Verb::V1Audit => n::V_AUDIT,
            Verb::V1Proofkit => n::V_PROOFKIT,
            Verb::V1Show => n::V_SHOW,
            Verb::V1Verify => n::V_VERIFY,
            Verb::V1Export => n::V_EXPORT,
            Verb::V1Import => n::V_IMPORT,
            Verb::V1KitFetch => n::V_KIT_FETCH,
            Verb::V1AnchorPending => n::V_ANCHOR_PENDING,
            Verb::KeyNew => n::KEY_NEW,
            Verb::KeyImport => n::KEY_IMPORT,
            Verb::KeyExport => n::KEY_EXPORT,
            Verb::KeyList => n::KEY_LIST,
            Verb::KeyDelete => n::KEY_DELETE,
            Verb::VaultStatus => n::VAULT_STATUS,
            Verb::VaultBackup => n::VAULT_BACKUP,
            Verb::VaultInit => n::VAULT_INIT,
            Verb::PapersNoteSign => n::P_NOTE_SIGN,
            Verb::PapersNoteCheck => n::P_NOTE_CHECK,
            Verb::PapersNoteEntry => n::P_NOTE_ENTRY,
            Verb::PapersPassSign => n::P_PASS_SIGN,
            Verb::PapersPassCheck => n::P_PASS_CHECK,
            Verb::PapersReportSign => n::P_REPORT_SIGN,
            Verb::PapersReportCheck => n::P_REPORT_CHECK,
            Verb::PapersPair => n::P_PAIR,
            Verb::PapersRefusalSign => n::P_REFUSAL_SIGN,
            Verb::PapersRefusalCheck => n::P_REFUSAL_CHECK,
            Verb::PapersPairRefusal => n::P_PAIR_REFUSAL,
            Verb::PapersQrEncode => n::P_QR_ENCODE,
            Verb::PapersQrDecode => n::P_QR_DECODE,
            Verb::PapersDoor => n::P_DOOR,
            Verb::PapersResolveBench => n::P_RESOLVE_BENCH,
            Verb::PapersServiceCheck => n::P_SERVICE_CHECK,
            Verb::PapersServiceOf => n::P_SERVICE_OF,
            Verb::PapersServing => n::P_SERVING,
            Verb::V3AmanahResolve => n::V_AMANAH_RESOLVE,
            Verb::V3RegistryDoc => n::V_REGISTRY_DOC,
            Verb::V3JudgeDocPublish => n::V_JUDGE_DOC_PUBLISH,
            Verb::V3TermsVerify => n::V_TERMS_VERIFY,
            Verb::V3VenueCheck => n::V_VENUE_CHECK,
            Verb::V3VenueOutcome => n::V_VENUE_OUTCOME,
            Verb::V3VenueDiscover => n::V_VENUE_DISCOVER,
            Verb::V3VenueAcceptAuto => n::V_VENUE_ACCEPT_AUTO,
            Verb::V3VenueCommit => n::V_VENUE_COMMIT,
            Verb::V3QuoteEncode => n::V_QUOTE_ENCODE,
            Verb::V3JudgmentExport => n::V_JUDGMENT_EXPORT,
            Verb::V3Disclaim => n::V_DISCLAIM,
            Verb::RosterBuild => n::R_BUILD_VERB,
            Verb::RosterCovenantPublish => n::V_COVENANT_PUBLISH,
            Verb::RosterGuildCardPublish => n::V_GUILD_CARD_PUBLISH,
            Verb::RosterDiff => n::R_DIFF_VERB,
            Verb::RosterFetch => n::R_FETCH_VERB,
            Verb::RosterRouterDeploy => n::V_ROUTER_DEPLOY,
            Verb::RosterVerify => n::R_VERIFY_VERB,
            Verb::RosterProposalStatus => n::R_PROPOSAL_STATUS_VERB,
            Verb::BenchBenchReport => n::V_BENCH_REPORT,
            Verb::ZikaronFind => n::ZK_FIND_VERB,
            Verb::ZikaronKits => n::ZK_KITS_VERB,
            Verb::HandOver => n::V_HAND_OVER,
            Verb::TakeOver => n::V_TAKE_OVER,
            Verb::Mcp => n::V_MCP,
        }
    }

    pub fn exit(self) -> Option<Exit> {
        match self {
            Verb::V1Init => None,
            Verb::V1Amanah => None,
            Verb::V1Judgment => None,
            Verb::V1Resignation => None,
            Verb::V1Annotation => None,
            Verb::V1Succession => None,
            Verb::V1ClearDelegation => None,
            Verb::V1Keybinding => None,
            Verb::V1Dispatch => None,
            Verb::V1Anchor => Some(Exit::Anchor),
            Verb::V1AnchorPending => Some(Exit::Anchor),
            Verb::V1Audit => None,
            Verb::V1Proofkit => None,
            Verb::V1Show => None,
            Verb::V1Verify => None,
            Verb::V1Export => Some(Exit::BundleExport),
            Verb::V1Import => None,
            Verb::V1KitFetch => None,
            Verb::KeyNew => None,
            Verb::KeyImport => None,
            Verb::KeyExport => None,
            Verb::KeyList => None,
            Verb::KeyDelete => None,
            Verb::VaultStatus => None,
            Verb::VaultBackup => None,
            Verb::VaultInit => None,
            Verb::PapersNoteSign => Some(Exit::DispatchIssue),
            Verb::PapersNoteCheck => None,
            Verb::PapersNoteEntry => None,
            Verb::PapersPassSign => None,
            Verb::PapersPassCheck => None,
            Verb::PapersReportSign => None,
            Verb::PapersReportCheck => None,
            Verb::PapersPair => None,
            Verb::PapersRefusalSign => None,
            Verb::PapersRefusalCheck => None,
            Verb::PapersPairRefusal => None,
            Verb::PapersQrEncode => None,
            Verb::PapersQrDecode => None,
            Verb::PapersDoor => None,
            Verb::PapersResolveBench => None,
            Verb::PapersServiceCheck => None,
            Verb::PapersServiceOf => None,
            Verb::PapersServing => None,
            Verb::V3AmanahResolve => None,
            Verb::V3RegistryDoc => None,
            Verb::V3JudgeDocPublish => Some(Exit::JudgeDocPublish),
            Verb::V3TermsVerify => None,
            Verb::V3VenueCheck => None,
            Verb::V3VenueOutcome => None,
            Verb::V3VenueDiscover => None,
            Verb::V3VenueAcceptAuto => None,
            Verb::V3VenueCommit => None,
            Verb::V3QuoteEncode => None,
            Verb::V3JudgmentExport => Some(Exit::VerdictExport),
            Verb::V3Disclaim => None,
            Verb::RosterBuild => None,
            Verb::RosterCovenantPublish => None,
            Verb::RosterGuildCardPublish => None,
            Verb::RosterDiff => None,
            Verb::RosterFetch => None,
            Verb::RosterRouterDeploy => None,
            Verb::RosterVerify => None,
            Verb::RosterProposalStatus => None,
            Verb::BenchBenchReport => None,
            Verb::ZikaronFind => None,
            Verb::ZikaronKits => None,
            Verb::HandOver => None,
            Verb::TakeOver => None,
            Verb::Mcp => None,
        }
    }


    pub fn of(name: &str) -> Option<Verb> {
        Verb::ALL.into_iter().find(|v| v.name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_exit_state_is_kept_once_and_every_mint_asks_it() {
        let data = std::env::temp_dir().join(format!("gl-exit-state-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let addr = "0x2222222222222222222222222222222222222222";
        let dir = galeed_store::places::ledger_dir(&data, addr).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!behind(&data, addr), "no state: not behind");
        assert_eq!(data_of(&dir, addr).as_deref(), Some(data.as_path()), "the ledger's data directory");
        let missing = vec!["0x01".to_string()];
        settle(&data, addr, &Gate::Behind { missing: missing.clone(), report: Value::Null }, false, false).unwrap();
        assert_eq!(state(&data, addr).behind, missing);
        assert!(behind(&data, addr), "behind: every mint refused (`Port::pen`)");
        settle(&data, addr, &Gate::Unreadable { why: Unread::Unreachable, chain: None, who: Vec::new() }, false, false).unwrap();
        assert!(behind(&data, addr), "an unread chain leaves being behind as the last real reading said");
        settle(&data, addr, &Gate::Pass(Value::Null), false, false).unwrap();
        assert!(!behind(&data, addr), "a pass clears it");
        settle(&data, addr, &Gate::Unreadable { why: Unread::Unreachable, chain: None, who: Vec::new() }, false, true).unwrap();
        assert!(behind(&data, addr), "the fault-injection flag files an unread chain as behind");
        let alone = data.join("alone-ledger");
        std::fs::create_dir_all(&alone).unwrap();
        assert_eq!(data_of(&alone, addr), None, "a ledger outside any data directory has no papers to read");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_named_basis_failure_is_said_as_itself_never_as_unreachable() {
        let face = |reason: &str| Value::Obj(vec![(n::K_OK.to_string(), Value::Bool(false)), (n::K_REASON.to_string(), Value::Str(reason.to_string()))]);
        assert_eq!(unread_of(&face(galeed::audit::NO_LABEL)), Unread::NoLabel);
        assert_eq!(unread_of(&face(crate::codes::Reason::NoBasis.as_str())), Unread::NoBasis);
        assert_eq!(unread_of(&face("E_SOMETHING")), Unread::Unreachable);
    }

    #[test]
    fn a_scan_refusal_of_its_own_is_never_said_as_unreachable() {
        use galeed_scan::scan::ScanError;
        let refused = [
            ScanError::ChainMismatch { want: 1, said: 2 },
            ScanError::OutsideBasis,
            ScanError::PastHead { chain_id: 1, to_block: 9, head: 8 },
            ScanError::Undeployed { chain_id: 1 },
        ];
        for e in refused {
            assert_eq!(unread_of(&e.face()), Unread::Refused, "{}", e.kind());
        }
        assert_eq!(unread_of(&ScanError::Unread { what: "logs" }.face()), Unread::Unreachable, "a question no node answered is a reading");
        assert_eq!(unread_of(&ScanError::ReceiptUnreadable { chain_id: 1, tx: "0x1".into(), unread: Vec::new() }.face()), Unread::Unreachable);
        assert_eq!(unread_of(&ScanError::NoLabel.face()), Unread::NoLabel);
        for k in galeed_scan::scan::KINDS {
            let filed = SCAN_REFUSALS.contains(&k) || ["unread", "receipt-unreadable", galeed_scan::scan::NO_AUDIT, galeed::audit::NO_LABEL].contains(&k);
            assert!(filed, "a scan failure kind no table files: {k}");
        }
        assert!(Unread::ALL.iter().any(|u| u.name() == "scan-refused"));
    }

    #[test]
    fn an_undeployed_registrys_read_error_is_never_filed_as_unreachable() {
        use galeed_venue::read::ReadError;
        let e = ReadError::Undeployed { what: "logs", chain_id: 1 };
        for reason in [crate::codes::Reason::Read, crate::codes::Reason::VenueRead] {
            let f = cmd::read_refused(reason, &e, vec![]);
            assert_eq!(f.get(n::K_REASON).and_then(Value::as_str), Some(crate::codes::Reason::DeskRule.as_str()), "{f:?}");
            assert_eq!(f.get(n::K_TOKEN).and_then(Value::as_str), Some(galeed_chain::logs::UNDEPLOYED), "{f:?}");
            assert_eq!(unread_of(&f), Unread::Refused);
        }
        let unread = ReadError::Unread { what: "logs", reading: galeed_chain::consensus::SOURCING_UNAVAILABLE.into(), who: Vec::new() };
        let f = cmd::read_refused(crate::codes::Reason::Read, &unread, vec![]);
        assert_eq!(f.get(n::K_REASON).and_then(Value::as_str), Some(crate::codes::Reason::Read.as_str()));
        assert_eq!(unread_of(&f), Unread::Unreachable, "a read not had stays a reading");
    }

    #[test]
    fn a_disagreeing_head_read_is_filed_as_disagreed_wherever_the_reading_sits() {
        let reading = |kind: &str| Value::Obj(vec![("green".into(), Value::Bool(false)), ("reading".into(), Value::Str(kind.into()))]);
        let wrapped = |kind: &str| cmd::refused(crate::codes::Reason::Read, vec![(n::K_ERROR, reading(kind))]);
        assert_eq!(unread_of(&wrapped(galeed_chain::consensus::SOURCING_DISAGREED)), Unread::Disagreed);
        assert_eq!(unread_of(&wrapped(galeed_chain::consensus::SOURCING_UNAVAILABLE)), Unread::Unreachable);
        assert_eq!(unread_of(&reading(galeed_chain::consensus::SOURCING_DISAGREED)), Unread::Disagreed);
        assert_eq!(unread_of(&reading(Unread::Limited.name())), Unread::Limited);
        assert_eq!(unread_of(&Value::Obj(vec![])), Unread::Unreachable);
    }

    #[test]
    fn the_verb_table_is_the_dispatch_table_and_each_verb_is_classified_once() {
        let listed: Vec<&str> = crate::verbs::VERBS.iter().copied().filter(|v| *v != n::V_CONTRACT && !crate::app_own::ROWS.iter().any(|(a, _, _)| a == v)).collect();
        assert_eq!(listed.len(), Verb::ALL.len(), "分派表与动词闭集同数");
        for v in &listed {
            assert!(Verb::of(v).is_some(), "{v} 在分派表里而不在闭集里");
        }
        for (i, v) in Verb::ALL.iter().enumerate() {
            assert_eq!(Verb::of(v.name()), Some(*v), "{} 认回来不是它自己", v.name());
            assert!(!Verb::ALL[..i].contains(v));
        }
    }

    #[test]
    fn the_cli_exits_are_the_five_that_carry_ledger_facts() {
        let exits: Vec<&str> = Verb::ALL.iter().filter(|v| v.exit().is_some()).map(|v| v.name()).collect();
        assert_eq!(exits, vec![n::V_ANCHOR, n::V_EXPORT, n::V_ANCHOR_PENDING, n::P_NOTE_SIGN, n::V_JUDGE_DOC_PUBLISH, n::V_JUDGMENT_EXPORT]);
        assert!(Verb::of(n::VAULT_BACKUP).and_then(Verb::exit).is_none(), "整机备份不算出口");
    }

    #[test]
    fn an_entry_the_chain_holds_and_this_machine_does_not_is_behind() {
        let row = |k: &str, h: &str| Value::Obj(vec![(k.to_string(), cmd::s(h))]);
        let rep = |label: &str, anchored: Vec<Value>, missing: Vec<Value>, unproven: Vec<Value>| {
            Value::Obj(vec![
                ("anchored".to_string(), Value::Arr(anchored)),
                ("label".to_string(), cmd::s(label)),
                ("missing".to_string(), Value::Arr(missing)),
                ("unproven".to_string(), Value::Arr(unproven)),
            ])
        };
        let (a, b, c) = (format!("0x{}", "aa".repeat(32)), format!("0x{}", "bb".repeat(32)), format!("0x{}", "cc".repeat(32)));
        let none = std::collections::BTreeSet::new();
        let all: std::collections::BTreeSet<String> = [a.clone(), b.clone(), c.clone()].into_iter().collect();
        assert!(matches!(judge(rep(galeed::audit::LABEL_COMPLETE, vec![], vec![], vec![]), &none), Gate::Pass(_)), "链上无一条:过");
        for (label, r) in [
            (galeed::audit::LABEL_COMPLETE, rep(galeed::audit::LABEL_COMPLETE, vec![row("entry_id", &a)], vec![], vec![])),
            (galeed::audit::LABEL_GAPS, rep(galeed::audit::LABEL_GAPS, vec![], vec![row("hash", &b)], vec![])),
            (galeed::audit::LABEL_UNPROVEN, rep(galeed::audit::LABEL_UNPROVEN, vec![], vec![], vec![row("hash", &c)])),
        ] {
            assert_eq!(judge(r.clone(), &none).refusal(), Some(R_BEHIND), "{label}:链上有、本机无,落后");
            assert!(matches!(judge(r, &all), Gate::Pass(_)), "{label}:本机都有,过");
        }
        assert_eq!(judge(rep(galeed::audit::LABEL_BROKEN_CHAIN, vec![], vec![], vec![]), &all).refusal(), Some(R_BROKEN), "断即照原名拒");
        assert!(matches!(judge(galeed::audit::no_label(), &all), Gate::Unreadable { why: Unread::NoLabel, .. }), "无标签不说成连不上");
        assert_eq!(unread_of(&galeed::audit::no_label()), Unread::NoLabel);
        assert_eq!(unread_of(&cmd::refused(crate::codes::Reason::NoBasis, vec![])), Unread::NoBasis, "建不出基准不说成连不上");
    }

    #[test]
    fn an_exit_that_went_through_says_how_its_gate_read() {
        use galeed_chain::consensus::{SOURCING_AGREED as A, SOURCING_SINGLE as S};
        let ok = || cmd::obj(vec![(n::K_OK, Value::Bool(true))]);
        let said = |v: &Value| v.get(n::K_SOURCING).and_then(Value::as_str).map(str::to_string);
        assert_eq!(said(&says_sourcing(ok(), S)).as_deref(), Some(S), "闸只一家作证");
        assert_eq!(said(&says_sourcing(ok(), A)).as_deref(), Some(A), "闸两家同读");
        let sent_single = cmd::with(ok(), n::K_SOURCING, cmd::s(S));
        assert_eq!(said(&says_sourcing(sent_single, A)).as_deref(), Some(S), "发送那一侧只一家,照说只一家");
        let sent_agreed = cmd::with(ok(), n::K_SOURCING, cmd::s(A));
        assert_eq!(said(&says_sourcing(sent_agreed, S)).as_deref(), Some(S), "闸只一家,压过发送那一侧");
        let refused = cmd::refused(crate::codes::Reason::Read, vec![]);
        assert_eq!(says_sourcing(refused.clone(), S), refused, "拒的答一字不动");
    }
}
