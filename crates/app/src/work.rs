use crate::actions::Refusal;
use std::sync::mpsc::{Receiver, Sender};

pub enum Job {
    Signed { data: std::path::PathBuf, signer: crate::account::Signer, what: Signing },
    Desk { data: std::path::PathBuf, signer: crate::account::Signer, what: DeskJob },
    Read(Reading),
}

impl Job {
    pub fn steps(&self) -> Option<Steps> {
        match self {
            Job::Signed { what: Signing::RotateKey { steps, .. }, .. } => Some(steps.clone()),
            Job::Signed { what: Signing::Succeed { steps, .. }, .. } | Job::Desk { what: DeskJob::ServiceMigrate { steps, .. }, .. } => steps.clone(),
            _ => None,
        }
    }

    fn ran(self) -> Done {
        let (steps, kind) = (self.steps(), self.kind());
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(self))).unwrap_or_else(|p| Done::Broke(format!("{} · {}", kind.as_str(), crate::desk_task::panic_said(p.as_ref()))));
        if let Some(s) = steps {
            s.end(crate::moves::ended(&done));
        }
        done
    }

    pub fn at_gate(&self) -> bool {
        match self {
            _ => false,
        }
    }
}

impl Job {
    pub fn kind(&self) -> crate::desk_task::Kind {
        use crate::desk_task::Kind;
        match self {
            Job::Signed { .. } => Kind::Signed,
            Job::Desk { .. } => Kind::Desk,
            Job::Read(_) => Kind::LongRead,
        }
    }

    pub fn act(&self) -> crate::exit::Act {
        use crate::exit::Act;
        match self {
            Job::Signed { what, .. } => what.act(),
            Job::Desk { what, .. } => what.act(),
            Job::Read(Reading::Profiles { .. }) => Act::ReadProfiles,
            Job::Read(Reading::Door(_)) => Act::DoorCheck,
        }
    }

    pub fn keeper(&self) -> Option<std::sync::Arc<dyn galeed_chain::settled::Keep>> {
        match self {
            Job::Read(Reading::Door(_)) => None,
            Job::Signed { .. } | Job::Desk { .. } | Job::Read(Reading::Profiles { .. }) => Some(crate::sendx::record::settled_keeper()),
        }
    }
}

impl Job {
    pub fn word(&self) -> crate::lang::Key {
        match self {
            Job::Signed { what, .. } => what.word(),
            Job::Desk { what, .. } => what.word(),
            Job::Read(r) => r.word(),
        }
    }
}

impl Signing {
    pub fn word(&self) -> crate::lang::Key {
        use crate::lang::Key;
        match self {
            Signing::Anchor { from: AnchorFor::Dispatch, .. } => Key::DispatchGoAnchor,
            Signing::SetStatus { open: true, .. } => Key::StatusReopen,
            Signing::JoinGuild { again: true, .. } => Key::GuildFollowNew,
            Signing::BridgeNext { claims: true, .. } => Key::FlowClaim,
            Signing::RosterStatus { active: true, .. } => Key::RosterResume,
            Signing::Sweep { leave: true, .. } => Key::SweepLeave,
            Signing::ReferralPublish { ask, .. } if !crate::align::carried_on(ask.replaces.as_deref()) => Key::RefReplace,
            Signing::DuesPublish { ask, .. } if ask.stop => Key::DuesStop,
            _ => Self::word_named(self.name()).unwrap_or(Key::StageSign),
        }
    }

    pub fn word_named(name: &str) -> Option<crate::lang::Key> {
        use crate::lang::Key;
        Some(match name {
            "Annotate" => Key::U3AnnotateGo,
            "MintAmanah" | "Anchor" | "Doc" | "Register" => Key::SettingsArchivePublish,
            "DocRepublish" => Key::StudioDocRepublish,
            "AcceptSeat" => Key::OffersAccept,
            "SetStatus" => Key::StatusPause,
            "ResignSeat" => Key::OffersResign,
            "AdvanceSeat" => Key::StampBatchGo,
            "ExitNote" => Key::CasesDetailNote,
            "RotateKey" | "Succeed" => Key::SettingsRotate,
            "Accede" => Key::MoveAccede,
            "Request" => Key::MoveRequestExport,
            "SetPayout" => Key::WalletEarly,
            "Withdraw" => Key::WalletWithdraw,
            "SplitRelease" => Key::WalletSettle,
            "SignNote" => Key::DispatchGoNote,
            "DispatchEntry" => Key::DispatchGoEntry,
            "JoinGuild" => Key::GuildJoin,
            "LeaveGuild" => Key::GuildLeaveAsk,
            "ReferralDeclare" | "ReferralPublish" | "DuesPublish" => Key::RefPublish,
            "ReferralClient" | "ReferralClientPublish" => Key::RefAddClient,
            "RuleSeat" => Key::VerdictSignOutAsk,
            "RosterPublish" => Key::RosterPublish,
            "RosterStatus" => Key::RosterRetire,
            "ClearDelegation" => Key::DelegationClear,
            "RouterDeploy" => Key::RouterDeploy,
            "WriteSuccession" => Key::MoveEntryOnly,
            "Sweep" => Key::SweepSend,
            "OpenSealed" => Key::SealedOpen,
            "BindKey" => Key::BindGo,
            "CovenantPublish" => Key::GstudioCovenantPublish,
            "CardPublish" => Key::GuildCardPublish,
            "Engage" => Key::PanelFormGo,
            "CompanyExecute" => Key::CompanyExecute,
            "ComplaintAnchor" => Key::DispatchGoAnchor,
            "ReportSend" => Key::SeatreportConfirmTitle,
            "Resend" => Key::U3BumpKey,
            "Bridge" => Key::BridgeDepositKey,
            "BridgeNext" => Key::WdProveKey,
            "EthSend" => Key::SweepSend,
            _ => return None,
        })
    }
}

impl DeskJob {
    pub fn word(&self) -> crate::lang::Key {
        match self {
            DeskJob::ServicePublish { change: crate::served::Change::Remove(_), .. } => crate::lang::Key::KitRemove,
            DeskJob::ServicePublish { change: crate::served::Change::Again, .. } => crate::lang::Key::DeskSubsMigratedGo,
            _ => Self::word_named(self.name()).unwrap_or(crate::lang::Key::StageSign),
        }
    }

    pub fn word_named(name: &str) -> Option<crate::lang::Key> {
        use crate::lang::Key;
        Some(match name {
            "PassIssue" => Key::DeskPassConfirmTitle,
            "Abandon" => Key::DeskAbandon,
            "Refusal" => Key::DeskBlockedSign,
            "ReportGate" => Key::LedgerHealthGo,
            "ReportSign" => Key::DeskReportSign,
            "ReportCommit" => Key::DeskReportCommit,
            "ServicePublish" => Key::DeskSubsAccept,
            "ServiceMigrate" => Key::SettingsRotate,
            "AlignFix" => Key::AlignFix,
            "Carry" => Key::CarryGo,
            _ => return None,
        })
    }
}

impl Reading {
    pub fn word(&self) -> crate::lang::Key {
        Self::word_named(self.name()).unwrap_or(crate::lang::Key::StageReadChain)
    }

    pub fn word_named(name: &str) -> Option<crate::lang::Key> {
        use crate::lang::Key;
        Some(match name {
            "Profiles" => Key::AuditDo,
            "Door" => Key::DoorCheck,
            _ => return None,
        })
    }
}

impl Signing {
    pub fn effect(&self) -> crate::publish::Effect {
        use crate::publish::Effect;
        match self {
            Signing::ClearDelegation { .. } | Signing::Sweep { .. } | Signing::SplitRelease { .. } | Signing::Bridge { .. } | Signing::BridgeNext { .. } | Signing::EthSend { .. } => Effect::KeyOwn,
            Signing::RotateKey { .. } | Signing::WriteSuccession { .. } => Effect::HandOff,
            _ => Effect::Write,
        }
    }

    pub fn act(&self) -> crate::exit::Act {
        use crate::exit::Act;
        match self {
            Signing::Annotate { .. } => Act::Annotate,
            Signing::MintAmanah { .. } => Act::MintAmanah,
            Signing::Anchor { .. } => Act::Anchor,
            Signing::Doc { .. } => Act::DocBuild,
            Signing::Register { .. } | Signing::DocRepublish { .. } => Act::Register,
            Signing::BindKey { .. } => Act::Annotate,
            Signing::OpenSealed { .. } => Act::DoorCheck,
            Signing::ClearDelegation { .. } => Act::SetPayout,
            Signing::RouterDeploy { .. } => Act::RouterDeploy,
            Signing::Sweep { .. } => Act::Succeed,
            Signing::WriteSuccession { .. } => Act::Succeed,
            Signing::AcceptSeat { .. } => Act::AcceptSeat,
            Signing::SetStatus { .. } => Act::SetStatus,
            Signing::ResignSeat { .. } => Act::ResignSeat,
            Signing::AdvanceSeat { .. } => Act::AdvanceSeat,
            Signing::ExitNote { .. } => Act::ExitNote,
            Signing::RotateKey { .. } | Signing::Accede { .. } | Signing::Request { .. } => Act::Succeed,
            Signing::SetPayout { .. } => Act::SetPayout,
            Signing::Withdraw { .. } | Signing::SplitRelease { .. } => Act::Withdraw,
            Signing::SignNote { .. } => Act::SignNote,
            Signing::DispatchEntry { .. } => Act::DispatchEntry,
            Signing::JoinGuild { .. } => Act::JoinGuild,
            Signing::LeaveGuild { .. } => Act::LeaveGuild,
            Signing::ReferralDeclare { .. } | Signing::ReferralClient { .. } => Act::Annotate,
            Signing::ReferralPublish { .. } | Signing::ReferralClientPublish { .. } | Signing::DuesPublish { .. } => Act::RosterPublish,
            Signing::RuleSeat { .. } => Act::RuleSeat,
            Signing::RosterPublish { .. } | Signing::CovenantPublish { .. } | Signing::CardPublish { .. } => Act::RosterPublish,
            Signing::RosterStatus { .. } => Act::RosterStatus,
            Signing::Succeed { .. } => Act::Succeed,
            Signing::Engage { .. } => Act::Engage,
            Signing::ComplaintAnchor { .. } => Act::ComplaintAnchor,
            Signing::ReportSend { .. } => Act::ReportSend,
            Signing::CompanyExecute { .. } => Act::CompanyExecute,
            Signing::Resend { .. } => Act::Resend,
            Signing::Bridge { .. } | Signing::BridgeNext { .. } | Signing::EthSend { .. } => Act::Withdraw,
        }
    }
}

impl DeskJob {
    pub fn act(&self) -> crate::exit::Act {
        use crate::exit::Act;
        match self {
            DeskJob::PassIssue { .. } => Act::PassIssue,
            DeskJob::Abandon { .. } => Act::Abandon,
            DeskJob::Refusal { .. } => Act::RefusalRecord,
            DeskJob::ReportGate { .. } => Act::ReportGate,
            DeskJob::ReportSign { .. } => Act::ReportSign,
            DeskJob::ReportCommit { .. } => Act::ReportCommit,
            DeskJob::ServicePublish { .. } | DeskJob::ServiceMigrate { .. } => Act::ServicePublish,
            DeskJob::AlignFix { .. } | DeskJob::Carry { .. } => Act::RosterPublish,
        }
    }
}

crate::cover::named! {
pub enum Reading {
    Profiles { data: std::path::PathBuf, guild: String, wire: crate::publish::Wire, pointer: String, who: Vec<String> },
    Door(Box<crate::doorcheck::Owned>),
}
}

pub enum Readout {
    Profiles { guild: String, profiles: crate::quality::Counted },
    Door(Box<(crate::doorcheck::Owned, crate::doorcheck::Checked)>),
}

crate::cover::named! {
pub enum Signing {
    Annotate { note_md: String, subject: Option<String> },
    MintAmanah { wire: crate::publish::Wire, draft: Box<crate::amanah::Draft> },
    Anchor { wire: crate::publish::Wire, entry_id: String, from: AnchorFor },
    Doc { wire: crate::publish::Wire, draft: Box<crate::amanah::Draft>, card: crate::amanah::Card, entry_id: String, anchors: Vec<galeed::json::Value> },
    Register { wire: crate::publish::Wire, doc: Vec<u8> },
    DocRepublish { wire: crate::publish::Wire },
    AcceptSeat { wire: crate::publish::Wire, contract: String, case_id: String, seat: u64, auto: bool },
    SetStatus { wire: crate::publish::Wire, open: bool },
    ResignSeat { wire: crate::publish::Wire, contract: String, case_id: String, seat: u64, leaving: crate::publish::Leaving },
    AdvanceSeat { wire: crate::publish::Wire, contract: String, case_id: String, seat: u64 },
    ExitNote { body: galeed::json::Value },
    RotateKey { wire: crate::publish::Wire, to: crate::moves::NewKey, reason: String, statement: String, now: u64, out: Option<std::path::PathBuf>, steps: Steps },
    Accede { wire: crate::publish::Wire, holder: String },
    Request { wire: crate::publish::Wire, holder: String, out: std::path::PathBuf },
    SetPayout { wire: crate::publish::Wire, contract: String, payout: String, holder: String },
    Withdraw { wire: crate::publish::Wire, contract: String, token: String, holder: String },
    SplitRelease { wire: crate::publish::Wire, split: String, token: String },
    SignNote { draft: Box<crate::dispatching::Draft>, issued: u64 },
    DispatchEntry { note_hash: String },
    JoinGuild { wire: crate::publish::Wire, pointer: String, again: bool },
    LeaveGuild { wire: crate::publish::Wire, pointer: String, note_md: String },
    ReferralDeclare { wire: crate::publish::Wire, ask: Box<crate::publish::referral::DeclarationAsk> },
    ReferralClient { wire: crate::publish::Wire, ask: crate::publish::referral::ClientAsk },
    ReferralPublish { wire: crate::publish::Wire, ask: Box<crate::publish::referral::DeclarationAsk> },
    ReferralClientPublish { wire: crate::publish::Wire, ask: crate::publish::referral::ClientAsk },
    DuesPublish { wire: crate::publish::Wire, ask: Box<crate::publish::referral::DuesAsk> },
    RuleSeat { wire: crate::publish::Wire, contract: String, case_id: String, seat: u64, ruling: crate::publish::Ruling },
    RosterPublish { wire: crate::publish::Wire, doc: galeed::json::Value, receipt: galeed::json::Value, now: u64, ask: crate::company::Ask },
    RosterStatus { wire: crate::publish::Wire, active: bool, now: u64, ask: crate::company::Ask },
    ClearDelegation { wire: crate::publish::Wire },
    RouterDeploy { wire: crate::publish::Wire, table: Vec<u8> },
    WriteSuccession { wire: crate::publish::Wire, to: String, reason: String, statement: String, now: u64 },
    Sweep { wire: crate::publish::Wire, from: String, to: String, pay_to: String, leave: bool },
    OpenSealed { case_id: String, manifest: String, from: Option<std::path::PathBuf> },
    BindKey { wire: crate::publish::Wire, now: u64 },
    CovenantPublish { wire: crate::publish::Wire, draft: Box<crate::roster::Draft>, now: u64, ask: crate::company::Ask },
    CardPublish { wire: crate::publish::Wire, card: Box<crate::amanah::Card>, now: u64, ask: crate::company::Ask },
    Succeed { wire: crate::publish::Wire, form: crate::tenure::SucceedForm, now: u64, ask: crate::company::Ask, steps: Option<Steps> },
    Engage { wire: crate::publish::Wire, form: crate::panel::EngageForm, now: u64, ask: crate::company::Ask },
    CompanyExecute { wire: crate::publish::Wire, hash: String },
    ComplaintAnchor { wire: crate::publish::Wire, id: String },
    ReportSend { wire: crate::publish::Wire, file: String },
    Resend { wire: crate::publish::Wire, tx: String, cap: u128 },
    Bridge { wire: crate::publish::Wire, amount: crate::bridge::Amount, to: Option<u64>, now: u64 },
    BridgeNext { id: String, claims: bool, now: u64 },
    EthSend { wire: crate::publish::Wire, to: String, amount: crate::bridge::Amount },
}
}

pub enum Born {
    Words(Vec<u8>),
    Existing([u8; 32]),
}

pub enum Added {
    Words(Vec<u8>),
    Existing([u8; 32]),
    FromLocal(String),
}

pub enum Done {
    Ok(Outcome),
    Refused(Refusal),
    Broke(String),
}

pub enum Outcome {
    Signed { what: SignedKind, step: crate::publish::Step, anchors: Vec<galeed::json::Value>, doc: Vec<u8>, hash: String, reread: Option<std::sync::Arc<Reread>>, followed: Vec<(u64, crate::moves::Carried)> },
    Read(Readout),
    Desk(DeskDone),
}

impl Outcome {
    pub fn kind(&self) -> crate::desk_task::Kind {
        use crate::desk_task::Kind;
        match self {
            Outcome::Signed { .. } => Kind::Signed,
            Outcome::Read(_) => Kind::LongRead,
            Outcome::Desk(_) => Kind::Desk,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnchorFor {
    Dispatch,
    Studio,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignedKind {
    AcceptSeat,
    RuleSeat,
    SetStatus,
    ResignSeat,
    AdvanceSeat,
    ExitNote,
    RotateKey,
    Accede,
    Request,
    SetPayout,
    Withdraw,
    SplitRelease,
    JoinGuild(bool),
    LeaveGuild,
    ReferralDeclare,
    ReferralClient,
    ReferralPublish,
    ReferralClientPublish,
    DuesPublish,
    RosterPublish,
    RosterStatus,
    CovenantPublish,
    CardPublish,
    BindKey,
    OpenSealed,
    ClearDelegation,
    RouterDeploy,
    Sweep,
    WriteSuccession,
    Succeed,
    Engage,
    ComplaintAnchor,
    ReportSend,
    CompanyExecute,
    SignNote,
    DispatchEntry,
    Annotate,
    MintAmanah,
    Anchor(AnchorFor),
    Doc,
    Register,
    DocRepublish,
    Resend,
    Bridge,
    BridgeBack,
    EthSend,
}

pub type Apply = Box<dyn FnOnce(&mut crate::state::Shell) + Send>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyId(pub u64);

pub trait Window {
    fn wake(&self);
    fn claim_press(&self) -> Option<KeyId>;
    fn handle(&self) -> Handle;
}

pub type Handle = std::sync::Arc<dyn Window + Send + Sync>;

pub struct NoWindow;

impl Window for NoWindow {
    fn wake(&self) {}
    fn claim_press(&self) -> Option<KeyId> {
        None
    }
    fn handle(&self) -> Handle {
        std::sync::Arc::new(NoWindow)
    }
}

pub fn of(h: &Option<Handle>) -> Option<&dyn Window> {
    h.as_deref().map(|w| w as &dyn Window)
}

pub const READ_LANES: usize = 2;

static LANES: (std::sync::Mutex<usize>, std::sync::Condvar) = (std::sync::Mutex::new(0), std::sync::Condvar::new());

struct Lane;

impl Lane {
    fn take() -> Lane {
        let (m, c) = &LANES;
        let mut n = m.lock().unwrap_or_else(|e| e.into_inner());
        while *n >= READ_LANES {
            n = c.wait(n).unwrap_or_else(|e| e.into_inner());
        }
        *n += 1;
        Lane
    }
}

impl Drop for Lane {
    fn drop(&mut self) {
        let (m, c) = &LANES;
        let mut n = m.lock().unwrap_or_else(|e| e.into_inner());
        *n = n.saturating_sub(1);
        c.notify_one();
    }
}

pub struct Reader {
    tx: Sender<(crate::desk_task::Read, u64, Apply)>,
    rx: Receiver<(crate::desk_task::Read, u64, Apply)>,
    inflight: Vec<(crate::desk_task::Read, u64, Option<crate::lang::Key>)>,
    serial: u64,
    hands: Vec<(crate::desk_task::Read, crate::desk_task::Joined<()>)>,
    pub home: std::path::PathBuf,
    pub inline: bool,
    pub ctx: Option<crate::work::Handle>,
}

impl Default for Reader {
    fn default() -> Reader {
        let (tx, rx) = std::sync::mpsc::channel();
        Reader { tx, rx, inflight: Vec::new(), serial: 0, hands: Vec::new(), home: std::path::PathBuf::new(), inline: false, ctx: None }
    }
}

impl Reader {
    pub fn for_home(home: std::path::PathBuf) -> Reader {
        Reader { home, ..Reader::default() }
    }
    pub fn busy(&self) -> bool {
        !self.inflight.is_empty()
    }
    pub fn running(&self, key: crate::desk_task::Read) -> bool {
        self.inflight.iter().any(|(k, _, _)| *k == key)
    }

    pub fn writing(&self) -> Vec<crate::desk_task::Read> {
        self.inflight.iter().map(|(k, _, _)| *k).filter(|k| k.writes()).collect()
    }

    pub fn told(&self) -> Vec<crate::lang::Key> {
        self.inflight.iter().filter_map(|(_, _, w)| *w).collect()
    }
    pub fn spawn(&mut self, ctx: Option<&dyn crate::work::Window>, key: crate::desk_task::Read, pressed: bool, supersede: bool, read: impl FnOnce() -> Apply + Send + 'static) -> bool {
        if self.running(key) && !supersede {
            return false;
        }
        self.serial += 1;
        let serial = self.serial;
        self.inflight.retain(|(k, _, _)| *k != key);
        self.inflight.push((key, serial, (pressed && key.writes()).then(|| key.word())));
        let tx = self.tx.clone();
        let ctx = ctx.map(|c| c.handle()).or_else(|| self.ctx.clone());
        let ticket = crate::desk_task::Kind::Read(key).follows_source().then(|| crate::desk_task::ticket(&self.home));
        let spawned = crate::desk_task::start_named(&crate::desk_task::Kind::Read(key).as_str(), move || {
            crate::desk_task::hold_ticket(ticket.clone());
            let _lane = key.asks_nodes().then(Lane::take);
            let _round = galeed_chain::phase::open();
            crate::desk_task::cut_when_moved(ticket);
            galeed_chain::action::keep_in(crate::sendx::record::settled_keeper());
            let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(read)).unwrap_or_else(|p| {
                let said = crate::desk_task::panic_said(p.as_ref());
                let broke: Apply = Box::new(move |s: &mut crate::state::Shell| s.fail(crate::actions::Refusal::named(crate::lang::with_detail(READ_BROKE, said))));
                broke
            });
            if tx.send((key, serial, got)).is_ok() {
                if let Some(c) = ctx {
                    c.wake();
                }
            }
        });
        match spawned {
            Ok(h) => {
                self.hands.retain(|(_, h)| !h.is_finished());
                self.hands.push((key, h));
                true
            }
            Err(_) => {
                self.inflight.retain(|(k, n, _)| !(*k == key && *n == serial));
                false
            }
        }
    }

    pub fn shutdown(&mut self, until: std::time::Instant) -> crate::desk_task::Reaped {
        let mut r = crate::desk_task::Reaped::default();
        let mut wait = Vec::new();
        for (k, h) in std::mem::take(&mut self.hands).into_iter().filter(|(_, h)| !h.is_finished()) {
            r.flying.push(crate::desk_task::Kind::Read(k));
            if k.writes() {
                r.waited.push(crate::desk_task::Kind::Read(k));
                wait.push(h);
            } else {
                r.not_waited.push(crate::desk_task::Kind::Read(k));
            }
        }
        r.joined = crate::desk_task::join_until(wait, until);
        self.inflight.clear();
        r
    }
    pub fn drain(&mut self) -> Vec<(crate::desk_task::Read, u64, Apply)> {
        let mut out = Vec::new();
        while let Ok((key, serial, apply)) = self.rx.try_recv() {
            if let Some(at) = self.inflight.iter().position(|(k, n, _)| *k == key && *n == serial) {
                self.inflight.remove(at);
                out.push((key, serial, apply));
            }
        }
        out
    }

    pub fn in_flight_serial(&self, key: crate::desk_task::Read) -> Option<u64> {
        self.inflight.iter().find(|(k, _, _)| *k == key).map(|(_, n, _)| *n)
    }
}

pub const READ_BROKE: &str = "read-broke";

struct Flying {
    serial: u64,
    kind: crate::desk_task::Kind,
    key: Option<crate::work::KeyId>,
    gate: bool,
    reading: bool,
    told: Option<crate::lang::Key>,
    hand: Option<crate::desk_task::Joined<()>>,
}

pub struct Worker {
    tx: Sender<(u64, Done)>,
    rx: Receiver<(u64, Done)>,
    flying: Vec<Flying>,
    serial: u64,
    bounced: Vec<Done>,
    landed: Option<crate::work::KeyId>,
    landed_gate: bool,
    landed_kind: Option<crate::desk_task::Kind>,
    pub home: std::path::PathBuf,
}

impl Default for Worker {
    fn default() -> Worker {
        let (tx, rx) = std::sync::mpsc::channel();
        Worker { tx, rx, flying: Vec::new(), serial: 0, bounced: Vec::new(), landed: None, landed_gate: false, landed_kind: None, home: std::path::PathBuf::new() }
    }
}

impl Worker {
    pub fn for_home(home: std::path::PathBuf) -> Worker {
        Worker { home, ..Worker::default() }
    }
}

impl Worker {
    pub fn busy(&self) -> bool {
        !self.flying.is_empty()
    }

    pub fn reading(&self) -> bool {
        self.flying.iter().any(|f| f.reading)
    }

    pub(crate) fn hold_for_test(&mut self, kind: crate::desk_task::Kind) {
        self.serial += 1;
        self.flying.push(Flying { serial: self.serial, kind, key: None, gate: false, reading: false, told: None, hand: None });
    }

    #[cfg(test)]
    pub(crate) fn land_for_test(&mut self, kind: crate::desk_task::Kind, steps: &Steps, done: Done) {
        self.flying.clear();
        self.hold_for_test(kind);
        steps.end(crate::moves::ended(&done));
        let _ = self.tx.send((self.serial, done));
    }

    #[cfg(test)]
    pub(crate) fn land_keyed_for_test(&mut self, key: KeyId, done: Done) {
        self.hold_for_test(crate::desk_task::Kind::Desk);
        self.flying.iter_mut().for_each(|f| f.key = Some(key));
        let _ = self.tx.send((self.serial, done));
    }

    pub(crate) fn hold_said_for_test(&mut self, kind: crate::desk_task::Kind, word: crate::lang::Key) {
        self.serial += 1;
        self.flying.push(Flying { serial: self.serial, kind, key: None, gate: false, reading: false, told: Some(word), hand: None });
    }

    pub fn in_flight(&self, kind: crate::desk_task::Kind) -> bool {
        self.flying.iter().any(|f| f.kind == kind)
    }

    pub fn kinds(&self) -> Vec<crate::desk_task::Kind> {
        self.flying.iter().map(|f| f.kind).collect()
    }

    pub fn told(&self) -> Vec<crate::lang::Key> {
        self.flying.iter().filter_map(|f| f.told).collect()
    }

    pub fn running_key(&self) -> Option<crate::work::KeyId> {
        self.flying.iter().find_map(|f| f.key)
    }

    pub fn landed_at_gate(&self) -> bool {
        self.landed_gate
    }

    pub fn landed_kind(&self) -> Option<crate::desk_task::Kind> {
        self.landed_kind
    }

    pub fn landed_key(&mut self) -> Option<crate::work::KeyId> {
        self.landed.take()
    }

    pub fn start(&mut self, ctx: &dyn Window, job: Job) -> bool {
        let key = ctx.claim_press();
        self.start_for(ctx, job, key)
    }

    fn free_for(&self, kind: crate::desk_task::Kind) -> bool {
        let signing = kind.lane() == crate::desk_task::Lane::Signing;
        !self.flying.iter().any(|f| f.kind == kind || (signing && f.kind.lane() == crate::desk_task::Lane::Signing))
    }

    pub fn start_for(&mut self, ctx: &dyn Window, job: Job, key: Option<KeyId>) -> bool {
        let kind = job.kind();
        if !self.free_for(kind) {
            self.bounced.push(Done::Refused(Refusal::Busy));
            ctx.wake();
            return false;
        }
        self.serial += 1;
        let serial = self.serial;
        let (gate, reading, told) = (job.at_gate(), matches!(job, Job::Read(_)), Some(job.word()));
        let tx = self.tx.clone();
        let wake = ctx.handle();
        let ticket = kind.follows_source().then(|| crate::desk_task::ticket(&self.home));
        let keeper = job.keeper();
        let spawned = crate::desk_task::start_named(&kind.as_str(), move || {
            crate::desk_task::hold_ticket(ticket);
            let round = galeed_chain::phase::open();
            if let Some(k) = keeper {
                galeed_chain::action::keep_in(k);
            }
            let done = job.ran();
            drop(round);
            if tx.send((serial, done)).is_err() {
                return;
            }
            wake.wake();
        });
        match spawned {
            Ok(h) => {
                self.flying.push(Flying { serial, kind, key, gate, reading, told, hand: Some(h) });
                true
            }
            Err(e) => {
                self.bounced.push(Done::Broke(format!("{} · {e}", kind.as_str())));
                false
            }
        }
    }


    fn land(&mut self, at: usize) {
        let f = self.flying.remove(at);
        self.landed = f.key;
        self.landed_gate = f.gate;
        self.landed_kind = Some(f.kind);
    }

    pub fn take(&mut self) -> Option<Done> {
        if !self.bounced.is_empty() {
            self.landed = None;
            self.landed_gate = false;
            self.landed_kind = None;
            return Some(self.bounced.remove(0));
        }
        if let Ok((serial, d)) = self.rx.try_recv() {
            if let Some(at) = self.flying.iter().position(|f| f.serial == serial) {
                self.land(at);
            }
            return Some(d);
        }
        let gone = self.flying.iter().position(|f| f.hand.as_ref().is_some_and(crate::desk_task::Joined::is_finished))?;
        if let Ok((serial, d)) = self.rx.try_recv() {
            if let Some(at) = self.flying.iter().position(|f| f.serial == serial) {
                self.land(at);
            }
            return Some(d);
        }
        let kind = self.flying[gone].kind;
        self.land(gone);
        Some(Done::Broke(format!("{} · {WORKER_GONE}", kind.as_str())))
    }

    pub fn shutdown(&mut self, until: std::time::Instant) -> crate::desk_task::Reaped {
        let mut r = crate::desk_task::Reaped::default();
        let mut wait = Vec::new();
        for f in std::mem::take(&mut self.flying) {
            r.flying.push(f.kind);
            match f.hand {
                Some(h) if f.kind.waited_at_quit() => {
                    r.waited.push(f.kind);
                    wait.push(h);
                }
                _ => r.not_waited.push(f.kind),
            }
        }
        r.joined = crate::desk_task::join_until(wait, until);
        r
    }
}

pub const WORKER_GONE: &str = "the worker ended without an outcome";

pub fn run(job: Job) -> Done {
    let _press = crate::exit::press();
    let _acting = match &job {
        Job::Signed { data, signer, .. } | Job::Desk { data, signer, .. } => galeed_cli::net::acting_as(Some((data.as_path(), signer.account()))),
        Job::Read(Reading::Profiles { data, guild, .. }) => galeed_cli::net::acting_as(Some((data.as_path(), guild.as_str()))),
        Job::Read(Reading::Door(_)) => galeed_cli::net::acting_as(None),
    };
    let after = match &job {
        Job::Signed { data, signer, .. } | Job::Desk { data, signer, .. } => Some((data.clone(), signer.account().to_string(), signer.key().to_string())),
        _ => None,
    };
    let mut out = match job {
        Job::Signed { data, signer, what } => signed(&data, &signer, what),
        Job::Desk { data, signer, what } => desk(&data, &signer, what),
        Job::Read(r) => Ok(Outcome::Read(read(r))),
    };
    if let (Ok(o), Some((data, account, key))) = (&mut out, after) {
        match o {
            Outcome::Signed { reread, .. } => *reread = Some(std::sync::Arc::new(Reread::ledger(&data, &account))),
            Outcome::Desk(d) if d.what != DeskWhat::Migrate => d.reread = Some(std::sync::Arc::new(Reread::books(&data, &account, &key, crate::verifier_books::after_desk(d.what)))),
            Outcome::Desk(_) | Outcome::Read(_) => {}
        }
    }
    match out {
        Ok(o) => Done::Ok(o),
        Err(r) => Done::Refused(r),
    }
}

pub fn scanned_first(data: &std::path::Path, address: &str, note: &str, wire: Option<&crate::publish::Wire>) -> Result<(), galeed::json::Value> {
    wire.map(|w| crate::inbox::scan(data, address, note, w)).transpose().map(|_| ()).map_err(|why| crate::roster::refused(&why))
}

crate::cover::named! {
#[derive(Clone, Debug)]
pub enum DeskJob {
    PassIssue { note: String, from: u64, to: u64, order: String, second: Option<(u64, u64, String)>, dir: Option<std::path::PathBuf>, zone: crate::clock::Zone, out: Vec<std::path::PathBuf> },
    Abandon { note: String, reason: String, now: u64 },
    Refusal { note: String, pass: String, at: u64, place: String, order: String, photos: Vec<String>, out: Option<std::path::PathBuf> },
    ReportGate { note: String, draft: crate::reports::Draft, kit: crate::reports::Kit, zikaron: Option<String>, now: u64, wire: Option<crate::publish::Wire> },
    ReportSign { note: String, draft: crate::reports::Draft, kit: crate::reports::Kit, zikaron: Option<String>, now: u64, dir: Option<std::path::PathBuf>, wire: Option<crate::publish::Wire> },
    ReportCommit { note: String, wire: crate::publish::Wire },
    ServicePublish { wire: crate::publish::Wire, change: crate::served::Change, at: u64 },
    ServiceMigrate { wire: crate::publish::Wire, to: crate::moves::NewKey, at: u64, out: Option<std::path::PathBuf>, steps: Option<Steps> },
    AlignFix { role: crate::roles::Role, only: Option<u64>, entry: Option<String>, at: u64 },
    Carry { role: crate::roles::Role, record: galeed_seal::ground::Chain, at: u64, given: Option<crate::align::Given>, legs: Option<Legs>, find: bool },
}
}

#[derive(Clone, Debug)]
pub struct DeskDone {
    pub what: DeskWhat,
    pub ok: bool,
    pub says: String,
    pub gate: Option<galeed::json::Value>,
    pub files: Vec<std::path::PathBuf>,
    pub note: Option<String>,
    pub reread: Option<std::sync::Arc<Reread>>,
}

impl DeskJob {
    pub fn note(&self) -> Option<&str> {
        match self {
            DeskJob::PassIssue { note, .. } | DeskJob::Abandon { note, .. } | DeskJob::Refusal { note, .. } | DeskJob::ReportGate { note, .. } | DeskJob::ReportSign { note, .. } | DeskJob::ReportCommit { note, .. } => Some(note),
            DeskJob::ServicePublish { .. } | DeskJob::ServiceMigrate { .. } | DeskJob::AlignFix { .. } | DeskJob::Carry { .. } => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeskWhat {
    Pass,
    Abandon,
    Refusal,
    Gate,
    Sign,
    Commit,
    Service,
    Migrate,
    Align,
    Carry,
}

impl DeskWhat {
    pub fn done(self) -> crate::lang::Key {
        use crate::lang::Key;
        match self {
            DeskWhat::Pass => Key::DeskDonePass,
            DeskWhat::Abandon => Key::DeskDoneAbandon,
            DeskWhat::Refusal => Key::DeskDoneRefusal,
            DeskWhat::Gate => Key::DeskDoneGate,
            DeskWhat::Sign => Key::DeskDoneSign,
            DeskWhat::Commit => Key::DeskDoneReportCommit,
            DeskWhat::Service | DeskWhat::Migrate => Key::DeskDoneService,
            DeskWhat::Align => Key::AlignSent,
            DeskWhat::Carry => Key::CarryLanded,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            DeskWhat::Pass => "pass",
            DeskWhat::Abandon => "abandon",
            DeskWhat::Refusal => "refusal",
            DeskWhat::Gate => "gate",
            DeskWhat::Sign => "sign",
            DeskWhat::Commit => "report-commit",
            DeskWhat::Service => "service-publish",
            DeskWhat::Migrate => "service-migrate",
            DeskWhat::Align => "chain-align",
            DeskWhat::Carry => "chain-add",
        }
    }
}

fn said_list(words: &[String]) -> Vec<u8> {
    galeed::json::canonical(&galeed::json::Value::Arr(words.iter().map(|w| galeed::json::Value::Str(w.clone())).collect())).unwrap_or_default()
}

fn refusal_word(v: &galeed::json::Value) -> String {
    galeed::answer::name_of(v).map(|c| galeed_cli::codes::word_of(&c)).unwrap_or_else(|| "other".to_string())
}

fn desk(data: &std::path::Path, signer: &crate::account::Signer, what: DeskJob) -> Result<Outcome, Refusal> {
    let address = signer.account();
    if let DeskJob::ServiceMigrate { to, .. } = &what {
        if let Some(face) = crate::moves::carry_resume(data, signer, to) {
            let says = face.get(galeed_cli::names::RD_TO).and_then(galeed::json::Value::as_str).unwrap_or_default().to_string();
            let gate = galeed::json::Value::Obj(vec![("move".to_string(), face)]);
            return Ok(Outcome::Desk(DeskDone { what: DeskWhat::Migrate, ok: true, says, gate: Some(gate), files: Vec::new(), note: None, reread: None }));
        }
    }
    let key = crate::publish::signing_key(data, signer)?;
    let named = refusal_word;
    let done = |what: DeskWhat, ok: bool, says: String| DeskDone { what, ok, says, gate: None, files: Vec::new(), note: None, reread: None };
    let about = what.note().map(str::to_string);
    let mut out = match what {
        DeskJob::PassIssue { note, from, to, order, second, dir, zone, out } => {
            let issued = match &second {
                None => crate::passes::issue(data, address, &key, &note, from, to, &order).map(|i| vec![i]),
                Some((f2, t2, o2)) => crate::passes::issue_pair(data, address, &key, &note, (from, to, &order), (*f2, *t2, o2)).map(|two| two.to_vec()),
            };
            match (issued, crate::inbox::find(data, address, &note)) {
                (Ok(list), Ok(n)) => {
                    let mut files = Vec::new();
                    let mut bad = list.iter().zip(&out).find_map(|(i, at)| paper_out(at, &i.pass, &list));
                    for i in &list {
                        match crate::passes::export_pdfs(data, i, &n, dir.as_deref(), zone) {
                            Ok(f) => files.extend(f),
                            Err(e) => bad = Some(e),
                        }
                    }
                    match bad {
                        Some(e) => done(DeskWhat::Pass, false, e),
                        None => DeskDone { what: DeskWhat::Pass, ok: true, says: list.iter().map(|i| i.hash()).collect::<Vec<_>>().join(" "), gate: None, files, note: None, reread: None },
                    }
                }
                (Err(face), _) => done(DeskWhat::Pass, false, named(&face)),
                (_, Err(e)) => done(DeskWhat::Pass, false, e),
            }
        }
        DeskJob::Abandon { note, reason, now } => match crate::inbox::abandon(data, address, &key, &note, &reason, now) {
            Ok(_) => done(DeskWhat::Abandon, true, note),
            Err(face) => done(DeskWhat::Abandon, false, named(&face)),
        },
        DeskJob::Refusal { note, pass, at, place, order, photos, out } => match crate::inbox::refusal(data, address, &key, &note, &pass, at, &place, &order, photos) {
            Ok(b) => match out.as_deref().and_then(|at| paper_out(at, &b, &[])) {
                Some(why) => done(DeskWhat::Refusal, false, format!("{why} · {}", galeed::hexform::encode(&galeed_papers::doc::doc_id(&b)))),
                None => done(DeskWhat::Refusal, true, galeed::hexform::encode(&galeed_papers::doc::doc_id(&b))),
            },
            Err(face) => done(DeskWhat::Refusal, false, named(&face)),
        },
        DeskJob::ReportGate { note, draft, kit, zikaron, now, wire } => match scanned_first(data, address, &note, wire.as_ref()).and_then(|_| crate::reports::build(data, address, &key, &note, &draft, &kit, zikaron.as_deref(), now)) {
            Ok(b) => DeskDone { what: DeskWhat::Gate, ok: crate::reports::all_green(&b.gate), says: crate::reports::gate_refusal(&b.gate).unwrap_or_default().to_string(), gate: Some(crate::reports::gate_face(&b.gate)), files: Vec::new(), note: None, reread: None },
            Err(face) => done(DeskWhat::Gate, false, named(&face)),
        },
        DeskJob::ReportSign { note, draft, kit, zikaron, now, dir, wire } => match scanned_first(data, address, &note, wire.as_ref()).and_then(|_| crate::reports::sign_pack(data, address, &key, &note, &draft, &kit, zikaron.as_deref(), now, dir.as_deref())) {
            Ok((at, b)) => DeskDone { what: DeskWhat::Sign, ok: true, says: b.pack_hash(), gate: Some(crate::reports::gate_face(&b.gate)), files: vec![at], note: None, reread: None },
            Err(face) => DeskDone { what: DeskWhat::Sign, ok: false, says: named(&face), gate: face.get("gate").cloned(), files: Vec::new(), note: None, reread: None },
        },
        DeskJob::ReportCommit { note, wire } => {
            let v = crate::reports::commit(data, address, &key, &note, &crate::publish::Line::Wire(&wire));
            let ok = v.get("ok") != Some(&galeed::json::Value::Bool(false));
            done(DeskWhat::Commit, ok, if ok { v.get("txHash").and_then(galeed::json::Value::as_str).unwrap_or_default().to_string() } else { named(&v) })
        }
        DeskJob::ServicePublish { wire, change, at } => {
            let v = crate::served::publish(data, address, &key, &crate::publish::Line::Wire(&wire), wire.chain_id, &wire.registry, &change, at);
            let ok = v.get(galeed_cli::names::K_OK) == Some(&galeed::json::Value::Bool(true));
            let v = if ok && matches!(change, crate::served::Change::Again) { galeed_cli::cmd::with(v, crate::served::K_RESIGNED, crate::served::resign_landed(data, address, &key, &crate::publish::Line::Wire(&wire))) } else { v };
            let followed = if ok && crate::endpoints::home_chains(data, address).is_some_and(|set| set.len() > 1 && set.first() == Some(&wire.chain_id)) {
                crate::align::follow(data, signer, crate::roles::Role::Verifier, crate::align::Thing::Service, at, None).on
            } else {
                Vec::new()
            };
            crate::owed::followed(data, address, crate::align::Thing::Service, "", &followed);
            let says = if ok { v.get(galeed_cli::names::K_TX_HASH).and_then(galeed::json::Value::as_str).unwrap_or_default().to_string() } else { named(&v) };
            DeskDone { what: DeskWhat::Service, ok, says, gate: Some(crate::moves::carried_face(v, &followed)), files: Vec::new(), note: None, reread: None }
        }
        DeskJob::ServiceMigrate { wire, to, at, out, steps } => {
            let step = |n: u8| if let Some(s) = &steps { s.at(n) };
            step(0);
            let (mut ok, mut says, faces) = crate::served::rotate(data, address, &key, &to, &crate::publish::Line::Wire(&wire), wire.chain_id, &wire.registry, at, &step);
            if let Some(why) = out.as_deref().and_then(|p| crate::moves::leave_certificate(&wire, &galeed::hexform::encode(&key.address()), &to, Some(&faces), p).err()) {
                (ok, says) = (false, why);
            }
            DeskDone { what: DeskWhat::Migrate, ok, says, gate: Some(faces), files: Vec::new(), note: None, reread: None }
        }
        DeskJob::AlignFix { role, only, entry, at } => {
            let seat = crate::align::Seat::of(data, signer.key(), role);
            let shown = match &entry {
                Some(id) => crate::align::fix_entry(&seat, signer, id, at),
                None => crate::align::fix(&seat, signer, only, &[], at),
            };
            crate::owed::checked(data, &seat.account, &shown);
            let left = shown.left(entry.as_deref());
            let failed = shown.sent.iter().find(|(_, _, s)| !s.ok).map(|(_, _, s)| s.says.clone()).or_else(|| (left > 0).then(|| crate::lang::with_detail(crate::align::R_LEFT, left.to_string())));
            DeskDone { what: DeskWhat::Align, ok: failed.is_none(), says: failed.unwrap_or_default(), gate: Some(shown.face()), files: Vec::new(), note: None, reread: None }
        }
        DeskJob::Carry { role, record, at, given, legs, find } => {
            let seat = crate::align::Seat::of(data, signer.key(), role);
            let tell = |now: &[(crate::align::Leg, crate::align::LegState)]| {
                if let Some(l) = &legs {
                    l.put(now);
                }
            };
            let (ok, says, gate) = crate::align::carry_job(&seat, signer, &record, at, given.as_ref(), find, &tell);
            DeskDone { what: DeskWhat::Carry, ok, says, gate: Some(gate), files: Vec::new(), note: None, reread: None }
        }
    };
    out.note = about;
    Ok(Outcome::Desk(out))
}

fn paper_out(at: &std::path::Path, bytes: &[u8], issued: &[crate::passes::Issued]) -> Option<String> {
    let e = galeed_cli::cmd::write_path(at, bytes).err()?;
    let held: Vec<String> = issued.iter().map(|i| i.hash()).collect();
    Some(crate::lang::with_detail(galeed_glue::pack::R_UNWRITABLE, format!("{}: {e}{}", at.display(), if held.is_empty() { String::new() } else { format!(" · {}", held.join(" ")) })))
}

fn read(r: Reading) -> Readout {
    match r {
        Reading::Profiles { data, guild, wire, pointer, who } => {
            let profiles = crate::quality::profiles_on(&wire, &pointer, &who, &crate::panel::guild_chains(&data, &guild, wire.chain_id), &crate::quality::other_lines(&data, &guild, wire.chain_id));
            Readout::Profiles { profiles: crate::quality::counted(&data, &guild, profiles), guild }
        }
        Reading::Door(ask) => {
            let checked = crate::doorcheck::check(&ask.ask());
            Readout::Door(Box::new((*ask, checked)))
        }
    }
}

pub fn rotate_step(minted: &crate::publish::Step, sent: Option<&galeed::json::Value>) -> crate::publish::Step {
    use galeed_cli::names as n;
    match sent {
        None => minted.clone(),
        Some(face) if crate::moves::stands(face) => {
            let tx = |k: &str| face.get(k).and_then(|f| f.get(n::K_TX_HASH)).and_then(galeed::json::Value::as_str).map(str::to_string);
            crate::publish::Step { ok: true, says: tx(n::K_ACCEDE).or_else(|| tx(n::K_DECLARE)).unwrap_or_else(|| minted.says.clone()), entry_id: minted.entry_id.clone() }
        }
        Some(face) => {
            let said = galeed_cli::codes::said_by(face).unwrap_or_else(|| "send".to_string());
            let says = crate::moves::short_of(face).unwrap_or(said);
            crate::publish::Step { ok: false, says, entry_id: minted.entry_id.clone() }
        }
    }
}

fn signed(data: &std::path::Path, signer: &crate::account::Signer, what: Signing) -> Result<Outcome, Refusal> {
    let own;
    let signer = match &what {
        Signing::Sweep { from, .. } if signer.handed().is_none() && !signer.key().eq_ignore_ascii_case(from) => {
            own = crate::account::Signer::of(data, from);
            &own
        }
        _ => signer,
    };
    let address = signer.account();
    if let Signing::ReferralDeclare { wire, .. } | Signing::ReferralClient { wire, .. } | Signing::ReferralPublish { wire, .. } | Signing::ReferralClientPublish { wire, .. } | Signing::DuesPublish { wire, .. } = &what {
        crate::publish::referral::registry_here(wire).map_err(Refusal::named)?;
    }
    if let Signing::RotateKey { to, .. } = &what {
        if let Some(face) = crate::moves::carry_resume(data, signer, to) {
            let step = rotate_step(&crate::publish::Step::default(), Some(&face));
            let hash = face.get(galeed_cli::names::RD_TO).and_then(galeed::json::Value::as_str).unwrap_or_default().to_string();
            return Ok(Outcome::Signed { what: SignedKind::RotateKey, step, anchors: Vec::new(), doc: galeed::json::canonical(&face).unwrap_or_default(), hash, reread: None, followed: Vec::new() });
        }
    }
    if let Signing::Succeed { form, .. } = &what {
        if let Some(face) = form.to.as_ref().and_then(|to| crate::moves::carry_resume(data, signer, to)) {
            return Ok(roster_outcome(SignedKind::Succeed, Ok(crate::roster::Sent { face, calls: None })));
        }
    }
    let key = crate::publish::key_for(data, signer, what.effect())?;
    let (what, begun) = begun(data, signer, what)?;
    let stopping = matches!(&what, Signing::DuesPublish { ask, .. } if ask.stop);
    let follows = follows_of(data, address, &what);
    let (thing, target) = (crate::align::Thing::pressed_by(what.name()).map(|(t, _)| t), if let Signing::Engage { form, .. } = &what { crate::panel::Target::of_form(form).key() } else { String::new() });
    let none: Vec<galeed::json::Value> = Vec::new();
    let mut out = match what {
        what if begun.as_ref().is_some_and(|b| b.had.is_some()) => {
            let id = begun.as_ref().and_then(|b| b.had.clone()).unwrap_or_default();
            let kind = match what {
                Signing::ReferralDeclare { .. } => SignedKind::ReferralDeclare,
                Signing::ReferralClient { .. } => SignedKind::ReferralClient,
                Signing::ReferralPublish { .. } => SignedKind::ReferralPublish,
                Signing::ReferralClientPublish { .. } => SignedKind::ReferralClientPublish,
                _ => SignedKind::DuesPublish,
            };
            referral_outcome(kind, crate::publish::referral::Sent { step: crate::publish::Step { ok: true, says: String::new(), entry_id: id }, facts: Vec::new() })
        }
        Signing::Annotate { note_md, subject } => {
            Outcome::Signed { what: SignedKind::Annotate, step: crate::publish::annotate(data, address, key, &note_md, subject), anchors: none, doc: Vec::new(), hash: String::new(), reread: None, followed: Vec::new() }
        }
        Signing::MintAmanah { wire, draft } => {
            Outcome::Signed { what: SignedKind::MintAmanah, step: crate::publish::mint_amanah(data, address, key, &draft, Some(&wire)), anchors: none, doc: Vec::new(), hash: String::new(), reread: None, followed: Vec::new() }
        }
        Signing::Anchor { wire, entry_id, from } => {
            let (step, anchors) = crate::publish::anchor_pressed(data, address, &key, &wire, &entry_id, true);
            Outcome::Signed { what: SignedKind::Anchor(from), step, anchors, doc: Vec::new(), hash: String::new(), reread: None, followed: Vec::new() }
        }
        Signing::Doc { wire, draft, card, entry_id, anchors } => match crate::publish::build_doc(data, signer, &draft, &card, &wire, &entry_id, anchors) {
            Ok((doc, hash)) => Outcome::Signed {
                what: SignedKind::Doc,
                step: crate::publish::Step { ok: true, says: String::new(), entry_id },
                anchors: none,
                doc,
                hash,
                reread: None,
                followed: Vec::new(),
            },
            Err(e) => Outcome::Signed {
                what: SignedKind::Doc,
                step: crate::publish::Step { ok: false, says: e, entry_id },
                anchors: none,
                doc: Vec::new(),
                hash: String::new(),
                reread: None,
                followed: Vec::new(),
            },
        },
        Signing::SetStatus { wire, open } => Outcome::Signed { what: SignedKind::SetStatus, step: crate::publish::set_status(data, signer, &wire, open), anchors: none, doc: Vec::new(), hash: String::new(), reread: None, followed: Vec::new() },
        Signing::Bridge { wire, amount, to, now } => {
            let back = crate::bridge::goes_back_from(wire.chain_id);
            let step = crate::bridge::send(data, signer, &wire, amount, to, now);
            let hash = if step.ok { step.says.clone() } else { String::new() };
            Outcome::Signed { what: if back { SignedKind::BridgeBack } else { SignedKind::Bridge }, step, anchors: none, doc: Vec::new(), hash, reread: None, followed: Vec::new() }
        }
        Signing::BridgeNext { id, now, .. } => {
            let step = crate::bridge::next(data, signer, &id, now);
            let hash = if step.ok { step.says.clone() } else { String::new() };
            Outcome::Signed { what: SignedKind::BridgeBack, step, anchors: none, doc: Vec::new(), hash, reread: None, followed: Vec::new() }
        }
        Signing::EthSend { wire, to, amount } => {
            let (step, before) = crate::ethsend::send(data, signer, &wire, &to, amount);
            let hash = if step.ok { step.says.clone() } else { String::new() };
            Outcome::Signed { what: SignedKind::EthSend, step, anchors: none, doc: crate::ethsend::earlier_face(before), hash, reread: None, followed: Vec::new() }
        }
        Signing::Resend { wire, tx, cap } => Outcome::Signed { what: SignedKind::Resend, step: crate::publish::resend(data, signer, &wire, &tx, cap), anchors: none, doc: Vec::new(), hash: String::new(), reread: None, followed: Vec::new() },
        Signing::ResignSeat { wire, contract, case_id, seat, leaving } => {
            let (minted, sent, state, warnings) = crate::publish::resign_on(data, signer, &crate::exit::of(&wire), &contract, &case_id, seat, &leaving);
            Outcome::Signed { what: SignedKind::ResignSeat, step: if minted.ok { sent } else { minted }, anchors: none, doc: if warnings.is_empty() { Vec::new() } else { said_list(&warnings) }, hash: state, reread: None, followed: Vec::new() }
        }
        Signing::AdvanceSeat { wire, contract, case_id, seat } => {
            let (step, state) = crate::publish::seat_call(data, signer, &crate::publish::Line::Wire(&wire), wire.chain_id, &contract, &case_id, seat, crate::publish::SeatCall::Advance);
            Outcome::Signed { what: SignedKind::AdvanceSeat, step, anchors: none, doc: Vec::new(), hash: state, reread: None, followed: Vec::new() }
        }
        Signing::SignNote { draft, issued } => {
            let home = crate::exit::home_wire(data, address, "");
            let w = home.as_ref().map(crate::exit::of).unwrap_or_else(|| crate::exit::nowhere());
            Outcome::Signed { what: SignedKind::SignNote, step: crate::publish::sign_note(data, signer, &draft, issued, &w), anchors: none, doc: Vec::new(), hash: String::new(), reread: None, followed: Vec::new() }
        }
        Signing::DispatchEntry { note_hash } => Outcome::Signed {
            what: SignedKind::DispatchEntry,
            step: crate::publish::mint_dispatch(data, signer, &note_hash),
            anchors: none,
            doc: Vec::new(),
            hash: String::new(),
            reread: None,
            followed: Vec::new(),
        },
        Signing::JoinGuild { wire, pointer, again } => {
            let (minted, anchored, doc) = crate::publish::join_guild_on(data, signer, &wire, &pointer);
            let doc = doc.and_then(|d| galeed::json::canonical(&d).ok()).unwrap_or_default();
            Outcome::Signed { what: SignedKind::JoinGuild(again), step: two_steps(minted, anchored), anchors: none, doc, hash: pointer, reread: None, followed: Vec::new() }
        }
        Signing::LeaveGuild { wire, pointer, note_md } => {
            let (minted, anchored) = crate::publish::leave_guild(data, signer, &wire, &pointer, &note_md);
            Outcome::Signed { what: SignedKind::LeaveGuild, step: two_steps(minted, anchored), anchors: none, doc: Vec::new(), hash: pointer, reread: None, followed: Vec::new() }
        }
        Signing::SetPayout { wire, contract, payout, holder } => {
            Outcome::Signed { what: SignedKind::SetPayout, step: crate::publish::account_call(data, signer, &crate::publish::Line::Wire(&wire), wire.chain_id, &contract, &payout, false, &holder), anchors: none, doc: Vec::new(), hash: String::new(), reread: None, followed: Vec::new() }
        }
        Signing::Withdraw { wire, contract, token, holder } => {
            let (step, went) = crate::publish::account_call_declared(data, signer, &crate::publish::Line::Wire(&wire), wire.chain_id, &contract, &token, true, &holder);
            let settled = if step.ok { crate::publish::settling::after_withdrawal(data, signer, &wire, &went.paid_to, &token) } else { None };
            let facts: Vec<(&str, galeed::json::Value)> = went.declared.map(|d| (galeed_cli::names::K_DECLARED, d)).into_iter().chain(went.paid.map(|p| (crate::publish::settling::K_PAID, p))).chain(settled.map(|f| (crate::publish::settling::K_SETTLED, f))).chain(went.earlier.then_some((galeed_cli::names::K_EARLIER, galeed::json::Value::Bool(true)))).collect();
            let doc = if facts.is_empty() { Vec::new() } else { galeed::json::canonical(&galeed_cli::cmd::obj(facts)).unwrap_or_default() };
            Outcome::Signed { what: SignedKind::Withdraw, step, anchors: none, doc, hash: String::new(), reread: None, followed: Vec::new() }
        }
        Signing::SplitRelease { wire, split, token } => {
            let got = crate::publish::settling::release(data, signer, &wire, &split, &token);
            let doc = galeed::json::canonical(&got.face).unwrap_or_default();
            Outcome::Signed { what: SignedKind::SplitRelease, step: got.step, anchors: none, doc, hash: split, reread: None, followed: Vec::new() }
        }
        Signing::ReferralDeclare { wire, ask } => referral_outcome(SignedKind::ReferralDeclare, crate::publish::referral::declare(data, signer, &wire, &ask)),
        Signing::ReferralClient { wire, ask } => referral_outcome(SignedKind::ReferralClient, crate::publish::referral::add_client(data, signer, &wire, &ask)),
        Signing::ReferralPublish { wire, ask } => referral_outcome(SignedKind::ReferralPublish, crate::publish::referral::guild_declare(data, address, &key, &wire, &ask)),
        Signing::ReferralClientPublish { wire, ask } => referral_outcome(SignedKind::ReferralClientPublish, crate::publish::referral::guild_add_client(data, address, &key, &wire, &ask)),
        Signing::DuesPublish { wire, ask } => referral_outcome(SignedKind::DuesPublish, crate::publish::referral::guild_dues_declare(data, address, &key, &wire, &ask)),
        Signing::RotateKey { wire, to, reason, statement, now, out, steps } => {
            let (minted, sent) = crate::publish::rotate_judge(data, signer, &to, &reason, &statement, &wire, now, Some(&steps));
            let mut step = rotate_step(&minted, sent.as_ref());
            if let Some(why) = out.as_deref().and_then(|p| crate::moves::leave_certificate(&wire, &galeed::hexform::encode(&key.address()), &to, sent.as_ref(), p).err()) {
                step = crate::publish::Step { ok: false, says: why, entry_id: step.entry_id };
            }
            let doc = sent.as_ref().and_then(|f| galeed::json::canonical(f).ok()).unwrap_or_default();
            let hash = sent.as_ref().and_then(|f| f.get(galeed_cli::names::RD_TO)).and_then(galeed::json::Value::as_str).map(str::to_string).or_else(|| to.address()).unwrap_or_default();
            Outcome::Signed { what: SignedKind::RotateKey, step, anchors: none, doc, hash, reread: None, followed: Vec::new() }
        }
        Signing::Accede { wire, holder } => {
            let face = crate::moves::accede(data, signer, &crate::publish::Line::Wire(&wire), wire.chain_id, &holder);
            let step = rotate_step(&crate::publish::Step::default(), Some(&face));
            Outcome::Signed { what: SignedKind::Accede, step, anchors: none, doc: galeed::json::canonical(&face).unwrap_or_default(), hash: holder, reread: None, followed: Vec::new() }
        }
        Signing::Request { wire, holder, out } => {
            let step = match crate::moves::request(data, signer, &crate::publish::Line::Wire(&wire), wire.chain_id, &holder, &out) {
                Ok(_) => crate::publish::Step { ok: true, says: out.display().to_string(), entry_id: String::new() },
                Err(why) => crate::publish::Step { ok: false, says: why, entry_id: String::new() },
            };
            Outcome::Signed { what: SignedKind::Request, step, anchors: none, doc: Vec::new(), hash: holder, reread: None, followed: Vec::new() }
        }
        Signing::ExitNote { body } => Outcome::Signed { what: SignedKind::ExitNote, step: crate::publish::mint_note(data, signer, body), anchors: none, doc: Vec::new(), hash: String::new(), reread: None, followed: Vec::new() },
        Signing::RuleSeat { wire, contract, case_id, seat, ruling } => {
            let (minted, sent, state, warnings) = crate::publish::rule_on(data, signer, &crate::exit::of(&wire), &contract, &case_id, seat, &ruling);
            Outcome::Signed { what: SignedKind::RuleSeat, step: if minted.ok { sent } else { minted }, anchors: none, doc: said_list(&warnings), hash: state, reread: None, followed: Vec::new() }
        }
        Signing::AcceptSeat { wire, contract, case_id, seat, auto } => {
            let (step, state) = crate::publish::seat_call(data, signer, &crate::publish::Line::Wire(&wire), wire.chain_id, &contract, &case_id, seat, if auto { crate::publish::SeatCall::Auto } else { crate::publish::SeatCall::Accept });
            Outcome::Signed { what: SignedKind::AcceptSeat, step, anchors: none, doc: Vec::new(), hash: state, reread: None, followed: Vec::new() }
        }
        Signing::RosterPublish { wire, doc, receipt, now, ask } => {
            let (got, built) = crate::roster::publish_seen(data, address, &key, &wire, &doc, &receipt, now, ask);
            let kept = got.as_ref().ok().filter(|sent| !crate::roster::proposed(sent)).map(|sent| crate::roster::Book::record_on_disk(data, address, &built, sent));
            let mut out = roster_outcome(SignedKind::RosterPublish, got);
            if let (Some(Err(e)), Outcome::Signed { step, hash, .. }) = (kept, &mut out) {
                if let Some(sent) = crate::roster::sent_of_line(hash) {
                    *hash = crate::roster::sent_line(&crate::roster::Sent { face: galeed_cli::cmd::with(sent.face, galeed::answer::REFUSED, galeed::json::Value::Str(e.clone())), calls: sent.calls });
                }
                step.says = e;
            }
            out
        }
        Signing::RosterStatus { wire, active, now, ask } => roster_outcome(SignedKind::RosterStatus, crate::roster::set_status(data, address, &key, &wire, active, ask, now)),
        Signing::OpenSealed { case_id, manifest, from } => {
            let got = crate::keybind::identities(data, signer).and_then(|ids| crate::verdict::open_sealed(data, signer.account(), &case_id, &manifest, &ids, from.as_deref()).map_err(str::to_string));
            let (step, doc) = match got {
                Ok(rows) => {
                    let all = rows.iter().all(|(_, r)| r.is_ok());
                    let listed = crate::verdict::committed_files(data, signer.account(), &case_id, &manifest);
                    let g = crate::governing::of_pack(data, signer.account(), &crate::governing::chain_seats(data, signer.key()), &case_id, &manifest);
                    let row = |n: &String, r: &Result<(), &'static str>| {
                        let mut m = vec![("name".to_string(), galeed::json::Value::Str(n.clone())), ("why".to_string(), r.err().map_or(galeed::json::Value::Null, |w| galeed::json::Value::Str(w.to_string())))];
                        let sha256 = listed.iter().find(|f| f.name == *n).and_then(|f| f.sha256.clone());
                        m.push((crate::governing::K_SHA256.to_string(), sha256.map_or(galeed::json::Value::Null, galeed::json::Value::Str)));
                        if let Some(seat) = crate::governing::seat_for(&g, &manifest, n) {
                            m.push((crate::governing::K_GOVERNING_SEAT.to_string(), galeed::json::Value::Int(seat)));
                        }
                        m.sort_by(|a, b| a.0.cmp(&b.0));
                        galeed::json::Value::Obj(m)
                    };
                    let v = galeed::json::Value::Arr(rows.iter().map(|(n, r)| row(n, r)).collect());
                    (crate::publish::Step { ok: all, says: if all { String::new() } else { crate::verdict::SEALED_UNDELIVERED.to_string() }, entry_id: String::new() }, galeed::json::canonical(&v).unwrap_or_default())
                }
                Err(why) => (crate::publish::Step { ok: false, says: why, entry_id: String::new() }, Vec::new()),
            };
            Outcome::Signed { what: SignedKind::OpenSealed, step, anchors: none, doc, hash: format!("{case_id}{}{manifest}", crate::verdict::PICK_JOIN), reread: None, followed: Vec::new() }
        }
        Signing::WriteSuccession { wire, to, reason, statement, now } => {
            let step = crate::publish::write_succession(data, signer, &to, &reason, &statement, &wire, now);
            Outcome::Signed { what: SignedKind::WriteSuccession, step, anchors: none, doc: Vec::new(), hash: to, reread: None, followed: Vec::new() }
        }
        Signing::Sweep { wire, from, to, pay_to, leave } => {
            let from = from.to_ascii_lowercase();
            if galeed::hexform::encode(&key.address()) != from {
                return Err(Refusal::named(crate::publish::R_DERIVE.to_string()));
            }
            let household = crate::account::root_of(data, &from);
            let line = crate::publish::Line::Wire(&wire);
            let got = if leave { crate::moves::sweep_leave(data, &household, &line, wire.chain_id, &from, &to) } else { crate::moves::sweep(data, &household, &line, wire.chain_id, &key, &to, &pay_to) };
            let (step, doc) = match got {
                Ok(s) => (crate::publish::Step { ok: true, says: String::new(), entry_id: String::new() }, galeed::json::canonical(&crate::moves::settled_on(&s, wire.chain_id)).unwrap_or_default()),
                Err(why) => (crate::publish::Step { ok: false, says: why, entry_id: String::new() }, Vec::new()),
            };
            Outcome::Signed { what: SignedKind::Sweep, step, anchors: none, doc, hash: from, reread: None, followed: Vec::new() }
        }
        Signing::ClearDelegation { wire } => Outcome::Signed { what: SignedKind::ClearDelegation, step: crate::publish::clear_delegation(data, signer, &wire), anchors: none, doc: Vec::new(), hash: String::new(), reread: None, followed: Vec::new() },
        Signing::RouterDeploy { wire, table } => Outcome::Signed { what: SignedKind::RouterDeploy, step: crate::publish::router_deploy(data, signer, &wire, &table), anchors: none, doc: Vec::new(), hash: String::new(), reread: None, followed: Vec::new() },
        Signing::BindKey { wire, now } => {
            let (minted, anchored) = crate::keybind::bind(data, signer, &wire, now);
            let hash = minted.entry_id.clone();
            Outcome::Signed { what: SignedKind::BindKey, step: two_steps(minted, anchored), anchors: none, doc: Vec::new(), hash, reread: None, followed: Vec::new() }
        }
        Signing::CovenantPublish { wire, draft, now, ask } => roster_outcome(SignedKind::CovenantPublish, crate::roster::covenant_publish(data, address, &key, &wire, &draft, now, ask)),
        Signing::CardPublish { wire, card, now, ask } => roster_outcome(SignedKind::CardPublish, crate::roster::card_publish(data, address, &key, &wire, &card, now, ask)),
        Signing::Succeed { wire, form, now, ask, steps } => {
            let step = |n: u8| if let Some(s) = &steps { s.at(n) };
            step(0);
            let got = crate::roster::on_chain(data, address, Some(&key))
                .and_then(|at| crate::roster::record_of(&wire, &at))
                .map_err(|e| crate::roster::refused(&e))
                .and_then(|logs| {
                    step(1);
                    crate::tenure::succeed(data, address, &key, &crate::publish::Line::Wire(&wire), wire.chain_id, &wire.registry, &logs, &form, now, ask)
                });
            let got = match (got, form.to.as_ref()) {
                (Ok(sent), Some(crate::moves::NewKey::Held(new))) if steps.is_some() && sent.face.get(crate::publish::K_AFTER).is_some() && crate::company::mode_read(data, address).ok().flatten().is_none() => {
                    match crate::publish::key_for(data, new, crate::publish::Effect::Write) {
                        Ok(nk) => crate::tenure::republish_after(data, address, &crate::roster::signed_from(&key), &nk, &wire, now, ask, &step),
                        Err(r) => Err(crate::roster::refused(&r.name())),
                    }
                    .map_or_else(|why| Ok(crate::tenure::left_after(sent.clone(), &why)), |()| Ok(sent.clone()))
                }
                (got, _) => got,
            };
            let got = match (form.out.as_deref(), form.to.as_ref()) {
                (Some(p), Some(new)) => {
                    let face = match &got {
                        Ok(sent) => sent.face.clone(),
                        Err(f) => f.clone(),
                    };
                    match crate::moves::leave_certificate(&wire, &galeed::hexform::encode(&key.address()), new, Some(&face), p) {
                        Ok(()) => got,
                        Err(why) => Err(galeed::answer::refused(&why, vec![])),
                    }
                }
                _ => got,
            };
            roster_outcome(SignedKind::Succeed, got)
        }
        Signing::Engage { wire, form, now, ask } => roster_outcome(SignedKind::Engage, crate::panel::engage_each(data, address, &key, &wire, &form, now, ask)),
        Signing::ComplaintAnchor { wire, id } => roster_outcome(SignedKind::ComplaintAnchor, crate::complaints::anchor(data, address, &key, &crate::publish::Line::Wire(&wire), wire.chain_id, &wire.registry, &id)),
        Signing::ReportSend { wire, file } => roster_outcome(SignedKind::ReportSend, crate::seatreport::send(data, address, &key, &crate::publish::Line::Wire(&wire), wire.chain_id, &wire.registry, &file)),
        Signing::CompanyExecute { wire, hash } => {
            let face = crate::company::execute(data, address, &key, &crate::publish::Line::Wire(&wire), wire.chain_id, &hash);
            if face.get(galeed_cli::names::K_OK) == Some(&galeed::json::Value::Bool(true)) {
                let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                let _ = crate::company::refresh(data, address, &crate::publish::Line::Wire(&wire), wire.chain_id, at);
            }
            roster_outcome(SignedKind::CompanyExecute, crate::roster::company_sent(face))
        }
        Signing::DocRepublish { wire } => {
            let step = crate::publish::republish_doc(data, signer, &wire);
            let hash = step.entry_id.clone();
            Outcome::Signed { what: SignedKind::DocRepublish, step, anchors: none, doc: Vec::new(), hash, reread: None, followed: Vec::new() }
        }
        Signing::Register { wire, doc } => {
            let step = crate::publish::register(data, address, &key, &wire, &doc);
            let hash = step.entry_id.clone();
            Outcome::Signed { what: SignedKind::Register, step, anchors: none, doc: Vec::new(), hash, reread: None, followed: Vec::new() }
        }
    };
    if let Outcome::Signed { step, followed, doc, .. } = &mut out {
        let mut got = crate::align::Followed::default();
        if let (true, Some(f)) = (step.ok, follows) {
            let id = step.entry_id.clone();
            got = f.run(data, signer, begun.as_ref().filter(|b| b.carried).map(|_| id.as_str()));
        }
        if let (true, Some(b)) = (step.ok, &begun) {
            if !b.carried {
                got.on.retain(|(_, c)| *c != crate::moves::Carried::Landed);
            }
            if stopping && b.had.is_some() && got.sent.is_empty() && got.on.iter().all(|(_, c)| *c == crate::moves::Carried::Landed) {
                *step = crate::publish::Step { ok: false, says: crate::publish::referral::no_dues(), entry_id: String::new() };
                got = crate::align::Followed::default();
            } else {
                *doc = crate::publish::referral::with_twins(doc, b, &step.entry_id, &got);
            }
        }
        *followed = got.on;
    }
    keep_owed(data, address, thing, &target, &out);
    Ok(out)
}

fn begun(data: &std::path::Path, signer: &crate::account::Signer, what: Signing) -> Result<(Signing, Option<crate::align::Begin>), Refusal> {
    use crate::publish::referral::Draft;
    let (wire, draft) = match &what {
        Signing::ReferralDeclare { wire, ask } | Signing::ReferralPublish { wire, ask } => (wire, Draft::Declaration((**ask).clone())),
        Signing::ReferralClient { wire, ask } | Signing::ReferralClientPublish { wire, ask } => (wire, Draft::Client(ask.clone())),
        Signing::DuesPublish { wire, ask } => (wire, Draft::Dues((**ask).clone())),
        _ => return Ok((what, None)),
    };
    let Some((_, role)) = crate::align::Thing::pressed_by(what.name()) else { return Ok((what, None)) };
    let seat = crate::align::Seat::of(data, signer.key(), role);
    let begun = crate::align::begin(&seat, wire.chain_id, &draft).map_err(Refusal::named)?;
    let Some(b) = &begun else { return Ok((what, None)) };
    let line = |w: &crate::publish::Wire| if w.chain_id == b.chain { Some(w.clone()) } else { seat.line(b.chain) };
    let moved = |w: &crate::publish::Wire, ask: &crate::publish::referral::ClientAsk| line(w).map(|wire| (wire, crate::publish::referral::ClientAsk { declaration: b.declaration.clone().unwrap_or_else(|| ask.declaration.clone()), ..ask.clone() }));
    let no_node = || Refusal::named(crate::endpoints::R_NO_NODES.to_string());
    let what = match &what {
        Signing::ReferralClient { wire, ask } => moved(wire, ask).map(|(wire, ask)| Signing::ReferralClient { wire, ask }).ok_or_else(no_node)?,
        Signing::ReferralClientPublish { wire, ask } => moved(wire, ask).map(|(wire, ask)| Signing::ReferralClientPublish { wire, ask }).ok_or_else(no_node)?,
        _ => what,
    };
    Ok((what, begun))
}

fn keep_owed(data: &std::path::Path, address: &str, thing: Option<crate::align::Thing>, target: &str, out: &Outcome) {
    use crate::align::Thing;
    let Outcome::Signed { what, step, doc, hash, followed, .. } = out else { return };
    if matches!(what, SignedKind::Register | SignedKind::DocRepublish) && step.ok {
        if let Some(first) = crate::endpoints::home_chains(data, address).and_then(|s| s.first().copied()) {
            let _ = crate::owed::settle(data, address, Thing::Doc.word(), "", &[(first, None)]);
        }
    }
    if let Some(thing) = thing.filter(|_| !followed.is_empty()) {
        let of = if thing == Thing::Amanah { step.entry_id.as_str() } else { "" };
        crate::owed::followed(data, address, thing, of, followed);
    }
    if matches!(what, SignedKind::JoinGuild(_)) && !doc.is_empty() {
        let set = crate::endpoints::home_chains(data, address).unwrap_or_default();
        let (owed, why) = crate::publish::join_doc_owed(doc).unwrap_or_default();
        let got: Vec<(u64, Option<String>)> = set.iter().map(|c| (*c, owed.contains(c).then(|| why.clone()))).collect();
        let _ = crate::owed::settle(data, address, Thing::Doc.word(), "", &got);
    }
    if *what == SignedKind::Engage && step.ok {
        let rows = crate::roster::sent_of_line(hash).map(|s| crate::panel::chain_states(&s.face)).unwrap_or_default();
        let _ = crate::owed::settle(data, address, crate::owed::ENGAGE, target, &rows);
    }
}

struct Follow(crate::roles::Role, crate::align::Thing, Option<u64>);

impl Follow {
    fn run(self, data: &std::path::Path, signer: &crate::account::Signer, pressed: Option<&str>) -> crate::align::Followed {
        let clock = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        crate::align::follow(data, signer, self.0, self.1, self.2.unwrap_or_else(clock), pressed)
    }
}

fn follows_of(data: &std::path::Path, address: &str, what: &Signing) -> Option<Follow> {
    let first = crate::endpoints::home_chains(data, address).filter(|set| set.len() > 1).and_then(|set| set.first().copied())?;
    let (thing, role) = crate::align::Thing::pressed_by(what.name())?;
    let (wire, now) = match what {
        Signing::Anchor { from: AnchorFor::Dispatch, .. } => return None,
        Signing::Anchor { wire, .. } | Signing::JoinGuild { wire, .. } | Signing::Register { wire, .. } | Signing::DocRepublish { wire } | Signing::SetStatus { wire, .. } | Signing::ReferralDeclare { wire, .. } | Signing::ReferralClient { wire, .. } | Signing::ReferralPublish { wire, .. } | Signing::ReferralClientPublish { wire, .. } | Signing::DuesPublish { wire, .. } => (wire, None),
        Signing::RosterStatus { wire, now, .. } | Signing::CardPublish { wire, now, .. } | Signing::RosterPublish { wire, now, .. } | Signing::CovenantPublish { wire, now, .. } => (wire, Some(*now)),
        _ => return None,
    };
    if wire.chain_id != first {
        return None;
    }
    match what {
        Signing::ReferralPublish { ask, .. } if !crate::align::carried_on(ask.replaces.as_deref()) => None,
        _ => Some(Follow(role, thing, now)),
    }
}

pub fn two_steps(minted: crate::publish::Step, anchored: crate::publish::Step) -> crate::publish::Step {
    if !minted.ok {
        return minted;
    }
    crate::publish::Step { ok: anchored.ok, says: anchored.says, entry_id: minted.entry_id }
}


#[cfg(test)]
mod two_step_tests {
    use crate::publish::Step;

    #[test]
    fn a_mint_whose_anchor_did_not_go_is_not_done() {
        let step = |ok: bool, says: &str, id: &str| Step { ok, says: says.into(), entry_id: id.into() };
        assert_eq!(super::two_steps(step(true, "", "0xe"), step(false, "unreachable", "")), step(false, "unreachable", "0xe"));
        assert_eq!(super::two_steps(step(true, "", "0xe"), step(true, "0xtx", "")), step(true, "0xtx", "0xe"));
        assert_eq!(super::two_steps(step(false, "key-locked", ""), step(true, "0xtx", "")), step(false, "key-locked", ""));
    }
}

fn referral_outcome(what: SignedKind, sent: crate::publish::referral::Sent) -> Outcome {
    let doc = galeed::json::canonical(&galeed::json::Value::Obj(sent.facts.into_iter().map(|(k, v)| (k.to_string(), v)).collect())).unwrap_or_default();
    let hash = sent.step.entry_id.clone();
    Outcome::Signed { what, step: sent.step, anchors: Vec::new(), doc, hash, reread: None, followed: Vec::new() }
}

fn roster_outcome(what: SignedKind, got: Result<crate::roster::Sent, galeed::json::Value>) -> Outcome {
    match got {
        Ok(sent) => Outcome::Signed { what, step: crate::publish::Step { ok: true, says: String::new(), entry_id: String::new() }, anchors: Vec::new(), doc: Vec::new(), hash: crate::roster::sent_line(&sent), reread: None, followed: Vec::new() },
        Err(face) => Outcome::Signed {
            what,
            step: crate::publish::Step { ok: false, says: crate::roster::reason_of(&face), entry_id: String::new() },
            anchors: Vec::new(),
            doc: Vec::new(),
            hash: galeed::json::canonical_text(&face),
            reread: None,
            followed: Vec::new(),
        },
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_key_change_stopped_for_a_fee_names_the_key_the_amount_and_the_network_at_every_seat() {
        let _turn = crate::desk_port::bench::turn();
        use galeed::json::Value;
        use galeed_cli::names as n;
        let new = "0x00000000000000000000000000000000000000b2";
        let text = |x: &str| Value::Str(x.to_string());
        let short = galeed_cli::cmd::refused(galeed_cli::codes::Reason::Funds, vec![(n::K_HAVE, text("5")), (n::K_NEED, text("2000000000000000")), (n::K_FUND_TO, text("2400000000000000")), (n::K_CHAIN, Value::Int(1))]);
        let face = galeed_cli::cmd::obj(vec![(n::K_ACCEDE, short), (n::K_DECLARE, galeed_cli::cmd::obj(vec![(n::K_OK, Value::Bool(true))])), (n::K_HOLDER, text("0xa1")), (n::K_LANDED, Value::Bool(false)), (n::K_OK, Value::Bool(false)), (n::RD_TO, text(new))]);
        crate::lang::set(crate::lang::Lang::Zh);
        let judge = super::rotate_step(&crate::publish::Step::default(), Some(&face)).says;
        for says in [judge, crate::roster::reason_of(&face)] {
            let (sentence, words) = crate::deskcore::refusal_parts(&crate::actions::Refusal::named(says.clone()));
            let words = words.unwrap_or_default();
            assert!(words.contains(new) && words.contains("0.002") && words.contains("0.0024 ETH"), "victim: one who is not told which key to fund: {says} -> {sentence} {words}");
            assert!(!sentence.contains("没签没发"), "the declaration before it was sent: {sentence}");
        }
    }

    #[test]
    fn the_status_word_is_the_key_that_started_that_form_of_the_job() {
        use crate::lang::Key;
        let wire = || crate::endpoints::line(std::path::Path::new("/nonexistent-galeed"), "0x0000000000000000000000000000000000000001", 1, "0x0000000000000000000000000000000000000002");
        let decl = |r: Option<&str>| Signing::ReferralPublish { wire: wire(), ask: Box::new(crate::publish::referral::DeclarationAsk { replaces: r.map(str::to_string), ..Default::default() }) };
        assert_eq!(decl(None).word(), Key::RefPublish);
        assert_eq!(decl(Some("0xab")).word(), Key::RefReplace);
        let dues = |stop: bool| Signing::DuesPublish { wire: wire(), ask: Box::new(crate::publish::referral::DuesAsk { stop, ..Default::default() }) };
        assert_eq!((dues(false).word(), dues(true).word()), (Key::RefPublish, Key::DuesStop));
        let served = |change: crate::served::Change| DeskJob::ServicePublish { wire: wire(), change, at: 0 };
        assert_eq!(served(crate::served::Change::Accept("0x01".into())).word(), Key::DeskSubsAccept);
        assert_eq!(served(crate::served::Change::Remove("0x01".into())).word(), Key::KitRemove);
        assert_eq!(served(crate::served::Change::Again).word(), Key::DeskSubsMigratedGo);
    }

    #[test]
    fn a_declaration_that_replaces_another_is_not_sent_on_to_the_other_chains() {
        let (_turn, data, me) = crate::desk_port::bench::vault(&[0x7bu8; 16], "judge");
        let home = crate::endpoints::family_home(&data, &me).expect("the seat's home");
        let mut s = crate::settings::Settings::read(&home).ok().expect("its settings");
        let first = galeed_cli::chain::first().id;
        s.put_chain(galeed_seal::ground::Chain::new(galeed_cli::names::OP_MAINNET, galeed_seal::ground::Standing::Earlier, galeed_cli::chain::registry_bytes(), 0));
        s.write(&home).ok().expect("an added chain");
        assert_eq!(crate::endpoints::home_chains(&data, &me).map(|c| c.len()), Some(2), "a home on two chains");
        let wire = crate::endpoints::line(&data, &me, first, &galeed::hexform::encode(&galeed_cli::chain::registry_bytes()));
        let ask = |r: Option<&str>| Signing::ReferralPublish { wire: wire.clone(), ask: Box::new(crate::publish::referral::DeclarationAsk { replaces: r.map(str::to_string), ..Default::default() }) };
        assert!(matches!(super::follows_of(&data, &me, &ask(None)), Some(super::Follow(crate::roles::Role::Guild, crate::align::Thing::Referral, None))), "a fresh declaration follows to every chain");
        assert!(super::follows_of(&data, &me, &ask(Some("0xab"))).is_none(), "a replacement stays where the declaration it replaces is");
        assert!(matches!(super::follows_of(&data, &me, &ask(Some("  "))), Some(super::Follow(..))), "a blank replaces is none");
        assert!(crate::align::carried_on(None) && !crate::align::carried_on(Some("0xab")), "one judgment for the follow and for the alignment");
    }

    #[test]
    fn every_thing_the_alignment_sends_has_its_follow_from_the_first_chain() {
        use crate::align::{Along, Thing};
        let (_turn, data, me) = crate::desk_port::bench::vault(&[0x7cu8; 16], "judge");
        let home = crate::endpoints::family_home(&data, &me).expect("the seat's home");
        let mut s = crate::settings::Settings::read(&home).ok().expect("its settings");
        let first = galeed_cli::chain::first().id;
        s.put_chain(galeed_seal::ground::Chain::new(galeed_cli::names::OP_MAINNET, galeed_seal::ground::Standing::Earlier, galeed_cli::chain::registry_bytes(), 0));
        s.write(&home).ok().expect("an added chain");
        let on = |chain: u64| crate::endpoints::line(&data, &me, chain, &galeed::hexform::encode(&galeed_cli::chain::registry_bytes()));
        let ask = crate::company::Ask::Export;
        let pressed = |name: &str, chain: u64| -> Signing {
            let wire = on(chain);
            match name {
                "Anchor" => Signing::Anchor { wire, entry_id: "0xe1".into(), from: AnchorFor::Studio },
                "JoinGuild" => Signing::JoinGuild { wire, pointer: String::new(), again: false },
                "Register" => Signing::Register { wire, doc: vec![1] },
                "DocRepublish" => Signing::DocRepublish { wire },
                "SetStatus" => Signing::SetStatus { wire, open: true },
                "RosterStatus" => Signing::RosterStatus { wire, active: true, now: 7, ask },
                "CardPublish" => Signing::CardPublish { wire, card: Box::default(), now: 7, ask },
                "RosterPublish" => Signing::RosterPublish { wire, doc: galeed::json::Value::Null, receipt: galeed::json::Value::Null, now: 7, ask },
                "CovenantPublish" => Signing::CovenantPublish { wire, draft: Box::new(crate::roster::Draft::default()), now: 7, ask },
                "ReferralDeclare" => Signing::ReferralDeclare { wire, ask: Box::default() },
                "ReferralClient" => Signing::ReferralClient { wire, ask: Default::default() },
                "ReferralPublish" => Signing::ReferralPublish { wire, ask: Box::default() },
                "ReferralClientPublish" => Signing::ReferralClientPublish { wire, ask: Default::default() },
                "DuesPublish" => Signing::DuesPublish { wire, ask: Box::default() },
                other => panic!("Signing::{other} is named as a press of a thing the alignment sends, and this table has no form of it"),
            }
        };
        for t in Thing::ALL {
            match t.along() {
                Along::Press(by) => {
                    for (name, role) in by {
                        assert!(Signing::NAMES.contains(name), "{t:?} names Signing::{name}");
                        match super::follows_of(&data, &me, &pressed(name, first)) {
                            Some(super::Follow(r, x, _)) => assert_eq!((r, x), (*role, t), "Signing::{name}"),
                            None => panic!("Signing::{name} on the first chain does not follow {t:?} to the added chain"),
                        }
                        assert!(super::follows_of(&data, &me, &pressed(name, galeed_cli::names::OP_MAINNET)).is_none(), "Signing::{name} on an added chain stays there");
                    }
                }
                Along::Carry | Along::Service | Along::ByHand => {}
                Along::Unsent => assert!(!t.sends()),
            }
        }
        assert!(super::follows_of(&data, &me, &Signing::Anchor { wire: on(first), entry_id: "0xe1".into(), from: AnchorFor::Dispatch }).is_none(), "a dispatch anchor is not a version");
    }

    #[test]
    fn a_refusal_is_said_by_its_name_whoever_answered_it() {
        use galeed::json::Value;
        let face = |k: &str, v: &str| Value::Obj(vec![("ok".to_string(), Value::Bool(false)), (k.to_string(), Value::Str(v.to_string()))]);
        assert_eq!(refusal_word(&face("refused", "subscription-list-unread")), "subscription-list-unread");
        let role = galeed_cli::codes::Reason::ServiceReadback;
        assert_eq!(refusal_word(&face("reason", role.as_str())), role.word());
        assert_eq!(refusal_word(&Value::Obj(vec![("ok".to_string(), Value::Bool(false))])), "other");
    }
    use super::*;

    fn read_out() -> Outcome {
        Outcome::Read(Readout::Profiles { guild: String::new(), profiles: Default::default() })
    }

    fn door_job() -> Job {
        Job::Read(Reading::Door(Box::default()))
    }

    #[test]
    fn the_pass_check_keeps_no_record() {
        assert!(door_job().keeper().is_none());
    }

    #[test]
    fn the_outcome_is_exactly_three_ways() {
        let classify = |d: &Done| match d {
            Done::Ok(_) => "ok",
            Done::Refused(_) => "refused",
            Done::Broke(_) => "broke",
        };
        assert_eq!(classify(&Done::Ok(read_out())), "ok");
        assert_eq!(classify(&Done::Refused(Refusal::Recovery)), "refused");
        assert_eq!(classify(&Done::Broke("x".into())), "broke");
    }

    fn flying(w: &mut Worker, kind: crate::desk_task::Kind, hand: Option<crate::desk_task::Joined<()>>) -> u64 {
        w.serial += 1;
        w.flying.push(Flying { serial: w.serial, kind, key: None, gate: false, reading: false, told: None, hand });
        w.serial
    }

    #[test]
    fn single_flight_is_per_kind_and_the_signing_lane_holds_one() {
        use crate::desk_task::Kind;
        let ctx = NoWindow;
        let mut w = Worker::default();
        flying(&mut w, Kind::LongRead, None);
        assert!(!w.start(&ctx, door_job()));
        assert!(w.busy(), "手上那一件还算忙着");
        assert!(matches!(w.take(), Some(Done::Refused(Refusal::Busy))), "弹回的那一件照样有一句");
        let mut w = Worker::default();
        flying(&mut w, Kind::Signed, None);
        assert!(!w.free_for(Kind::Desk), "签名道同时只一件");
        assert!(w.free_for(Kind::LongRead) && w.free_for(Kind::Audit), "异类并行");
    }

    #[test]
    fn a_thread_that_cannot_start_lands_by_name_and_a_panic_lands_in_its_own_words() {
        let ctx = NoWindow;
        let mut w = Worker::default();
        crate::desk_task::pretend_thread_fails(true);
        let started = w.start(&ctx, door_job());
        crate::desk_task::pretend_thread_fails(false);
        assert!(!started && !w.busy());
        assert!(matches!(w.take(), Some(Done::Broke(_))), "系统不给线程:具名落地,不崩");
        let mut w = Worker::default();
        flying(&mut w, crate::desk_task::Kind::LongRead, crate::desk_task::start_named("test", || ()).ok());
        let mut said = None;
        for _ in 0..500 {
            if let Some(d) = w.take() {
                said = Some(d);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(matches!(said, Some(Done::Broke(_))) && !w.busy(), "线程没说完就没了,要当场答「坏了」");
        let mut w = Worker::default();
        let tx = w.tx.clone();
        let serial = w.serial + 1;
        flying(&mut w, crate::desk_task::Kind::LongRead, crate::desk_task::start_named("test", move || {
            let _ = tx.send((serial, Done::Ok(read_out())));
        }).ok());
        let mut said = None;
        for _ in 0..500 {
            if let Some(d) = w.take() {
                said = Some(d);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(matches!(said, Some(Done::Ok(Outcome::Read(_)))) && !w.busy(), "有话即照说");
    }

    #[test]
    fn quitting_waits_for_a_write_and_not_for_a_read() {
        let mut w = Worker::default();
        let wrote = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let w2 = wrote.clone();
        flying(&mut w, crate::desk_task::Kind::Signed, crate::desk_task::start_named("test", move || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            w2.store(true, std::sync::atomic::Ordering::SeqCst);
        }).ok());
        flying(&mut w, crate::desk_task::Kind::LongRead, crate::desk_task::start_named("test", || std::thread::sleep(std::time::Duration::from_secs(20))).ok());
        let at = std::time::Instant::now();
        let r = w.shutdown(crate::desk_task::quit_deadline());
        assert!(wrote.load(std::sync::atomic::Ordering::SeqCst), "在飞的写被等到");
        assert!(at.elapsed() < std::time::Duration::from_secs(10), "在飞的读不被等");
        assert_eq!((r.waited, r.not_waited, r.joined), (vec![crate::desk_task::Kind::Signed], vec![crate::desk_task::Kind::LongRead], 1));
    }
    #[test]
    fn quitting_the_reader_waits_for_a_reading_that_writes_and_not_for_one_that_only_reads() {
        use crate::desk_task::{Kind, Read};
        let mut r = Reader::default();
        let wrote = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let w2 = wrote.clone();
        assert!(r.spawn(None, Read::ArchiveExport, true, true, move || -> Apply {
            std::thread::sleep(std::time::Duration::from_millis(200));
            w2.store(true, std::sync::atomic::Ordering::SeqCst);
            Box::new(|_: &mut crate::state::Shell| {})
        }));
        assert!(r.spawn(None, Read::Wallet, false, true, || -> Apply {
            std::thread::sleep(std::time::Duration::from_secs(20));
            Box::new(|_: &mut crate::state::Shell| {})
        }));
        let at = std::time::Instant::now();
        let got = r.shutdown(crate::desk_task::quit_deadline());
        assert!(wrote.load(std::sync::atomic::Ordering::SeqCst), "在飞的写盘读被等到");
        assert!(at.elapsed() < std::time::Duration::from_secs(10), "在飞的只读不被等");
        assert_eq!((got.waited, got.not_waited, got.joined), (vec![Kind::Read(Read::ArchiveExport)], vec![Kind::Read(Read::Wallet)], 1));
    }

    #[test]
    fn what_is_said_to_be_under_way_was_pressed_for_and_leaves_however_it_ends() {
        use crate::desk_task::Read;
        let nothing = || -> Apply { Box::new(|_: &mut crate::state::Shell| {}) };
        let out = |r: &mut Reader| {
            let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
            while r.busy() && std::time::Instant::now() < until {
                let _ = r.drain();
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            assert!(!r.busy() && r.told().is_empty(), "{:?}", r.told());
        };
        for key in Read::ALL {
            let mut r = Reader::default();
            let (go, wait) = std::sync::mpsc::channel::<()>();
            assert!(r.spawn(None, key, false, false, move || { let _ = wait.recv(); nothing() }));
            assert!(r.running(key) && r.told().is_empty(), "victim: one who waits for {key:?} to end, which the program does of itself every minute");
            go.send(()).expect("held");
            out(&mut r);
        }
        let key = Read::ArchiveExport;
        let held = |r: &mut Reader, then: Box<dyn FnOnce() -> Apply + Send>| {
            let (go, wait) = std::sync::mpsc::channel::<()>();
            assert!(r.spawn(None, key, true, false, move || { let _ = wait.recv(); then() }));
            assert_eq!(r.told(), [key.word()]);
            go
        };
        let ends: [(&str, Box<dyn FnOnce() -> Apply + Send>); 3] = [
            ("done", Box::new(nothing)),
            ("refused", Box::new(|| Box::new(|s: &mut crate::state::Shell| s.fail(crate::actions::Refusal::Busy)))),
            ("broken", Box::new(|| panic!("a reading that breaks"))),
        ];
        for (_, then) in ends {
            let mut r = Reader::default();
            held(&mut r, then).send(()).expect("held");
            out(&mut r);
        }
        let mut r = Reader::default();
        let over = held(&mut r, Box::new(nothing));
        assert!(r.spawn(None, key, true, true, nothing));
        assert_eq!(r.told(), [key.word()], "one that takes its place is said once");
        out(&mut r);
        drop(over);
        let left = held(&mut r, Box::new(nothing));
        drop(left);
        r.shutdown(crate::desk_task::quit_deadline());
        assert!(r.told().is_empty());
        crate::desk_task::pretend_thread_fails(true);
        let started = r.spawn(None, key, true, false, nothing);
        crate::desk_task::pretend_thread_fails(false);
        assert!(!started && r.told().is_empty());
    }

    #[test]
    fn a_reading_whose_thread_cannot_start_is_not_left_running() {
        let mut r = Reader::default();
        crate::desk_task::pretend_thread_fails(true);
        let started = r.spawn(None, crate::desk_task::Read::Stuck, false, true, || -> Apply { Box::new(|_: &mut crate::state::Shell| {}) });
        crate::desk_task::pretend_thread_fails(false);
        assert!(!started, "起不了线程答「没起」");
        assert!(!r.running(crate::desk_task::Read::Stuck) && !r.busy(), "不留一件永远在跑的读");
    }

    #[test]
    fn a_fresh_worker_is_idle_and_answers_nothing() {
        let mut w = Worker::default();
        assert!(!w.busy());
        assert!(w.take().is_none(), "没交活就没有结局");
    }

    #[test]
    fn a_job_runs_off_the_ui_thread_and_lands_in_the_channel() {
        let ctx = NoWindow;
        let mut w = Worker::default();
        assert!(w.start(&ctx, door_job()));
        let mut said = None;
        for _ in 0..5_000 {
            if let Some(d) = w.take() {
                said = Some(d);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(matches!(said, Some(Done::Ok(Outcome::Read(Readout::Door(_))))), "后台那一件做完落进通道");
    }
}

#[derive(Clone, Debug, Default)]
pub struct Legs(std::sync::Arc<std::sync::Mutex<Vec<(crate::align::Leg, crate::align::LegState)>>>);

impl Legs {
    pub fn put(&self, legs: &[(crate::align::Leg, crate::align::LegState)]) {
        if let Ok(mut held) = self.0.lock() {
            *held = legs.to_vec();
        }
    }

    pub fn read(&self) -> Vec<(crate::align::Leg, crate::align::LegState)> {
        self.0.lock().map(|l| l.clone()).unwrap_or_default()
    }
}

impl PartialEq for Legs {
    fn eq(&self, other: &Legs) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Legs {}

#[derive(Clone, Debug, Default)]
pub struct Steps(std::sync::Arc<(std::sync::atomic::AtomicU8, std::sync::Mutex<Option<crate::moves::Ended>>)>);

impl Steps {
    pub fn at(&self, step: u8) {
        self.0 .0.store(step, std::sync::atomic::Ordering::Relaxed);
    }
    pub fn now(&self) -> u8 {
        self.0 .0.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn end(&self, how: crate::moves::Ended) {
        *self.0 .1.lock().unwrap_or_else(|e| e.into_inner()) = Some(how);
    }

    pub fn ended(&self) -> Option<crate::moves::Ended> {
        self.0 .1.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

pub struct Reread {
    pub account: String,
    pub key: String,
    pub ledger: std::sync::Mutex<Option<(crate::ledger::Read, Option<crate::precedent::Index>)>>,
    pub books: std::sync::Mutex<Option<crate::verifier_books::Fetched>>,
}

impl Reread {
    fn ledger(data: &std::path::Path, account: &str) -> Reread {
        let read = (crate::ledger::read(data, account), crate::precedent::read(data, account));
        Reread { account: account.to_string(), key: String::new(), ledger: std::sync::Mutex::new(Some(read)), books: std::sync::Mutex::new(None) }
    }

    fn books(data: &std::path::Path, account: &str, key: &str, books: &[crate::verifier_books::Book]) -> Reread {
        let fetched = crate::verifier_books::Desk::fetch(data, account, books);
        Reread { account: account.to_string(), key: key.to_ascii_lowercase(), ledger: std::sync::Mutex::new(None), books: std::sync::Mutex::new(Some(fetched)) }
    }
}

impl std::fmt::Debug for Reread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reread").field("account", &self.account).field("key", &self.key).finish_non_exhaustive()
    }
}

#[cfg(test)]
mod said_words {
    use crate::lang::Key;

    fn both(k: Key) -> (&'static str, &'static str) {
        crate::lang::TABLE.iter().find(|(x, _, _)| *x == k).map(|(_, zh, en)| (*zh, *en)).unwrap_or_else(|| panic!("{k:?} is in the table"))
    }

    fn compound(name: &str) -> bool {
        name.chars().skip(1).any(char::is_uppercase)
    }

    #[test]
    fn every_closed_job_and_read_says_itself_in_both_languages_and_never_by_its_inner_name() {
        let mut words: Vec<(String, Vec<String>, Key)> = Vec::new();
        let inner = |n: &str, kind: crate::desk_task::Kind| {
            let mut v = vec![kind.as_str()];
            if compound(n) {
                v.push(n.to_string());
            }
            v
        };
        for n in super::Signing::NAMES {
            words.push((format!("Signing::{n}"), inner(n, crate::desk_task::Kind::Signed), super::Signing::word_named(n).unwrap_or_else(|| panic!("Signing::{n} has a word"))));
        }
        for (n, k) in [("Anchor", Key::DispatchGoAnchor), ("SetStatus", Key::StatusReopen), ("RosterStatus", Key::RosterResume), ("Sweep", Key::SweepLeave)] {
            words.push((format!("Signing::{n} (the other key)"), inner(n, crate::desk_task::Kind::Signed), k));
        }
        for n in super::DeskJob::NAMES {
            words.push((format!("DeskJob::{n}"), inner(n, crate::desk_task::Kind::Desk), super::DeskJob::word_named(n).unwrap_or_else(|| panic!("DeskJob::{n} has a word"))));
        }
        for n in super::Reading::NAMES {
            words.push((format!("Reading::{n}"), inner(n, crate::desk_task::Kind::LongRead), super::Reading::word_named(n).unwrap_or_else(|| panic!("Reading::{n} has a word"))));
        }
        for r in crate::desk_task::Read::ALL {
            let n = format!("{r:?}");
            let mut names = inner(&n, crate::desk_task::Kind::Read(r));
            names.push(r.as_str().to_string());
            words.push((format!("Read::{n}"), names, r.word()));
        }
        for (what, names, k) in &words {
            let (zh, en) = both(*k);
            for (lang, said) in [("zh", zh), ("en", en)] {
                assert!(!said.trim().is_empty(), "{what}: a word in {lang}");
                assert!(!said.contains('{'), "{what}: a whole word in {lang}, no blank to fill: {said}");
                for name in names {
                    assert!(!said.contains(name.as_str()), "{what}: said by what it does, not by its inner name `{name}`: {said}");
                }
            }
        }
    }
}
