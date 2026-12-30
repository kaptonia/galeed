use crate::actions::Refusal;
use crate::publish::Line;
use galeed::json::{self, Value};
use std::path::{Path, PathBuf};

pub use galeed_cli::exit::{Exit, Gate, Unread, R_BEHIND, R_BROKEN, R_UNREADABLE};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    VerdictExport,
    Unlock,
    Create,
    ChangePasscode,
    Recover,
    AddIdentity,
    DeleteIdentity,
    ResetPrimary,
    KeyExport,
    BackupExport,
    BackupRestore,
    ShowWords,
    Annotate,
    MintAmanah,
    Anchor,
    DocBuild,
    Register,
    AcceptSeat,
    SetStatus,
    ResignSeat,
    AdvanceSeat,
    ExitNote,
    SetPayout,
    Withdraw,
    SignNote,
    NoteExport,
    DispatchEntry,
    JoinGuild,
    LeaveGuild,
    RuleSeat,
    RosterPublish,
    RosterStatus,
    Succeed,
    Engage,
    ComplaintAnchor,
    ReportSend,
    PassIssue,
    Abandon,
    RefusalRecord,
    ReportGate,
    ReportSign,
    ReportCommit,
    ReadProfiles,
    DoorCheck,
    Archive,
    HandOver,
    Receive,
    Restore,
    Adopt,
    Retrieve,
    ProtocolTable,
    ServicePublish,
    CompanyExecute,
    Resend,
    RouterDeploy,
}

impl Act {
    pub fn exit(self) -> Option<Exit> {
        match self {
            Act::Anchor => Some(Exit::Anchor),
            Act::Register => Some(Exit::JudgeDocPublish),
            Act::RuleSeat => Some(Exit::VenueRule),
            Act::ResignSeat => Some(Exit::VenueResign),
            Act::SignNote => Some(Exit::DispatchIssue),
            Act::NoteExport => Some(Exit::DispatchExport),
            Act::Archive => Some(Exit::BundleExport),
            Act::VerdictExport => Some(Exit::VerdictExport),
            Act::HandOver
            | Act::Unlock
            | Act::Create
            | Act::ChangePasscode
            | Act::Recover
            | Act::AddIdentity
            | Act::DeleteIdentity
            | Act::ResetPrimary
            | Act::KeyExport
            | Act::BackupExport
            | Act::BackupRestore
            | Act::ShowWords
            | Act::Annotate
            | Act::MintAmanah
            | Act::DocBuild
            | Act::AcceptSeat
            | Act::SetStatus
            | Act::AdvanceSeat
            | Act::ExitNote
            | Act::SetPayout
            | Act::Withdraw
            | Act::DispatchEntry
            | Act::JoinGuild
            | Act::LeaveGuild
            | Act::RosterPublish
            | Act::RosterStatus
            | Act::Succeed
            | Act::Engage
            | Act::ComplaintAnchor
            | Act::ReportSend
            | Act::PassIssue
            | Act::Abandon
            | Act::RefusalRecord
            | Act::ReportGate
            | Act::ReportSign
            | Act::ReportCommit
            | Act::ReadProfiles
            | Act::DoorCheck
            | Act::Receive
            | Act::Restore
            | Act::Adopt
            | Act::Retrieve
            | Act::ProtocolTable
            | Act::ServicePublish
            | Act::CompanyExecute
            | Act::Resend
            | Act::RouterDeploy => None,
        }
    }

    pub const ALL: [Act; 55] = [
        Act::VerdictExport,
        Act::Unlock, Act::Create, Act::ChangePasscode, Act::Recover, Act::AddIdentity, Act::DeleteIdentity, Act::ResetPrimary, Act::KeyExport, Act::BackupExport,
        Act::BackupRestore, Act::ShowWords, Act::Annotate, Act::MintAmanah, Act::Anchor, Act::DocBuild, Act::Register, Act::AcceptSeat, Act::SetStatus,
        Act::ResignSeat, Act::AdvanceSeat, Act::ExitNote, Act::SetPayout, Act::Withdraw, Act::SignNote, Act::NoteExport, Act::DispatchEntry, Act::JoinGuild, Act::LeaveGuild,
        Act::RuleSeat, Act::RosterPublish, Act::RosterStatus, Act::Succeed, Act::Engage, Act::ComplaintAnchor, Act::ReportSend,
        Act::PassIssue, Act::Abandon, Act::RefusalRecord, Act::ReportGate, Act::ReportSign, Act::ReportCommit, Act::ReadProfiles, Act::DoorCheck, Act::Archive,
        Act::HandOver, Act::Receive, Act::Restore, Act::Adopt, Act::Retrieve, Act::ProtocolTable, Act::ServicePublish,
        Act::CompanyExecute, Act::Resend, Act::RouterDeploy,
    ];

}

pub use galeed_cli::exit::{behind, state, State};

const K_AT: &str = "at";

fn keep(data: &Path, addr: &str, s: &State) -> Result<(), Refusal> {
    galeed_cli::exit::keep(data, addr, s).map_err(Refusal::named)
}

pub struct Wire<'a> {
    pub line: Line<'a>,
    pub chain: u64,
    pub registry: &'a str,
    pub basis: Option<&'a Value>,
}

pub fn home_wire(data: &Path, addr: &str, registry: &str) -> Option<crate::publish::Wire> {
    let registry = if registry.trim().is_empty() { crate::endpoints::registry(data, addr).map(|(_, a)| a).unwrap_or_default() } else { registry.to_string() };
    crate::audit::wire_of(data, addr).map(|w| w.with_registry(registry))
}

impl<'a> Wire<'a> {
    pub fn or_registry<'b>(&'b self, stored: &'b str) -> Wire<'b>
    where
        'a: 'b,
    {
        let line = match &self.line {
            Line::Wire(w) => Line::Wire(w),
            Line::Flags(f) => Line::Flags(f),
        };
        Wire { line, chain: self.chain, registry: if self.registry.trim().is_empty() { stored } else { self.registry }, basis: self.basis }
    }
}

pub fn nowhere() -> Wire<'static> {
    Wire { line: Line::Flags(&[]), chain: 0, registry: "", basis: None }
}

pub fn of(w: &crate::publish::Wire) -> Wire<'_> {
    Wire { line: Line::Wire(w), chain: w.chain_id, registry: &w.registry, basis: None }
}

pub fn check(data: &Path, addr: &str, w: &Wire<'_>) -> Result<Gate, Refusal> {
    check_witnessed(data, addr, w, false).map(|(g, _)| g)
}

pub fn touched(set: &[u64], chain: u64) -> Option<Vec<u64>> {
    let first = *set.first()?;
    if set.len() < 2 {
        return None;
    }
    Some(if chain != first && set.contains(&chain) { vec![first, chain] } else { vec![first] })
}

fn adding(data: &Path, addr: &str, mut set: Vec<u64>, chain: u64) -> Vec<u64> {
    if !set.contains(&chain) && crate::endpoints::chain_line(data, addr, chain).is_some() {
        set.push(chain);
    }
    set
}

pub use crate::scanx::basis_on;

pub fn doc_on(doc: &Value, keep: &[u64]) -> Value {
    let Value::Obj(m) = doc else { return doc.clone() };
    Value::Obj(m.iter().map(|(k, v)| match (k.as_str(), v) {
        (galeed_roster::key::LEDGER, Value::Obj(l)) => (k.clone(), Value::Obj(l.iter().map(|(lk, lv)| if lk == galeed_roster::key::BASIS { (lk.clone(), basis_on(lv, keep)) } else { (lk.clone(), lv.clone()) }).collect())),
        _ => (k.clone(), v.clone()),
    }).collect())
}

fn lines_on(data: &Path, addr: &str, w: &Wire<'_>, keep: &[u64]) -> Result<(galeed_cli::net::Net, galeed_chain::endpoints::Endpoints), Gate> {
    let unset = |c: u64| Gate::Unreadable { why: Unread::Unset, chain: Some(c), who: Vec::new() };
    let [first, other] = keep else { return w.line.open(w.chain).map_err(|_| unset(w.chain)) };
    let Line::Wire(x) = &w.line else { return w.line.open(w.chain).map_err(|_| unset(w.chain)) };
    let (net, eps) = crate::publish::net_with_wire(x).map_err(|_| unset(*other))?;
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    if galeed_cli::exit::chain_head(net.read_value(&eps, *other, galeed_cli::names::M_BLOCK_NUMBER, Value::Arr(vec![]), &mut weakest)).is_err() {
        return Err(Gate::Unreadable { why: Unread::Unreachable, chain: Some(*other), who: Vec::new() });
    }
    let home = crate::endpoints::wire(data, addr, Some(*first)).ok_or_else(|| unset(*first))?;
    let joined = (*x).clone().with_tape(format!("{}{}{}", x.endpoint, crate::endpoints::SEP, home.endpoint), None, x.tape().to_vec());
    let row = |w: &crate::publish::Wire, chain: u64| galeed_cli::net::Row { chain, nodes: Vec::new(), start: w.start() };
    crate::publish::net_on(&joined, &[row(&home, *first), row(x, *other)]).map_err(|_| unset(*first))
}

fn carries_the_ledger(exit: Exit) -> bool {
    match exit {
        Exit::BundleExport => true,
        Exit::Anchor | Exit::JudgeDocPublish | Exit::VenueRule | Exit::VenueResign | Exit::DispatchIssue | Exit::DispatchExport | Exit::VerdictExport => false,
    }
}

fn unread_chain(net: &galeed_cli::net::Net, chains: &[u64]) -> Option<u64> {
    chains.iter().copied().find(|c| {
        let Ok(eps) = net.endpoints(&[*c]) else { return true };
        let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
        galeed_cli::exit::chain_head(net.read_value(&eps, *c, galeed_cli::names::M_BLOCK_NUMBER, Value::Arr(vec![]), &mut weakest)).is_err()
    })
}

fn opened(data: &Path, addr: &str, w: &Wire<'_>, whole: bool) -> Result<(galeed_cli::net::Net, galeed_chain::endpoints::Endpoints), String> {
    match &w.line {
        Line::Wire(x) if whole => {
            let net = crate::audit::home_net(data, addr, x)?;
            let eps = net.endpoints(&[w.chain]).map_err(|e| e.text())?;
            Ok((net, eps))
        }
        line => line.open(w.chain),
    }
}

fn check_witnessed(data: &Path, addr: &str, w: &Wire<'_>, whole: bool) -> Result<(Gate, bool), Refusal> {
    let (root, dir) = crate::publish::ledger_at(data, addr).ok_or_else(|| Refusal::named(crate::audit::NO_KEY.into()))?;
    let home = crate::endpoints::home_chains(data, addr).map(|set| adding(data, addr, set, w.chain));
    let scoped = home.as_ref().filter(|_| !whole).and_then(|set| touched(set, w.chain));
    let unread = |net: &galeed_cli::net::Net| if whole { unread_chain(net, home.as_deref().unwrap_or(&[w.chain])) } else { None };
    let (net, eps) = match scoped.as_deref() {
        Some(keep) => match lines_on(data, addr, w, keep) {
            Ok(x) => x,
            Err(g) => return Ok((g, false)),
        },
        None => match opened(data, addr, w, whole) {
            Ok(x) => x,
            Err(_) => return Ok((Gate::Unreadable { why: Unread::Unset, chain: Some(w.chain), who: Vec::new() }, false)),
        },
    };
    let several = galeed_chain::endpoints::distinct_places(eps.of(w.chain).iter().map(String::as_str)) >= 2;
    let pile = galeed_cli::exit::pile_or_empty(&dir).map_err(|face| Refusal::named(face.get(galeed_cli::names::K_REASON).and_then(Value::as_str).map(galeed_cli::codes::word_of_str).unwrap_or("store").to_string()))?;
    let docs: Vec<Value> = match scoped.as_deref() {
        Some(keep) => crate::audit::my_docs(data, addr).iter().map(|d| doc_on(d, keep)).collect(),
        None => crate::audit::my_docs(data, addr),
    };
    let amanah = crate::audit::newest_amanah(data, addr);
    let registry = (!w.registry.trim().is_empty()).then(|| (w.chain, w.registry.trim()));
    let basis = match w.basis.cloned().map(Ok).map(Ok).unwrap_or_else(|| galeed_cli::exit::basis(&net, &dir, &docs, &root, amanah.as_ref(), registry)) {
        Ok(Ok(b)) => b,
        Ok(Err(face)) => return Ok((Gate::Unreadable { why: galeed_cli::exit::unread_of(&face), chain: unread(&net), who: galeed_chain::consensus::who_in(&face) }, false)),
        Err(_) => return Ok((Gate::Unreadable { why: Unread::Unreachable, chain: unread(&net), who: Vec::new() }, false)),
    };
    let basis = match scoped.as_deref() {
        Some(keep) => basis_on(&basis, keep),
        None => basis,
    };
    if let Some(c) = uncovered_chain(data, addr, w.chain, &basis) {
        return Ok((Gate::Unreadable { why: Unread::Unset, chain: Some(c), who: Vec::new() }, false));
    }
    let (g, single) = galeed_cli::exit::check_witnessed(&net, &basis, &root, &pile).map_err(|e| Refusal::named(e.text()))?;
    Ok(match g {
        Gate::Unreadable { why, chain: None, who } => (Gate::Unreadable { why, chain: unread(&net), who }, single && several),
        g => (g, single && several),
    })
}

fn uncovered_chain(data: &Path, addr: &str, line_chain: u64, basis: &Value) -> Option<u64> {
    let listed: Vec<u64> = crate::endpoints::listed(data, addr).into_iter().filter(|(_, eps)| !eps.is_empty()).map(|(c, _)| c).collect();
    galeed_cli::basisgen::chain_ids_of(std::slice::from_ref(basis))
        .into_iter()
        .find(|c| *c != line_chain && !listed.contains(c))
}

pub fn gate(data: &Path, addr: &str, act: Act, w: &Wire<'_>, local: &dyn Fn() -> Result<(), Refusal>) -> Result<(), Refusal> {
    local()?;
    let Some(exit) = act.exit() else { return Ok(()) };
    if galeed_chain::nodes::undeployed(w.chain, w.registry.trim()) {
        return Err(Refusal::named(galeed_chain::logs::UNDEPLOYED.into()));
    }
    let whole = carries_the_ledger(exit);
    let (g, single) = check_witnessed(data, addr, w, whole)?;
    settle(data, addr, &g, false)?;
    match g.refusal() {
        None => witnessed(data, addr, act, single),
        Some(r) if r == R_BROKEN => Err(Refusal::named(crate::state::GREY_BROKEN_CHAIN.into())),
        Some(r) => Err(Refusal::named(match &g {
            Gate::Unreadable { chain: Some(c), why, .. } => crate::lang::with_detail(&crate::lang::with_detail(r, format!("{}={c}", galeed_cli::names::K_CHAIN)), why.name()),
            _ => r.to_string(),
        })),
    }
}

pub const R_ONE_WITNESS: &str = galeed_cli::exit::R_ONE_WITNESS;

thread_local! {
    static PRESS: std::cell::RefCell<(usize, Vec<String>)> = const { std::cell::RefCell::new((0, Vec::new())) };
}

#[must_use = "the press ends when this is dropped"]
pub struct Press(());

pub fn press() -> Press {
    PRESS.with(|p| p.borrow_mut().0 += 1);
    Press(())
}

impl Drop for Press {
    fn drop(&mut self) {
        PRESS.with(|p| {
            let mut p = p.borrow_mut();
            p.0 = p.0.saturating_sub(1);
            if p.0 == 0 {
                p.1.clear();
            }
        });
    }
}

fn witnessed(data: &Path, addr: &str, act: Act, single: bool) -> Result<(), Refusal> {
    let seat = addr.to_ascii_lowercase();
    if single && PRESS.with(|p| p.borrow().1.contains(&seat)) {
        return Ok(());
    }
    let mut st = galeed_cli::exit::state(data, addr);
    let mut told = st.told.clone();
    let said = decided(&mut told, &format!("{act:?}"), single);
    if told != st.told {
        st.told = told;
        galeed_cli::exit::keep(data, addr, &st).map_err(Refusal::named)?;
    }
    if said.is_ok() && single {
        PRESS.with(|p| {
            let mut p = p.borrow_mut();
            if p.0 > 0 && !p.1.contains(&seat) {
                p.1.push(seat);
            }
        });
    }
    said
}

pub fn witnessed_at(place: &str, single: bool) -> Result<(), Refusal> {
    galeed_cli::exit::with_told(|told| decided(told, place, single))
}

fn decided(told: &mut Vec<String>, place: &str, single: bool) -> Result<(), Refusal> {
    match galeed_cli::exit::decided(told, place, single) {
        true => Ok(()),
        false => Err(Refusal::named(R_ONE_WITNESS.to_string())),
    }
}


pub fn refuse_unset(data: &Path, addr: &str, act: Act) -> Result<(), Refusal> {
    if act.exit().is_none() {
        return Ok(());
    }
    settle(data, addr, &Gate::Unreadable { why: Unread::Unset, chain: None, who: Vec::new() }, false)?;
    Err(Refusal::named(R_UNREADABLE.into()))
}

pub fn unchecked(data: &Path, addr: &str, chain: u64) -> Result<(), Refusal> {
    galeed_cli::exit::settle(data, addr, &Gate::Unreadable { why: Unread::Unreachable, chain: Some(chain), who: Vec::new() }, false, true).map_err(Refusal::named)
}

pub fn checked(data: &Path, addr: &str) -> Result<(), Refusal> {
    settle(data, addr, &Gate::Pass(Value::Null), false)
}

pub fn check_tail(data: &Path, addr: &str, chain: u64) -> Result<Option<crate::restorex::State>, Refusal> {
    let g = check(data, addr, &of(&crate::endpoints::read_line(data, addr, chain)))?;
    settle(data, addr, &g, false)?;
    Ok(match g {
        Gate::Pass(_) => None,
        Gate::Behind { missing, .. } => Some(crate::restorex::State::lacking(&missing)),
        Gate::Unreadable { .. } | Gate::Broken(_) => Some(crate::restorex::State::Unfetched),
    })
}

pub fn recheck(data: &Path, addr: &str, w: &Wire<'_>) -> bool {
    match check(data, addr, w) {
        Ok(g) => {
            let fine = !matches!(g, Gate::Behind { .. } | Gate::Broken(_));
            let _ = settle(data, addr, &g, true);
            fine
        }
        Err(r) => {
            let mut s = state(data, addr);
            s.after_send = true;
            s.recheck = Some(r.name());
            let _ = keep(data, addr, &s);
            false
        }
    }
}


fn settle(data: &Path, addr: &str, g: &Gate, after_send: bool) -> Result<(), Refusal> {
    galeed_cli::exit::settle(data, addr, g, after_send, UNREAD_AS_BEHIND).map_err(Refusal::named)
}

const UNREAD_AS_BEHIND: bool = false;


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clash {
    pub seq: u64,
    pub entry_type: String,
    pub title: String,
    pub entry_id: String,
    pub at: Option<u64>,
}

mod clash_key {
    pub const AT: &str = "at";
    pub const ENTRY_ID: &str = "entryId";
    pub const TITLE: &str = "title";
}

impl Clash {
    pub fn face(&self) -> Value {
        use galeed_cli::names as n;
        Value::Obj(vec![
            (clash_key::AT.to_string(), self.at.map_or(Value::Null, Value::Int)),
            (clash_key::ENTRY_ID.to_string(), Value::Str(self.entry_id.clone())),
            (n::K_ENTRY_TYPE.to_string(), Value::Str(self.entry_type.clone())),
            (n::K_SEQ.to_string(), Value::Int(self.seq)),
            (clash_key::TITLE.to_string(), Value::Str(self.title.clone())),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Retrieved {
    Clashes(Vec<Clash>),
    Placed { taken: usize, anchored: usize, aside: Option<String> },
}

fn rows_of(entries: &[Vec<u8>]) -> Vec<(u64, String, String, String)> {
    entries
        .iter()
        .filter_map(|b| galeed::envelope::accept(b).ok())
        .map(|e| {
            let seq = match e.value.get("seq") {
                Some(Value::Int(n)) => *n,
                _ => u64::MAX,
            };
            let ty = e.value.get("entryType").and_then(Value::as_str).unwrap_or_default().to_string();
            let body = e.value.get(galeed::envelope::KEY_BODY);
            let title = body.and_then(|b| b.get("title").or_else(|| b.get("statement_md")).or_else(|| b.get("note_md"))).and_then(Value::as_str).unwrap_or_default().lines().next().unwrap_or_default().to_string();
            (seq, galeed::hexform::encode(&e.entry_id), ty, title)
        })
        .collect()
}

pub enum Source<'a> {
    Bundle(&'a Path),
    Backup { file: &'a Path, password: &'a [u8] },
}

pub const R_NOT_IN_BACKUP: &str = "retrieve-not-in-backup";

fn carried(source: &Source<'_>, root: &str) -> Result<Vec<(String, Vec<u8>)>, Refusal> {
    let mut files = match source {
        Source::Bundle(from) => galeed_cli::bundle::read_bundle(from, root).map_err(|e| Refusal::named(e.kind().to_string()))?.0,
        Source::Backup { file, password } => backup_share(file, password, root)?,
    };
    files.retain(|(rel, _)| rel.rsplit('/').next() != Some(galeed_store::places::fixed::EXIT_STATE));
    Ok(files)
}

fn backup_share(file: &Path, password: &[u8], root: &str) -> Result<Vec<(String, Vec<u8>)>, Refusal> {
    let pw = std::str::from_utf8(password).map_err(|_| Refusal::named(R_NOT_IN_BACKUP.into()))?;
    let (id, seat) = crate::register::read()
        .ok()
        .flatten()
        .and_then(|reg| reg.rows.iter().find_map(|r| crate::roles::Role::ALL.into_iter().find(|s| r.address(*s).is_some_and(|a| a.hex() == root)).map(|s| (r.id.clone(), s))))
        .unwrap_or((root.to_string(), crate::roles::Role::Judge));
    let entries: Vec<Vec<u8>> = crate::backup::ledger_of(file, pw, &id, seat).map_err(|f| Refusal::named(f.said().split(':').next().unwrap_or_default().to_string()))?;
    let mine: Vec<(String, Vec<u8>)> = entries
        .into_iter()
        .filter_map(|b: Vec<u8>| galeed_store::places::entry_file(&galeed::hexform::encode(&galeed::cryptox::sha256(b.as_slice()))).map(|f| (format!("{}{f}", galeed_store::places::ledger_prefix()), b)))
        .collect();
    if mine.is_empty() {
        return Err(Refusal::named(R_NOT_IN_BACKUP.into()));
    }
    Ok(mine)
}


pub fn retrieve(data: &Path, addr: &str, source: &Source<'_>, replace: bool, w: &Wire<'_>, now: u64) -> Result<Retrieved, Refusal> {
    let _at = SwapAt::set(now);
    let (root, dir) = crate::publish::ledger_at(data, addr).ok_or_else(|| Refusal::named(crate::audit::NO_KEY.into()))?;
    let incoming = carried(source, &root)?;
    let entries = crate::archive::carried_entries(&incoming);
    let got = crate::archive::admit_alone(&root, &entries);
    if !got.refused.is_empty() || !got.foreign.is_empty() {
        return Err(Refusal::named(crate::archive::R_FOREIGN.into()));
    }
    let theirs = rows_of(&entries.iter().map(|(_, b)| b.clone()).collect::<Vec<_>>());
    if let galeed_cli::bundle::Landing::Outside(ids) = galeed_cli::bundle::landing(data, &root, &incoming).map_err(|e| Refusal::named(e.kind().to_string()))? {
        if !replace {
            let mine = match galeed_store::local::pile(&dir) {
                Ok(p) => rows_of(&p.items),
                Err(_) => Vec::new(),
            };
            let mut clashes: Vec<Clash> = mine
                .iter()
                .filter(|(_, id, _, _)| ids.contains(id))
                .map(|(seq, id, ty, title)| Clash { seq: *seq, entry_type: ty.clone(), title: title.clone(), entry_id: id.clone(), at: crate::verdict::signed_at(data, addr, id) })
                .collect();
            clashes.sort_by_key(|c| c.seq);
            return Ok(Retrieved::Clashes(clashes));
        }
    }
    let placed = crate::desk_port::importing(data, || galeed_cli::bundle::place_checked(data, &root, &incoming, String::new(), replace)).map_err(|e| Refusal::named(e.kind().to_string()))?;
    let aside = placed.aside;
    crate::desk_trace::mark(galeed::marks::Feature::H4);
    let g = check(data, addr, w)?;
    settle(data, addr, &g, false)?;
    let anchored = match &g {
        Gate::Pass(report) => match report.get("anchored") {
            Some(Value::Arr(a)) => a.len(),
            _ => 0,
        },
        _ => 0,
    };
    match g.refusal() {
        None => Ok(Retrieved::Placed { taken: theirs.len(), anchored, aside }),
        Some(r) if r == R_BROKEN => Err(Refusal::named(crate::state::GREY_BROKEN_CHAIN.into())),
        Some(r) => Err(Refusal::named(r.to_string())),
    }
}

const ASIDE_ROOM: &str = galeed_store::places::fixed::ASIDE;
const ASIDE_META: &str = "aside.json";
const K_ADDRESS: &str = "address";
const K_ENTRIES: &str = "entries";
const K_UNANCHORED: &str = "unanchored";
const K_HOME: &str = "home";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aside {
    pub id: String,
    pub address: String,
    pub at: u64,
    pub entries: usize,
    pub unanchored: Option<usize>,
    pub home: Option<PathBuf>,
}

fn aside_room(data: &Path) -> PathBuf {
    galeed_store::places::machine_room(data).join(ASIDE_ROOM)
}

fn aside_dir(data: &Path, id: &str) -> PathBuf {
    aside_room(data).join(id)
}

pub fn swap_account(data: &Path, addr: &str, land: &mut dyn FnMut() -> Result<(), String>) -> Result<String, Refusal> {
    let root = galeed_cli::ledger::account_root(data, addr);
    let home = galeed_store::places::identity_dir(data, &root).ok_or_else(|| Refusal::named(crate::audit::NO_KEY.into()))?;
    let fault = |f: crate::fault::Fault| Refusal::named(f.said().to_string());
    let sealed = galeed_store::local::root_of(&home).is_some();
    let m = if sealed { crate::home::machine_dir().map_err(fault)? } else { galeed_store::places::machine_room(data) };
    crate::local::settle_swap_at(&m).map_err(fault)?;
    let now = SWAP_AT.with(std::cell::Cell::get).unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
    let entries = galeed_store::local::survey(&home.join(galeed_store::places::LEDGER)).map(|p| p.items).unwrap_or_default();
    let unanchored = unanchored_of(crate::audit::last(data, &root).as_ref(), &entries);
    let mark_was = if sealed { crate::restorex::read(&crate::home::Home::bare(home.clone())).map_err(fault)? } else { None };
    let to = swap_in(&m, &home).map_err(fault)?;
    let id = format!("{now}-{}", asides(data).len() + 1);
    let meta = json::canonical(&Value::Obj(
        vec![
            (K_ADDRESS.to_string(), Value::Str(root.clone())),
            (K_AT.to_string(), Value::Int(now)),
            (K_ENTRIES.to_string(), Value::Int(entries.len() as u64)),
            (K_HOME.to_string(), Value::Str(to.display().to_string())),
        ]
        .into_iter()
        .chain(unanchored.map(|n| (K_UNANCHORED.to_string(), Value::Int(n as u64))))
        .collect(),
    ))
    .map_err(|t| Refusal::named(t.name().to_string()))?;
    let listed = galeed_store::local::write_private(&aside_dir(data, &id).join(ASIDE_META), &meta).map_err(|e| Refusal::named(e.to_string()));
    if let Err(why) = listed.and_then(|()| land().map_err(Refusal::named)) {
        swap_back(data, &m, &home, &to, &id, sealed);
        return Err(why);
    }
    if sealed {
        let fresh = crate::home::Home::bare(home);
        match mark_was {
            Some(state) => crate::restorex::write(&fresh, &state),
            None => crate::restorex::clear(&fresh),
        }
        .map_err(fault)?;
    }
    crate::desk_trace::mark(galeed::marks::Feature::H3);
    Ok(id)
}

fn swap_back(data: &Path, m: &Path, home: &Path, to: &Path, id: &str, sealed: bool) {
    let off = crate::local::staged_home(home);
    if off.exists() && std::fs::remove_dir_all(&off).is_err() {
        return;
    }
    if crate::home::rename_over(home, &off).is_err() {
        return;
    }
    if crate::home::rename_over(to, home).is_err() {
        let _ = crate::home::rename_over(&off, home);
        return;
    }
    let _ = std::fs::remove_dir_all(&off);
    let _ = std::fs::remove_dir_all(aside_dir(data, id));
    if sealed && m.join(crate::places::keybox_file()).is_file() {
        let _ = crate::machine::update(|machine| {
            machine.homes.retain(|h| Path::new(h) != to);
            machine.aside_at.retain(|(h, _)| Path::new(h) != to);
        });
    }
}

thread_local! {
    static SWAP_AT: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

struct SwapAt(Option<u64>);

impl SwapAt {
    fn set(now: u64) -> SwapAt {
        SwapAt(SWAP_AT.with(|c| c.replace(Some(now))))
    }
}

impl Drop for SwapAt {
    fn drop(&mut self) {
        SWAP_AT.with(|c| c.set(self.0));
    }
}

fn swap_in(m: &Path, home: &Path) -> Result<PathBuf, crate::fault::Fault> {
    crate::local::stage_fresh_home(home)?;
    crate::local::swap_aside(m, home)
}


fn unanchored_of(report: Option<&Value>, entries: &[Vec<u8>]) -> Option<usize> {
    let whole = |r: &&Value| r.get(galeed::tokens::Key::LabelKey.as_str()).and_then(Value::as_str).is_some_and(|label| crate::auditx::whole(label, 1, &[]));
    let ids: Vec<String> = entries.iter().map(|b| galeed::hexform::encode(&galeed::cryptox::sha256(b))).collect();
    report.filter(whole).map(|r| crate::onchain::owed(r, &ids, entries).len())
}

pub fn asides(data: &Path) -> Vec<Aside> {
    let mut out: Vec<Aside> = galeed_store::local::list(&aside_room(data))
        .unwrap_or_default()
        .into_iter()
        .filter(|c| c.dir && !c.raw)
        .filter_map(|c| {
            let v = json::read_open(&galeed_store::local::read(&aside_dir(data, &c.name).join(ASIDE_META)).ok()?)?;
            let int = |k: &str| match v.get(k) {
                Some(Value::Int(n)) => *n,
                _ => 0,
            };
            let unanchored = match v.get(K_UNANCHORED) {
                Some(Value::Int(n)) => Some(*n as usize),
                _ => None,
            };
            let home = v.get(K_HOME).and_then(Value::as_str).map(PathBuf::from);
            Some(Aside { id: c.name.clone(), address: v.get(K_ADDRESS)?.as_str()?.to_string(), at: int(K_AT), entries: int(K_ENTRIES) as usize, unanchored, home })
        })
        .collect();
    out.sort_by_key(|a| a.at);
    out
}

pub fn aside_rows(data: &Path, a: &Aside) -> Vec<Clash> {
    let mut rows: Vec<Clash> = rows_of(&aside_ledger(data, a)).into_iter().map(|(seq, entry_id, entry_type, title)| Clash { seq, entry_type, title, entry_id, at: None }).collect();
    rows.sort_by_key(|r| r.seq);
    rows
}

pub fn aside_ledger(data: &Path, a: &Aside) -> Vec<Vec<u8>> {
    let dir = match &a.home {
        Some(home) => home.join(galeed_store::places::LEDGER),
        None => aside_dir(data, &a.id).join(galeed_store::places::IDENTITIES).join(&a.address).join(galeed_store::places::LEDGER),
    };
    galeed_store::local::list(&dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|c| !c.dir && !c.raw && galeed_store::layout::parse_entry_file(&c.name).is_some())
        .filter_map(|c| galeed_store::local::read(&dir.join(&c.name)).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_nodes_word_is_said_once_and_the_second_press_goes_ahead() {
        let data = std::env::temp_dir().join(format!("gl-exit-told-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let me = "0x00000000000000000000000000000000000000c1";
        assert_eq!(witnessed(&data, me, Act::Anchor, true).unwrap_err().name(), R_ONE_WITNESS);
        assert_eq!(galeed_cli::exit::state(&data, me).told, vec!["Anchor".to_string()], "说过的那一次记在本席出口态里,命令行下一趟读得到");
        assert!(witnessed(&data, "0x00000000000000000000000000000000000000c2", Act::Anchor, true).is_err(), "别的席位各自说");
        {
            let _press = press();
            assert!(witnessed(&data, me, Act::Anchor, true).is_ok(), "再按一次即照这一家发出");
            assert!(witnessed(&data, me, Act::Anchor, true).is_ok(), "同一按里的第二道闸不再问");
            assert!(witnessed(&data, me, Act::Register, true).is_ok(), "同一按里别的出口也照这一句");
        }
        assert!(galeed_cli::exit::state(&data, me).told.is_empty());
        assert!(witnessed(&data, me, Act::Anchor, true).is_err(), "说过的那一次已用掉,下一按另说");
        assert!(witnessed(&data, me, Act::Anchor, false).is_ok(), "两家作证照过,并忘掉先前那一次");
        assert!(galeed_cli::exit::state(&data, me).told.is_empty());
        assert!(witnessed(&data, me, Act::Anchor, true).is_err());
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn retrieving_lands_its_entries_as_an_import() {
        let src = include_str!("exit.rs");
        let body = &src[src.find("pub fn retrieve(").expect("retrieve")..src.find("const ASIDE_ROOM").expect("its end")];
        assert!(body.contains("crate::desk_port::importing(data, || galeed_cli::bundle::place_checked("), "取回落成照导入落");
    }

    #[test]
    fn the_shell_exits_are_the_eight_that_carry_ledger_facts() {
        let exits: Vec<Exit> = Act::ALL.iter().filter_map(|a| a.exit()).collect();
        assert_eq!(exits.len(), 8);
        assert_eq!(Act::VerdictExport.exit(), Some(Exit::VerdictExport), "窗上导出裁决过 verdict-export");
        assert_eq!(Act::NoteExport.exit(), Some(Exit::DispatchExport), "派遣书事后导出过 dispatch-export");
        assert!(Act::HandOver.exit().is_none(), "交出写入权不是出口");
        assert!(Act::BackupExport.exit().is_none(), "整机备份不算出口");
        assert!(Act::JoinGuild.exit().is_none() && Act::ReportCommit.exit().is_none(), "行会交易与验证人文书不过这道闸");
    }

    #[test]
    fn a_set_aside_copy_counts_what_the_reading_did_not_count() {
        let (a, b) = (b"one".to_vec(), b"two".to_vec());
        let id = |x: &[u8]| galeed::hexform::encode(&galeed::cryptox::sha256(x));
        let report = |label: &str| json::read_open(format!(r#"{{"anchored":[{{"anchors":[{{"blockNumber":1,"blockTimestamp":1,"chainId":1,"sender":"0x00000000000000000000000000000000000000a1","tx":"0x{}"}}],"entry_id":"{}"}}],"label":"{label}","unproven":[]}}"#, "ab".repeat(32), id(&a)).as_bytes()).unwrap();
        assert_eq!(unanchored_of(Some(&report("GAPS")), &[a.clone(), b.clone()]), Some(1), "计入的那一条不算未上链");
        assert_eq!(unanchored_of(Some(&report("COMPLETE")), &[a.clone()]), Some(0));
        assert_eq!(unanchored_of(Some(&report("BROKEN_CHAIN")), &[a.clone(), b.clone()]), None, "读数不整即不知");
        assert_eq!(unanchored_of(Some(&report("UNPROVEN")), &[a.clone(), b.clone()]), None, "读数不整即不知");
        assert_eq!(unanchored_of(None, &[a, b]), None, "没有读数即不知,不说全数未上链");
    }
}

#[cfg(test)]
mod chains_touched {
    use galeed::json::Value;

    #[test]
    fn an_act_reads_the_first_chain_and_the_chain_it_writes_and_no_other() {
        assert_eq!(super::touched(&[1], 1), None, "只有首链的家:照旧读基底全部");
        assert_eq!(super::touched(&[], 1), None);
        assert_eq!(super::touched(&[1, 10], 1), Some(vec![1]), "首链上的动作只读首链");
        assert_eq!(super::touched(&[1, 10], 10), Some(vec![1, 10]), "添的链上的动作读首链与那条链");
        assert_eq!(super::touched(&[1, 10], 5), Some(vec![1]), "链集合外的链不读");
        let basis = galeed::json::read_open(br#"{"chains":[{"chainId":1,"fromBlock":0},{"chainId":10,"fromBlock":3},{"chainId":42,"fromBlock":9}],"kinds":[]}"#).unwrap();
        let kept = super::basis_on(&basis, &[1, 10]);
        let ids: Vec<u64> = match kept.get("chains") {
            Some(Value::Arr(ws)) => ws.iter().filter_map(|w| w.get("chainId").and_then(Value::as_int)).collect(),
            _ => Vec::new(),
        };
        assert_eq!(ids, vec![1, 10], "基底只留动作涉及的链");
        assert_eq!(kept.get("kinds"), basis.get("kinds"), "基底别的成员原样");
    }
}
