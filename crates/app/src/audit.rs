use galeed::json::Value;
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender};

pub mod key {
    pub const LABEL: &str = "label";
    pub const FINDINGS: &str = "findings";
    pub const NAME: &str = "name";
    pub const ENTRY_ID: &str = "entry_id";
    pub const POSITION: &str = "position";
    pub const MISSING: &str = "missing";
    pub const HASH: &str = "hash";
    pub const MALFORMED: &str = "malformed";
    pub const EXCLUDED: &str = "excluded";
    pub const UNPROVEN: &str = "unproven";
    pub const UNKNOWN_TYPE: &str = "unknown_type";
    pub const ENTRY_TYPE: &str = "entryType";
    pub const TOKEN: &str = "token";
    pub const SEQ: &str = "seq";
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    BrokenChain,
    Unavailable,
    Gaps,
    Complete,
    NoLabel,
    NoneThisRound,
}

impl State {
    pub const ALL: [State; 6] = [State::BrokenChain, State::Unavailable, State::Gaps, State::Complete, State::NoLabel, State::NoneThisRound];

    pub fn of(report: Option<&Value>) -> State {
        let Some(r) = report else { return State::NoneThisRound };
        match r.get(key::LABEL).and_then(Value::as_str) {
            Some(l) if l == galeed::audit::LABEL_BROKEN_CHAIN => State::BrokenChain,
            Some(l) if l == galeed::audit::LABEL_UNPROVEN => State::Unavailable,
            Some(l) if l == galeed::audit::LABEL_GAPS => State::Gaps,
            Some(l) if l == galeed::audit::LABEL_COMPLETE => State::Complete,
            _ => State::NoLabel,
        }
    }


    pub fn key(self) -> &'static str {
        match self {
            State::BrokenChain => "audit.state.broken",
            State::Unavailable => "audit.state.unavailable",
            State::Gaps => "audit.state.gaps",
            State::Complete => "audit.state.complete",
            State::NoLabel => "audit.state.no-label",
            State::NoneThisRound => "audit.state.none",
        }
    }

    pub fn sentence(self) -> crate::lang::Key {
        match self {
            State::BrokenChain => crate::lang::Key::AuditStateBroken,
            State::Unavailable => crate::lang::Key::AuditStateUnavailable,
            State::Gaps => crate::lang::Key::U3CheckSomeMissing,
            State::Complete => crate::lang::Key::AuditStateComplete,
            State::NoLabel => crate::lang::Key::AuditStateNoLabel,
            State::NoneThisRound => crate::lang::Key::AuditStateNone,
        }
    }

    pub fn entry(self) -> Option<&'static str> {
        match self {
            State::NoLabel => Some(ENTRY_FIX_BASIS),
            State::NoneThisRound => Some(ENTRY_RESCAN),
            _ => None,
        }
    }
}

pub const ENTRY_FIX_BASIS: &str = "audit.entry.fix-basis";
pub const ENTRY_RESCAN: &str = "audit.entry.rescan";

pub fn writes_locked(report: Option<&Value>) -> bool {
    report.is_some_and(galeed::audit::broken_chain)
}


pub fn draft_label(walked: &galeed::draft::Draft) -> &'static str {
    if walked.hard {
        galeed::audit::LABEL_BROKEN_CHAIN
    } else if walked.clean() {
        galeed::audit::LABEL_COMPLETE
    } else {
        galeed::audit::LABEL_GAPS
    }
}

pub fn broken_at(report: Option<&Value>) -> Option<u64> {
    let seq_of = |f: &Value| match f.get("seq").or_else(|| f.get("args").and_then(|a| a.get("seq"))) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    };
    match report?.get("findings") {
        Some(Value::Arr(a)) => a.iter().find_map(seq_of),
        _ => None,
    }
}

pub fn write_blocked(report: Option<&Value>) -> Option<crate::actions::Refusal> {
    writes_locked(report).then(|| crate::actions::Refusal::named(crate::state::GREY_BROKEN_CHAIN.to_string()))
}

pub fn write_blocked_at(data: &Path, account: &str) -> Option<crate::actions::Refusal> {
    write_blocked(last(data, account).as_ref())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gaps {
    pub seq_gap: Vec<(String, u64)>,
    pub missing: Vec<(String, Option<&'static str>)>,
}

pub const AS_MALFORMED: &str = galeed::audit::CARRIED_MALFORMED;

pub fn gaps(report: &Value) -> Gaps {
    let mut out = Gaps::default();
    if let Some(Value::Arr(fs)) = report.get(key::FINDINGS) {
        for f in fs {
            if f.get(key::NAME).and_then(Value::as_str) == Some(galeed::audit::SEQ_GAP) {
                let at = match f.get(key::POSITION) {
                    Some(Value::Int(n)) => *n,
                    _ => 0,
                };
                out.seq_gap.push((f.get(key::ENTRY_ID).and_then(Value::as_str).unwrap_or_default().to_string(), at));
            }
        }
    }
    let ids = |k: &str, member: &str| -> Vec<String> {
        match report.get(k) {
            Some(Value::Arr(rows)) => rows.iter().filter_map(|r| r.get(member).and_then(Value::as_str).map(str::to_string)).collect(),
            _ => Vec::new(),
        }
    };
    let malformed = ids(key::MALFORMED, key::ENTRY_ID);
    let excluded = ids(key::EXCLUDED, key::ENTRY_ID);
    let carried: Vec<String> = match report.get(key::FINDINGS) {
        Some(Value::Arr(fs)) => fs
            .iter()
            .filter(|f| f.get(key::NAME).and_then(Value::as_str) == Some(galeed::audit::CARRIED_MALFORMED))
            .filter_map(|f| f.get(key::ENTRY_ID).and_then(Value::as_str).map(str::to_string))
            .collect(),
        _ => Vec::new(),
    };
    if let Some(Value::Arr(rows)) = report.get(key::MISSING) {
        for r in rows {
            let h = r.get(key::HASH).and_then(Value::as_str).unwrap_or_default().to_string();
            let says = if carried.contains(&h) {
                Some(SAYS_CARRIED)
            } else if malformed.contains(&h) {
                Some(SAYS_MALFORMED)
            } else if excluded.contains(&h) {
                Some(SAYS_EXCLUDED)
            } else {
                None
            };
            out.missing.push((h, says));
        }
    }
    out
}


pub const SAYS_MALFORMED: &str = "audit.missing.malformed";
pub const SAYS_EXCLUDED: &str = "audit.missing.excluded";
pub const SAYS_CARRIED: &str = "audit.missing.carried";

pub fn unproven(report: &Value) -> Vec<String> {
    match report.get(key::UNPROVEN) {
        Some(Value::Arr(rows)) => rows.iter().filter_map(|r| r.as_str().map(str::to_string).or_else(|| r.get(key::HASH).and_then(Value::as_str).map(str::to_string))).collect(),
        _ => Vec::new(),
    }
}

pub fn faults(report: &Value) -> Option<usize> {
    use galeed::tokens::Key as T;
    let items = crate::auditx::items(report);
    let n = |k: T| items.iter().find(|i| i.key == k.as_str()).and_then(|i| i.count);
    let counted = [T::Findings, T::Missing, T::Malformed, T::Void, T::Unproven].map(n);
    if counted.iter().all(Option::is_none) && n(T::UnknownType).is_none() {
        return None;
    }
    Some(counted.iter().flatten().sum::<usize>() + unknown_faults(report))
}

pub fn unknown_faults(report: &Value) -> usize {
    unknown_types(report).1.iter().map(|(_, c)| *c).sum()
}

pub fn unknown_types(report: &Value) -> (Vec<(String, usize)>, Vec<(String, usize)>) {
    let known = crate::ledger::kinds();
    let mut ours: Vec<(String, usize)> = Vec::new();
    let mut theirs: Vec<(String, usize)> = Vec::new();
    for (ty, n) in counted(report) {
        if known.contains(&ty.as_str()) { push(&mut ours, ty, n) } else { push(&mut theirs, ty, n) }
    }
    (ours, theirs)
}


fn counted(report: &Value) -> Vec<(String, usize)> {
    match report.get(key::UNKNOWN_TYPE) {
        Some(Value::Arr(rows)) => rows.iter().filter_map(|r| r.get(key::ENTRY_TYPE).and_then(Value::as_str).map(|t| (t.to_string(), 1))).collect(),
        _ => Vec::new(),
    }
}

pub fn entries_of<'a>(report: &'a Value, kind: &str) -> Vec<&'a str> {
    let rows = report.get(key::UNKNOWN_TYPE).and_then(Value::as_arr).map(Vec::as_slice).unwrap_or_default();
    rows.iter().filter(|r| r.get(key::ENTRY_TYPE).and_then(Value::as_str) == Some(kind)).filter_map(|r| r.get(key::ENTRY_ID).and_then(Value::as_str)).collect()
}

fn push(into: &mut Vec<(String, usize)>, ty: String, n: usize) {
    match into.iter_mut().find(|(t, _)| *t == ty) {
        Some(row) => row.1 += n,
        None => into.push((ty, n)),
    }
}

pub fn basis_for(data: &Path, addr: &str, w: &crate::publish::Wire) -> Result<Value, String> {
    crate::publish::ledger_at(data, addr).ok_or_else(|| NO_KEY.to_string())?;
    basis_on(data, addr, &home_net(data, addr, w)?)
}

pub fn basis_on(data: &Path, addr: &str, net: &galeed_cli::net::Net) -> Result<Value, String> {
    let (root, dir) = crate::publish::ledger_at(data, addr).ok_or_else(|| NO_KEY.to_string())?;
    let docs = my_docs(data, addr);
    let latest = newest_amanah(data, addr);
    let registry = crate::endpoints::registry_read(data, addr)?;
    let found = match registry.as_ref() {
        Some((c, _)) => Some(*c),
        None => crate::endpoints::home_chain(data, addr),
    };
    let chain = crate::cli_app::chain_taken(found).ok_or_else(|| galeed_cli::chain::R_CHAIN_UNSET.to_string())?;
    match galeed_cli::basisgen::seat_basis(net, &dir, &root, chain, registry.as_ref().map(|(_, a)| a.as_str()), &docs, latest.as_ref()) {
        Ok(Ok(b)) => Ok(b),
        Ok(Err(face)) => Err(says_of(&named_by(net, face))),
        Err(e) => Err(e.text()),
    }
}


pub fn parts_at(entries: &[Vec<u8>], root: &str, data: &Path, addr: &str, chain: u64, registry: Option<&str>) -> Result<Vec<Value>, String> {
    let docs = my_docs(data, addr);
    let latest = newest_amanah(data, addr);
    galeed_cli::basisgen::seat_parts_of(entries, root, chain, registry, &docs, latest.as_ref()).map_err(|face| says_of(&face))
}

pub fn to_heads<E>(parts: &[Value], first: u64, head: impl Fn(u64) -> Result<u64, E>) -> Result<(Value, Vec<(u64, E)>), E> {
    let mut heads = std::collections::BTreeMap::new();
    let mut off = Vec::new();
    for c in galeed_cli::basisgen::chain_ids_of(parts) {
        match head(c) {
            Ok(h) => {
                heads.insert(c, h);
            }
            Err(e) if c == first => return Err(e),
            Err(e) => off.push((c, e)),
        }
    }
    let read: Vec<u64> = heads.keys().copied().collect();
    let kept: Vec<Value> = parts.iter().map(|p| galeed_cli::basisgen::only_chains(p, &read)).collect();
    Ok((galeed_cli::basisgen::merge(&kept, &heads), off))
}

pub fn my_docs(data: &Path, addr: &str) -> Vec<Value> {
    crate::amanah::stored_docs(data, addr).iter().filter_map(|b| galeed::json::read_open(b)).collect()
}

pub fn newest_amanah(data: &Path, addr: &str) -> Option<Value> {
    let read = crate::ledger::read(data, addr);
    let versions = crate::amanah::personal(&crate::amanah::versions(read.rows().ok()?));
    versions.last().map(|v| v.body.clone())
}

pub fn scan_input(data: &Path, addr: &str, w: &crate::publish::Wire) -> Result<Value, String> {
    let (_, dir) = crate::publish::ledger_at(data, addr).ok_or_else(|| NO_KEY.to_string())?;
    galeed_cli::ledger::pile(&dir).map_err(|f| says_of(&f))?;
    scan_input_on(data, addr, &home_net(data, addr, w)?)
}

pub fn scan_input_on(data: &Path, addr: &str, net: &galeed_cli::net::Net) -> Result<Value, String> {
    assemble(data, addr, net).map(|a| a.value)
}

pub struct Assembled {
    pub value: Value,
    pub sourcing: &'static str,
    pub unread: Vec<Value>,
    pub silent: Vec<String>,
    pub lone: crate::own::Lone,
}

fn silent_named(net: &galeed_cli::net::Net, silent: &[String], unread: &[Value]) -> Vec<String> {
    let host = |at: &str| galeed_chain::consensus::named_place(&net.wire.place(at)).split_once("://").map(|(_, h)| h.to_string());
    let nodes: Vec<String> = net.rpcs.iter().filter_map(|u| host(u)).collect();
    let silent: Vec<&str> = silent.iter().map(String::as_str).filter(|s| crate::own::logs_chain(s).is_none_or(|c| net.nodes_on(c) > 1)).collect();
    if silent.is_empty() {
        return Vec::new();
    }
    let endpoints = unread.iter().filter_map(|u| u.get(galeed_chain::errors::K_ENDPOINT).and_then(Value::as_str));
    let mut out: Vec<String> = Vec::new();
    for h in silent.iter().copied().chain(endpoints).filter_map(host).filter(|h| nodes.contains(h)) {
        if !out.contains(&h) {
            out.push(h);
        }
    }
    if out.is_empty() { silent.iter().map(|s| crate::own::logs_chain(s).map_or_else(|| s.to_string(), |c| crate::own::chain_in(None, c))).collect() } else { out }
}

pub(crate) fn named_by(net: &galeed_cli::net::Net, face: Value) -> Value {
    let read_on = crate::scanx::unread_chain(&face);
    let host_of = |at: &str| {
        let place = if galeed_cli::names::endpoint_index(at).is_some() { net.wire.place(at) } else { at.to_string() };
        galeed_chain::consensus::named_place(&place).split_once("://").map(|(_, host)| host.to_string())
    };
    let name = |at: &str| net.whose(at).or_else(|| Some((read_on?, host_of(at)?))).map(|(chain, host)| crate::lang::who_named(&crate::lang::at_chain(chain, host)));
    fn walk(v: Value, name: &dyn Fn(&str) -> Option<String>) -> Value {
        match v {
            Value::Obj(m) => {
                let one_error = m.iter().any(|(k, _)| k == galeed_chain::errors::K_KIND);
                Value::Obj(m.into_iter().map(|(k, v)| match v {
                    Value::Str(s) if k == galeed_chain::errors::K_ENDPOINT && !one_error => {
                        let s = name(&s).unwrap_or(s);
                        (k, Value::Str(s))
                    }
                    v => (k, walk(v, name)),
                }).collect())
            }
            Value::Arr(a) => Value::Arr(a.into_iter().map(|v| walk(v, name)).collect()),
            v => v,
        }
    }
    walk(face, &name)
}

fn assemble(data: &Path, addr: &str, net: &galeed_cli::net::Net) -> Result<Assembled, String> {
    let (root, _dir) = crate::publish::ledger_at(data, addr).ok_or_else(|| NO_KEY.to_string())?;
    let basis = basis_on(data, addr, net)?;
    let scanned = galeed_cli::ledger::scan_input(net, &basis, &root);
    match scanned.map_err(|e| e.text())? {
        galeed_cli::ledger::Scanned::Failed(face) => Err(says_of(&named_by(net, face))),
        galeed_cli::ledger::Scanned::Input { value, sourcing, unread, silent } => {
            let lone = crate::own::Lone::of(&galeed_cli::basisgen::chain_ids_of(std::slice::from_ref(&basis)), |c| net.nodes_on(c), net.rpcs.len());
            let silent = silent_named(net, &silent, &unread);
            Ok(Assembled { value, sourcing, unread, silent, lone })
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Read {
    pub report: Value,
    pub silent: Vec<String>,
    pub lone: crate::own::Lone,
}

impl From<Run> for Read {
    fn from(r: Run) -> Read {
        Read { report: r.report, silent: r.input.silent, lone: r.input.lone }
    }
}

pub fn once(data: &Path, addr: &str, w: &crate::publish::Wire) -> Result<Read, String> {
    once_full(data, addr, &home_net(data, addr, w)?).map(Read::from)
}

pub fn fragment(data: &Path, addr: &str, w: &crate::publish::Wire) -> Result<Value, String> {
    assemble(data, addr, &home_net(data, addr, w)?).map(|a| a.value)
}

pub fn home_net(data: &Path, addr: &str, w: &crate::publish::Wire) -> Result<galeed_cli::net::Net, String> {
    let rows = w.clone().with_home_nodes(data, addr).reader_rows();
    if rows.is_empty() {
        return crate::publish::net_for(w);
    }
    galeed_cli::net::Net::of_rows_with(&rows, &crate::publish::indexes_for(w)).map_err(|e| crate::lang::with_detail(crate::endpoints::BAD_SHAPE, e.text()))
}

pub struct Run {
    pub report: Value,
    pub input: Assembled,
}

pub fn once_full(data: &Path, addr: &str, net: &galeed_cli::net::Net) -> Result<Run, String> {
    let input = assemble(data, addr, net)?;
    let report = galeed::audit::read_input(&input.value).map_or_else(galeed::audit::no_label, |i| galeed::audit::audit(&i));
    Ok(Run { report, input })
}

pub fn input_file_name(bytes: &[u8]) -> String {
    format!("{INPUT_FILE}-{}{}", &galeed::hexform::encode(&galeed::cryptox::sha256(bytes)).trim_start_matches("0x")[..12], galeed::json::FILE_EXT)
}

pub const INPUT_FILE: &str = "audit-input";

pub fn export_input(data: &Path, addr: &str, w: &crate::publish::Wire, folder: Option<&Path>) -> Result<std::path::PathBuf, String> {
    let run = once_full(data, addr, &home_net(data, addr, w)?)?;
    keep(data, addr, &run.report)?;
    let bytes = galeed::json::canonical(&run.input.value).map_err(|t| t.name().to_string())?;
    let at = crate::actions::export_dir(data, folder).join(input_file_name(&bytes));
    crate::actions::land_export(&at, &bytes)?;
    Ok(at)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Archive {
    pub root: std::path::PathBuf,
    pub identity: String,
}

pub const R_ARCHIVE_MANIFEST: &str = "archive-manifest";
pub const R_ARCHIVE_NO_LEDGER: &str = "archive-no-ledger";

pub fn archive_of(path: &Path) -> Result<Option<Archive>, String> {
    use galeed_store::places::{BUNDLE_MANIFEST, LEDGER};
    let manifest = |dir: &Path| -> Option<String> {
        let v = galeed::json::read_open(&galeed_store::local::read(&dir.join(BUNDLE_MANIFEST)).ok()?)?;
        v.get(galeed_cli::bundle::KEY_FILES)?.as_arr()?;
        v.get(galeed_cli::bundle::KEY_IDENTITY)?.as_str().map(|a| a.trim().to_ascii_lowercase())
    };
    let root = if path.is_dir() {
        if manifest(path).is_some() {
            path.to_path_buf()
        } else {
            match path.parent().filter(|p| path.file_name().is_some_and(|n| n == LEDGER) && manifest(p).is_some()) {
                Some(p) => p.to_path_buf(),
                None => return Err(R_ARCHIVE_MANIFEST.to_string()),
            }
        }
    } else {
        match path.parent().filter(|p| path.file_name().is_some_and(|n| n == BUNDLE_MANIFEST) && manifest(p).is_some()) {
            Some(p) => p.to_path_buf(),
            None => return Ok(None),
        }
    };
    let identity = manifest(&root).ok_or_else(|| R_ARCHIVE_MANIFEST.to_string())?;
    if !root.join(LEDGER).is_dir() {
        return Err(R_ARCHIVE_NO_LEDGER.to_string());
    }
    Ok(Some(Archive { root, identity }))
}

pub fn archive_input(a: &Archive, w: &crate::publish::Wire) -> Result<Value, String> {
    let net = crate::publish::net_for(w)?;
    let registry = w.registry.trim().to_ascii_lowercase();
    let dir = a.root.join(galeed_store::places::LEDGER);
    match galeed_cli::v1::seat_input(&net, &dir, &a.identity, w.chain_id, (!registry.is_empty()).then_some(registry.as_str()), &[], None) {
        Err(m) => Err(m.text()),
        Ok(Err(face)) | Ok(Ok(galeed_cli::ledger::Scanned::Failed(face))) => Err(says_of(&face)),
        Ok(Ok(galeed_cli::ledger::Scanned::Input { value, .. })) => Ok(value),
    }
}

pub fn door_run(data: &Path, addr: &str, w: &crate::publish::Wire, input_out: Option<&std::ffi::OsStr>) -> (Value, Option<Read>) {
    let net = match crate::publish::net_for(w) {
        Ok(n) => n,
        Err(e) => return (galeed_cli::cmd::refused(galeed_cli::codes::Reason::Scan, vec![(galeed_cli::names::K_DETAIL, galeed_cli::cmd::s(&e))]), None),
    };
    match once_full(data, addr, &net) {
        Ok(run) => {
            if let Some(out) = input_out {
                let written = galeed_cli::cmd::canon(&run.input.value).map_err(|m| m.lines().0).and_then(|b| galeed_cli::cmd::write(out, &b).map_err(|m| m.lines().0));
                if let Err(e) = written {
                    return (galeed_cli::cmd::refused(galeed_cli::codes::Reason::Store, vec![(galeed_cli::names::K_DETAIL, galeed_cli::cmd::s(&e))]), None);
                }
            }
            if let Err(e) = keep(data, addr, &run.report) {
                return (galeed_cli::cmd::refused(galeed_cli::codes::Reason::Store, vec![(galeed_cli::names::K_DETAIL, galeed_cli::cmd::s(&e))]), None);
            }
            (galeed_cli::v1::audit_face(&run.report, run.input.sourcing, run.input.unread.clone()), Some(run.into()))
        }
        Err(e) => (galeed_cli::cmd::refused(galeed_cli::codes::Reason::Scan, vec![(galeed_cli::names::K_DETAIL, galeed_cli::cmd::s(&e))]), None),
    }
}

fn says_of(face: &Value) -> String {
    crate::publish::says_of(face)
}

pub const NO_KEY: &str = "no-key";

pub const NO_WIRE: &str = crate::endpoints::R_NO_NODES;

pub const LAST_REPORT: &str = galeed_store::places::fixed::AUDIT_LAST;

fn last_path(data: &Path, addr: &str) -> Option<std::path::PathBuf> {
    galeed_store::places::papers_dir(data, addr).map(|p| p.join(LAST_REPORT))
}

pub fn last(data: &Path, addr: &str) -> Option<Value> {
    galeed::json::read_open(&galeed_store::local::read(&last_path(data, addr)?).ok()?)
}

pub fn once_kept(data: &Path, addr: &str, w: &crate::publish::Wire) -> Result<Read, String> {
    once(data, addr, w).and_then(|r| keep(data, addr, &r.report).map(|()| r))
}

pub fn keep(data: &Path, addr: &str, report: &Value) -> Result<(), String> {
    let at = last_path(data, addr).ok_or_else(|| NO_KEY.to_string())?;
    galeed_store::local::write(&at, &galeed::json::canonical(report).map_err(|t| t.name().to_string())?).map_err(|e| e.to_string())
}

pub fn forget(data: &Path, addr: &str) -> Result<(), String> {
    match last_path(data, addr) {
        Some(at) if galeed_store::local::is_file(&at) => galeed_store::local::remove_file(&at).map_err(|e| e.to_string()),
        Some(_) => Ok(()),
        None => Err(NO_KEY.to_string()),
    }
}

pub fn wire_of(data: &Path, addr: &str) -> Option<crate::publish::Wire> {
    crate::endpoints::wire(data, addr, None)
}

pub const EVERY: u64 = 900;

pub struct Clock {
    tx: Sender<Result<Read, String>>,
    rx: Receiver<Result<Read, String>>,
    running: Option<crate::desk_task::Joined<()>>,
    pub last: u64,
    pub report: Option<Value>,
    pub silent: Vec<String>,
    pub lone: crate::own::Lone,
    pub landed: u64,
    pub says: Option<String>,
    pub checked: Option<(u64, usize)>,
    pub on: Option<u64>,
    pub line: Option<u64>,
    wanted: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl Default for Clock {
    fn default() -> Clock {
        let (tx, rx) = std::sync::mpsc::channel();
        Clock { tx, rx, running: None, last: 0, report: None, silent: Vec::new(), lone: Default::default(), landed: 0, says: None, checked: None, on: None, line: None, wanted: Default::default() }
    }
}

impl Clock {
    pub fn due(&self, now: u64, locked: bool) -> bool {
        !locked && self.running.is_none() && (self.last == 0 || now.saturating_sub(self.last) >= EVERY)
    }


    pub fn start(&mut self, now: u64, data: std::path::PathBuf, addr: String, w: crate::publish::Wire, wake: Option<crate::work::Handle>) {
        self.last = now;
        let tx = self.tx.clone();
        self.wanted = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let wanted = self.wanted.clone();
        let spawned = crate::desk_task::start_named(&crate::desk_task::Kind::Audit.as_str(), move || {
            let _round = galeed_chain::phase::open();
            galeed_chain::action::keep_in(crate::sendx::record::settled_keeper());
            let still = move || wanted.load(std::sync::atomic::Ordering::SeqCst);
            let told = still.clone();
            galeed_chain::action::unwanted_when(std::sync::Arc::new(move || !told()));
            let out = once(&data, &addr, &w);
            if !still() {
                return;
            }
            let out = out.and_then(|r| keep(&data, &addr, &r.report).map(|()| r));
            if tx.send(out).is_err() {
                return;
            }
            if let Some(ctx) = wake {
                ctx.wake();
            }
        });
        match spawned {
            Ok(h) => self.running = Some(h),
            Err(e) => self.says = Some(e.to_string()),
        }
    }

    pub fn drop_running(&mut self) {
        if self.running.take().is_none() {
            return;
        }
        self.wanted.store(false, std::sync::atomic::Ordering::SeqCst);
        (self.tx, self.rx) = std::sync::mpsc::channel();
        self.checked = None;
        self.last = 0;
    }

    pub fn shutdown(&mut self, until: std::time::Instant) -> crate::desk_task::Reaped {
        let mut r = crate::desk_task::Reaped::default();
        if let Some(h) = self.running.take().filter(|h| !h.is_finished()) {
            r.flying.push(crate::desk_task::Kind::Audit);
            r.waited.push(crate::desk_task::Kind::Audit);
            r.joined = crate::desk_task::join_until(vec![h], until);
        }
        r
    }

    pub fn take(&mut self) {
        let was_running = self.running.is_some();
        self.take_result();
        if was_running && self.running.is_none() {
            self.checked = None;
        }
    }

    pub fn took(&mut self, report: Value) {
        self.took_read(Read { report, silent: Vec::new(), lone: Default::default() });
    }

    pub fn took_read(&mut self, r: Read) {
        self.says = None;
        (self.report, self.silent, self.lone) = (Some(r.report), r.silent, r.lone);
        self.landed += 1;
    }

    pub fn drop_read(&mut self) {
        (self.report, self.silent, self.lone) = (None, Vec::new(), Default::default());
    }

    fn take_result(&mut self) {
        match self.rx.try_recv() {
            Ok(Ok(r)) => {
                self.running = None;
                self.took_read(r);
            }
            Ok(Err(e)) => {
                self.running = None;
                self.says = Some(e);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                if self.running.as_ref().is_some_and(crate::desk_task::Joined::is_finished) {
                    self.running = None;
                    if self.report.is_none() && self.says.is_none() {
                        self.says = Some(BROKE.to_string());
                    }
                }
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.running = None;
                self.says = Some(BROKE.to_string());
            }
        }
    }

    pub fn running(&self) -> bool {
        self.running.is_some()
    }

    pub fn state(&self) -> State {
        State::of(self.report.as_ref())
    }

    pub fn read_short(&self) -> bool {
        self.state() == State::Complete && !self.silent.is_empty()
    }
}

pub const BROKE: &str = "audit.broke";

#[cfg(test)]
mod t16_tests {
    #[test]
    fn the_self_audit_net_of_a_home_on_two_chains_carries_each_chains_start_and_one_chain_asks_as_before() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x5au8; 16], "judge");
        let mut sh = crate::shell::Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
        crate::action::start(&mut sh);
        let (first, added) = (galeed_cli::chain::ROWS[0].id, 424_242u64);
        let start = if galeed_cli::chain::FIXED { galeed_cli::chain::ROWS[0].from_block } else { 4_000 };
        let registry = crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address");
        sh.commit_settings(|s| s.put_write(first, registry, 4_000, vec!["http://127.0.0.1:9/".to_string()])).expect("the first chain");
        let account = crate::account::root_of(&d, &me);
        let w = super::wire_of(&d, &account).expect("the first chain's line");
        let alone = super::home_net(&d, &account, &w).expect("a net").endpoints(&[first]).expect("eps");
        assert_eq!(alone.start(first), start, "one chain: the line's own start, as before");
        let home = crate::home::Home::bare(sh.home.as_ref().expect("a home").root().to_path_buf());
        crate::settings::Settings::amend(&home, |s| s.put_chain(galeed_seal::ground::Chain { nodes: vec!["http://127.0.0.1:8/".to_string()], ..galeed_seal::ground::Chain::new(added, galeed_seal::ground::Standing::Earlier, registry.0, 8_500) })).expect("the added chain");
        let _ = &me;
        let w = super::wire_of(&d, &account).expect("the first chain's line");
        assert_eq!(w.clone().with_home_nodes(&d, &account).reader_rows().iter().map(|r| (r.chain, r.start)).collect::<Vec<_>>(), vec![(first, Some(start).filter(|n| *n > 0)), (added, Some(8_500))], "the rows come from each chain's record");
        let eps = super::home_net(&d, &account, &w).expect("the wide net").endpoints(&[first, added]).expect("eps");
        assert_eq!((eps.start(first), eps.start(added)), (start, 8_500), "each chain starts at its own block");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(label: &str) -> Value {
        Value::Obj(vec![(key::LABEL.to_string(), Value::Str(label.to_string()))])
    }

    #[test]
    fn a_reading_the_nodes_split_on_names_each_node_and_its_network() {
        let (_turn, _) = crate::desk_port::bench::empty();
        crate::lang::set(crate::lang::Lang::Zh);
        let row = |chain, node: &str| galeed_cli::net::Row { chain, nodes: vec![node.to_string()], start: None };
        let net = galeed_cli::net::Net::of_rows(&[row(1, "https://one.example/key-of-mine"), row(10, "http://127.0.0.1:8545/")]).ok().expect("a net");
        let split = galeed_scan::scan::ScanError::NotBorne { chain_id: 11_155_111, what: "receipt", reading: "disagreed".into(), who: vec![("rpc-1".into(), "ab12".into()), ("rpc-2".into(), "null".into())], unread: Vec::new() }.face();
        let said = crate::window::desk::refusal_sentence(&crate::actions::Refusal::named(says_of(&named_by(&net, split))));
        let name = |c: u64| crate::own::chain_named(c).expect("a known chain");
        assert!(said.contains(&format!("{} \u{b7} one.example 答 ab12", name(1))) && said.contains(&format!("{} \u{b7} 127.0.0.1:8545 答 null", name(10))), "victim: one told that node 4 differs, in a list they never see: {said}");
        assert!(!said.contains("key-of-mine") && !said.contains("端点"), "the address alone, never its path: {said}");
    }

    #[test]
    fn a_landed_run_drops_the_count_read_while_it_ran() {
        let mut c = Clock::default();
        c.last = 7;
        c.checked = Some((7, 0));
        c.take();
        assert_eq!(c.checked, Some((7, 0)), "no run going, nothing landed: the count stands");
        c.running = crate::desk_task::start_named("test", || ()).ok();
        c.tx.send(Ok(Read { report: Value::Obj(vec![]), silent: Vec::new(), lone: Default::default() })).unwrap();
        c.take();
        assert!(c.running.is_none() && c.checked.is_none(), "the run landed: the count is read again");
    }

    #[test]
    fn the_six_states_are_the_four_labels_plus_no_label_and_not_run_this_round() {
        assert_eq!(State::of(Some(&report(galeed::audit::LABEL_COMPLETE))), State::Complete);
        assert_eq!(State::of(Some(&report(galeed::audit::LABEL_GAPS))), State::Gaps);
        assert_eq!(State::of(Some(&report(galeed::audit::LABEL_UNPROVEN))), State::Unavailable);
        assert_eq!(State::of(Some(&report(galeed::audit::LABEL_BROKEN_CHAIN))), State::BrokenChain);
        assert_eq!(State::of(Some(&report("什么别的"))), State::NoLabel);
        assert_eq!(State::of(Some(&Value::Obj(vec![]))), State::NoLabel);
        assert_eq!(State::of(None), State::NoneThisRound);
        assert_eq!(State::ALL.len(), 6);
        assert_eq!(State::ALL.iter().filter(|s| s.entry().is_some()).count(), 2);
        assert_eq!(State::NoLabel.entry(), Some(ENTRY_FIX_BASIS));
        assert_eq!(State::NoneThisRound.entry(), Some(ENTRY_RESCAN));
    }

    #[test]
    fn a_broken_chain_locks_writes_and_nothing_else_does() {
        assert!(writes_locked(Some(&report(galeed::audit::LABEL_BROKEN_CHAIN))));
        for l in [galeed::audit::LABEL_COMPLETE, galeed::audit::LABEL_GAPS, galeed::audit::LABEL_UNPROVEN] {
            assert!(!writes_locked(Some(&report(l))), "{l} 不锁写");
        }
        assert!(!writes_locked(None), "还没跑出来那一态不锁写(它自己是一句话,不是一道闸)");
    }

    #[test]
    fn every_missing_row_says_which_of_the_three_fates_it_met() {
        let row = |k: &str, id: &str| Value::Obj(vec![(k.to_string(), Value::Str(id.to_string()))]);
        let r = Value::Obj(vec![
            (key::MISSING.to_string(), Value::Arr(vec![row(key::HASH, "0x1"), row(key::HASH, "0x2"), row(key::HASH, "0x3"), row(key::HASH, "0x4")])),
            (key::MALFORMED.to_string(), Value::Arr(vec![row(key::ENTRY_ID, "0x2")])),
            (key::EXCLUDED.to_string(), Value::Arr(vec![row(key::ENTRY_ID, "0x3")])),
            (
                key::FINDINGS.to_string(),
                Value::Arr(vec![
                    Value::Obj(vec![(key::NAME.to_string(), Value::Str(galeed::audit::SEQ_GAP.into())), (key::ENTRY_ID.to_string(), Value::Str("0x9".into())), (key::POSITION.to_string(), Value::Int(3))]),
                    Value::Obj(vec![(key::NAME.to_string(), Value::Str(galeed::audit::CARRIED_MALFORMED.into())), (key::ENTRY_ID.to_string(), Value::Str("0x4".into()))]),
                ]),
            ),
        ]);
        let g = gaps(&r);
        assert_eq!(g.seq_gap, vec![("0x9".to_string(), 3)]);
        assert_eq!(g.missing[0], ("0x1".to_string(), None), "只是不在手上");
        assert_eq!(g.missing[1].1, Some(SAYS_MALFORMED));
        assert_eq!(g.missing[2].1, Some(SAYS_EXCLUDED));
        assert_eq!(g.missing[3].1, Some(SAYS_CARRIED), "座上钥直接发出的不成条目,硬");
    }

    #[test]
    fn the_unproven_column_is_the_reports_and_nothing_else() {
        let r = Value::Obj(vec![
            ("unavailable".to_string(), Value::Arr(vec![Value::Str("0xa".into())])),
            (key::UNPROVEN.to_string(), Value::Arr(vec![Value::Obj(vec![(key::HASH.to_string(), Value::Str("0xb".into()))])])),
        ]);
        assert_eq!(unproven(&r), vec!["0xb".to_string()]);
    }

    #[test]
    fn the_family_types_are_counted_as_normal_and_the_rest_wait_for_an_answer() {
        let row = |t: &str| Value::Obj(vec![(key::ENTRY_TYPE.to_string(), Value::Str(t.to_string()))]);
        let r = Value::Obj(vec![(
            key::UNKNOWN_TYPE.to_string(),
            Value::Arr(vec![row(galeed_papers::literals::DISPATCH), row(galeed_papers::literals::DISPATCH), row("someone.else/1")]),
        )]);
        let (ours, theirs) = unknown_types(&r);
        assert_eq!(ours, vec![(galeed_papers::literals::DISPATCH.to_string(), 2)], "家族认得的那一类:计数即正常");
        assert_eq!(theirs, vec![("someone.else/1".to_string(), 1)]);
    }

    #[test]
    fn the_clock_stops_while_the_vault_is_locked_and_never_starts_two_at_once() {
        let mut c = Clock::default();
        assert!(c.due(0, false), "起窗即第一趟");
        assert!(!c.due(0, true), "**锁着不跑**:自审计读本机数据,锁着停、解锁补做");
        c.last = 1_000;
        assert!(!c.due(1_000 + EVERY - 1, false), "不到点不跑");
        assert!(c.due(1_000 + EVERY, false));
        assert!(!c.due(1_000 + EVERY, true));
        assert_eq!(c.state(), State::NoneThisRound, "还没跑出报告即那一态");
    }
}

pub fn discarded_split(report: &galeed::json::Value) -> (Option<usize>, Option<usize>) {
    use galeed::json::Value;
    let arr = |k: &str| match report.get(k) {
        Some(Value::Arr(a)) => Some(a.as_slice()),
        _ => None,
    };
    let Some(discarded) = arr("discarded") else { return (None, None) };
    let senders: std::collections::BTreeSet<String> = arr("anchored")
        .unwrap_or_default()
        .iter()
        .filter_map(|r| match r.get("anchors") {
            Some(Value::Arr(a)) => Some(a.iter().filter_map(|x| x.get("sender").and_then(Value::as_str).map(str::to_ascii_lowercase)).collect::<Vec<_>>()),
            _ => None,
        })
        .flatten()
        .collect();
    let retired = discarded.iter().filter(|r| r.get("sender").and_then(Value::as_str).is_some_and(|s| senders.contains(&s.to_ascii_lowercase()))).count();
    (Some(discarded.len() - retired), Some(retired))
}

pub fn audited(items: &[Vec<u8>], fragment: &galeed::json::Value, unanswered: Vec<String>, asked: usize, single_source: bool) -> Result<crate::task::Done, crate::fault::Fault> {
    let v = crate::auditx::ask_from(items, fragment, unanswered, asked, single_source)?;
    Ok(crate::task::Done::Audited {
        broken: v.broken(),
        label: v.label,
        complete: v.complete,
        entries: v.entries,
        report: v.report,
        unanswered: v.unanswered,
        unproven: v.unproven,
        asked: v.asked,
        single_source: v.single_source,
        fragment: v.fragment,
        recounted: false,
    })
}

#[cfg(test)]
mod export_tests {
    #[test]
    fn a_chain_with_no_head_costs_only_its_own_part_and_the_first_chain_is_not_done_without() {
        use galeed::json::Value;
        let window = |c: u64| Value::Obj(vec![("chainId".into(), Value::Int(c)), ("fromBlock".into(), Value::Int(1)), ("registry".into(), Value::Str(format!("0x{}", "11".repeat(20)))), ("senders".into(), Value::Arr(vec![Value::Str(format!("0x{}", "22".repeat(20)))])), ("toBlock".into(), Value::Int(1))]);
        let part = Value::Obj(vec![("chains".into(), Value::Arr(vec![window(1), window(10)]))]);
        let on = |down: u64| super::to_heads(std::slice::from_ref(&part), 1, |c| if c == down { Err(c) } else { Ok(50) });
        let (basis, off) = on(10).expect("the first chain reads");
        assert_eq!((galeed_cli::basisgen::chain_ids_of(&[basis]), off), (vec![1], vec![(10, 10)]), "victim: a judge whose anchored entries stay unconfirmed while another network is down");
        assert_eq!(on(1), Err(1));
        assert_eq!(on(99).map(|(b, off)| (galeed_cli::basisgen::chain_ids_of(&[b]), off.len())), Ok((vec![1, 10], 0)));
    }

    #[test]
    fn an_exported_input_is_named_by_its_bytes() {
        let a = super::input_file_name(b"{\"anchors\":[]}");
        assert_eq!(a, super::input_file_name(b"{\"anchors\":[]}"));
        assert_ne!(a, super::input_file_name(b"{\"anchors\":[1]}"));
        assert!(a.starts_with(super::INPUT_FILE) && a.ends_with(galeed::json::FILE_EXT), "{a}");
    }

    #[test]
    fn exporting_the_input_is_no_exit() {
        assert!(!crate::exit::Act::ALL.iter().any(|a| format!("{a:?}").contains("Input")));
    }
}


#[cfg(test)]
#[path = "../tests/window_desk/audit_archive_tests.rs"]
mod audit_archive_tests;
