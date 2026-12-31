use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum Read {
    DutyUncommitted,
    DutyChainTime,
    DutyProfiles,
    DutySubscriptions,
    DutyServed,
    EngagedCheck,
    Wallet,
    RosterHistory,
    CaseChain,
    Stuck,
    RosterEstimate,
    EngageEstimate,
    LedgerBare,
    Submissions,
    CommittedAll,
    Successions,
    SweepFigures,
    SignFigures,
    MovedOn,
    Admission,
    SubsChain,
    ComplaintSix,
    ComplaintCompare,
    Guild,
    GuildFigures,
    GuildDraw,
    NewCases,
    GuildCase,
    QuoteType,
    VenueCode,
    NoteExport,
    AuditInput,
    VerdictExport,
    KitFetch,
    ArchiveAudit,
    ReportPair,
    RefusalPair,
    InboxScan,
    ReferralList,
    PayoutCases,
    PayoutVerify,
    PayoutCode,
    ReferralEstimate,
    SplitEstimate,
    SplitStandard,
    WalletGoes,
    Outcome,
    PanelPaper,
    PackArrival,
    PanelPool,
    PanelLanded,
    NetCheck,
    TokenAdd,
    TokenFill,
    ArchiveRestore,
    ArchiveExport,
    HandOver,
    CompanySave,
    CompanyProgress,
    NotifySend,
    SilenceDeliver,
    DeskSubsChain,
    DeskTracksCheck,
    DispatchPointer,
    DispatchServing,
    ExitRetrieve,
    RegistrySave,
    RosterMembers,
    NameCard,
    GuildCard,
    CardLookup,
    GuildFollow,
    SeatStatus,
    KitsKeep,
    DropKind,
    Watch,
    Ledger,
    VerifierBooks,
    RosterBook,
    ChainAlign,
    CarryPlan,
    WalletGas,
    CarryNeed,
    DraftCarry,
    TokenList,
    Bridge,
    BridgeTrial,
    EthSendTrial,
    RotateCost,
    CasePost,
    CasePostSend,
}

impl Read {
    pub const ALL: [Read; 91] = [
        Read::DutyUncommitted,
        Read::DutyChainTime,
        Read::DutyProfiles,
        Read::DutySubscriptions,
        Read::DutyServed,
        Read::EngagedCheck,
        Read::Wallet,
        Read::RosterHistory,
        Read::CaseChain,
        Read::Stuck,
        Read::RosterEstimate,
        Read::EngageEstimate,
        Read::LedgerBare,
        Read::Submissions,
        Read::CommittedAll,
        Read::Successions,
        Read::SweepFigures,
        Read::SignFigures,
        Read::MovedOn,
        Read::Admission,
        Read::SubsChain,
        Read::ComplaintSix,
        Read::ComplaintCompare,
        Read::Guild,
        Read::GuildFigures,
        Read::GuildDraw,
        Read::NewCases,
        Read::GuildCase,
        Read::QuoteType,
        Read::VenueCode,
        Read::NoteExport,
        Read::AuditInput,
        Read::VerdictExport,
        Read::KitFetch,
        Read::ArchiveAudit,
        Read::ReportPair,
        Read::RefusalPair,
        Read::InboxScan,
        Read::ReferralList,
        Read::PayoutCases,
        Read::PayoutVerify,
        Read::PayoutCode,
        Read::ReferralEstimate,
        Read::SplitEstimate,
        Read::SplitStandard,
        Read::WalletGoes,
        Read::Outcome,
        Read::PanelPaper,
        Read::PackArrival,
        Read::PanelPool,
        Read::PanelLanded,
        Read::NetCheck,
        Read::TokenAdd,
        Read::TokenFill,
        Read::ArchiveRestore,
        Read::ArchiveExport,
        Read::HandOver,
        Read::CompanySave,
        Read::CompanyProgress,
        Read::NotifySend,
        Read::SilenceDeliver,
        Read::DeskSubsChain,
        Read::DeskTracksCheck,
        Read::DispatchPointer,
        Read::DispatchServing,
        Read::ExitRetrieve,
        Read::RegistrySave,
        Read::RosterMembers,
        Read::NameCard,
        Read::GuildCard,
        Read::CardLookup,
        Read::GuildFollow,
        Read::SeatStatus,
        Read::KitsKeep,
        Read::DropKind,
        Read::Watch,
        Read::Ledger,
        Read::VerifierBooks,
        Read::RosterBook,
        Read::ChainAlign,
        Read::CarryPlan,
        Read::WalletGas,
        Read::CarryNeed,
        Read::DraftCarry,
        Read::TokenList,
        Read::Bridge,
        Read::BridgeTrial,
        Read::EthSendTrial,
        Read::RotateCost,
        Read::CasePost,
        Read::CasePostSend,
    ];

    pub fn starts_now(self, pressed: bool, guild: bool, auto: impl FnOnce() -> bool) -> bool {
        pressed || !guild || !self.reads_members_whole() || auto()
    }

    pub fn asks_nodes(self) -> bool {
        self != Read::Watch
    }

    pub fn reads_members_whole(self) -> bool {
        match self {
            Read::DutyUncommitted => false,
            Read::DutyChainTime => false,
            Read::DutyProfiles => false,
            Read::DutySubscriptions => false,
            Read::DutyServed => false,
            Read::EngagedCheck => false,
            Read::Wallet => false,
            Read::RosterHistory => false,
            Read::CaseChain => false,
            Read::Stuck => false,
            Read::RosterEstimate => false,
            Read::EngageEstimate => false,
            Read::LedgerBare => false,
            Read::Submissions => false,
            Read::CommittedAll => false,
            Read::Successions => false,
            Read::SweepFigures => false,
            Read::SignFigures => false,
            Read::MovedOn => false,
            Read::Admission => false,
            Read::SubsChain => false,
            Read::ComplaintSix => false,
            Read::ComplaintCompare => false,
            Read::Guild => false,
            Read::GuildFigures => false,
            Read::GuildDraw => false,
            Read::NewCases => false,
            Read::GuildCase => false,
            Read::QuoteType => false,
            Read::VenueCode => false,
            Read::NoteExport => false,
            Read::AuditInput => false,
            Read::VerdictExport => false,
            Read::KitFetch => false,
            Read::ArchiveAudit => false,
            Read::ReportPair => false,
            Read::RefusalPair => false,
            Read::InboxScan => false,
            Read::ReferralList => false,
            Read::PayoutCases => false,
            Read::PayoutVerify => false,
            Read::PayoutCode => false,
            Read::ReferralEstimate => false,
            Read::SplitEstimate => false,
            Read::SplitStandard => false,
            Read::WalletGoes => false,
            Read::Outcome => false,
            Read::PanelPaper => false,
            Read::PackArrival => false,
            Read::PanelPool => false,
            Read::PanelLanded => false,
            Read::NetCheck => false,
            Read::TokenAdd => false,
            Read::TokenFill => false,
            Read::ArchiveRestore => false,
            Read::ArchiveExport => false,
            Read::HandOver => false,
            Read::CompanySave => false,
            Read::CompanyProgress => false,
            Read::NotifySend => false,
            Read::SilenceDeliver => false,
            Read::DeskSubsChain => false,
            Read::DeskTracksCheck => false,
            Read::DispatchPointer => false,
            Read::DispatchServing => false,
            Read::ExitRetrieve => false,
            Read::RegistrySave => false,
            Read::RosterMembers => false,
            Read::NameCard => false,
            Read::GuildCard => false,
            Read::CardLookup => false,
            Read::GuildFollow => false,
            Read::SeatStatus => false,
            Read::KitsKeep => false,
            Read::DropKind => false,
            Read::Watch => false,
            Read::Ledger => false,
            Read::VerifierBooks => false,
            Read::RosterBook => false,
            Read::ChainAlign => false,
            Read::CarryPlan => false,
            Read::WalletGas => false,
            Read::CarryNeed => false,
            Read::DraftCarry => false,
            Read::TokenList => false,
            Read::Bridge => false,
            Read::BridgeTrial => false,
            Read::EthSendTrial => false,
            Read::RotateCost => false,
            Read::CasePost | Read::CasePostSend => false,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Read::DutyUncommitted => "duty.uncommitted",
            Read::DutyChainTime => "duty.chain-time",
            Read::DutyProfiles => "duty.profiles",
            Read::DutySubscriptions => "duty.subscriptions",
            Read::DutyServed => "duty.served",
            Read::EngagedCheck => "duty.engaged",
            Read::Wallet => "wallet",
            Read::RosterHistory => "roster-history",
            Read::CaseChain => "chain",
            Read::Stuck => "stuck-read",
            Read::RosterEstimate => "roster.estimate",
            Read::EngageEstimate => "panel.estimate",
            Read::LedgerBare => "ledger.bare-moments",
            Read::Submissions => "submissions",
            Read::CommittedAll => "committed-all",
            Read::Successions => "successions",
            Read::SweepFigures => "sweep-figures",
            Read::SignFigures => "sign-figures",
            Read::MovedOn => "moved-on",
            Read::Admission => "admission",
            Read::SubsChain => "subs.read-chain",
            Read::ComplaintSix => "complaint-six-checks",
            Read::ComplaintCompare => "complaint-compare",
            Read::Guild => "guild",
            Read::GuildFigures => "guild-figures",
            Read::GuildDraw => "guild-draw",
            Read::NewCases => "new-cases",
            Read::GuildCase => "guild-case",
            Read::QuoteType => "quote-type",
            Read::VenueCode => "venue-code",
            Read::NoteExport => "note-export",
            Read::AuditInput => "audit-input",
            Read::VerdictExport => "verdict-export",
            Read::KitFetch => "kit-fetch",
            Read::ArchiveAudit => "archive-audit",
            Read::ReportPair => "report-pair",
            Read::RefusalPair => "refusal-pair",
            Read::InboxScan => "inbox-scan",
            Read::ReferralList => "referral-list",
            Read::PayoutCases => "payout-cases",
            Read::PayoutVerify => "payout-verify",
            Read::PayoutCode => "payout-code",
            Read::ReferralEstimate => "referral-estimate",
            Read::SplitEstimate => "split-estimate",
            Read::SplitStandard => "split-standard",
            Read::WalletGoes => "wallet-goes",
            Read::Outcome => "outcome",
            Read::PanelPaper => "panel-paper",
            Read::PackArrival => "pack-arrival",
            Read::PanelPool => "panel-pool",
            Read::PanelLanded => "panel-landed",
            Read::NetCheck => "settings-network-check",
            Read::TokenAdd => "settings-token-add",
            Read::TokenFill => "settings-token-fill",
            Read::ArchiveRestore => "archive-restore",
            Read::ArchiveExport => "archive-export",
            Read::HandOver => "machine-hand-over",
            Read::CompanySave => "company-save",
            Read::CompanyProgress => "company-progress",
            Read::NotifySend => "notify.send",
            Read::SilenceDeliver => "silence.deliver",
            Read::DeskSubsChain => "desk.subs.read-chain",
            Read::DeskTracksCheck => "desk.tracks.check",
            Read::DispatchPointer => "dispatch.pointer",
            Read::DispatchServing => "dispatch.serving",
            Read::ExitRetrieve => "exit.retrieve",
            Read::RegistrySave => "studio.registry.save",
            Read::RosterMembers => "roster.members",
            Read::NameCard => "name-card",
            Read::GuildCard => "guild-card",
            Read::GuildFollow => "guild-follow",
            Read::CardLookup => "card-lookup",
            Read::SeatStatus => "seat-status",
            Read::KitsKeep => "kits-keep",
            Read::DropKind => "drop-kind",
            Read::Watch => "desk-watch",
            Read::Ledger => "desk-ledger",
            Read::VerifierBooks => "verifier-books",
            Read::RosterBook => "roster-book",
            Read::ChainAlign => "chain-align",
            Read::CarryPlan => "carry-plan",
            Read::WalletGas => "wallet-gas",
            Read::CarryNeed => "carry-need",
            Read::DraftCarry => "draft-carry",
            Read::TokenList => "token-list",
            Read::Bridge => "chain-bridge",
            Read::BridgeTrial => "chain-bridge-trial",
            Read::EthSendTrial => "eth-send-trial",
            Read::RotateCost => "rotate-cost",
            Read::CasePost => "case-post",
            Read::CasePostSend => "case-post-send",
        }
    }

    pub fn word(self) -> crate::lang::Key {
        use crate::lang::Key;
        match self {
            Read::DutyUncommitted => Key::NavAlertsView,
            Read::DutyChainTime => Key::NavAlertsView,
            Read::DutyProfiles => Key::NavAlertsView,
            Read::DutySubscriptions => Key::NavAlertsView,
            Read::DutyServed => Key::NavAlertsView,
            Read::EngagedCheck => Key::NavAlertsView,
            Read::Wallet => Key::GuildRefresh,
            Read::RosterHistory => Key::GuildRefresh,
            Read::CaseChain => Key::GuildRefresh,
            Read::NewCases => Key::GuildRefresh,
            Read::Stuck => Key::StuckCheck,
            Read::RosterEstimate => Key::RosterPublish,
            Read::EngageEstimate => Key::PanelFormGo,
            Read::LedgerBare => Key::NavLogView,
            Read::Submissions => Key::GuildRefresh,
            Read::CommittedAll => Key::VerdictByOthersLoad,
            Read::Successions => Key::GuildRead,
            Read::SweepFigures => Key::RailWallet,
            Read::SignFigures => Key::StampGas,
            Read::MovedOn => Key::NavAlertsView,
            Read::Admission => Key::ReviewQuickCheck,
            Read::SubsChain => Key::SubsRefresh,
            Read::ComplaintSix => Key::ComplaintsTake,
            Read::ComplaintCompare => Key::ComplaintsLedgerRead,
            Read::Guild => Key::GuildRead,
            Read::GuildFigures => Key::GuildRefresh,
            Read::GuildDraw => Key::IdSeatGrantee,
            Read::GuildCase => Key::ColCase,
            Read::QuoteType => Key::StudioItemReadType,
            Read::VenueCode => Key::StudioCodeCheck,
            Read::NoteExport => Key::DispatchExport,
            Read::AuditInput => Key::AuditInputExport,
            Read::VerdictExport => Key::VerdictExport,
            Read::KitFetch => Key::KitFetchAgain,
            Read::ArchiveAudit => Key::DeskImport,
            Read::ReportPair => Key::DoorCheck,
            Read::RefusalPair => Key::DoorCheck,
            Read::InboxScan => Key::RailTasks,
            Read::ReferralList => Key::ToolsReferral,
            Read::PayoutCases => Key::ToolsReferral,
            Read::PayoutVerify => Key::DoorCheck,
            Read::PayoutCode => Key::ToolsReferral,
            Read::ReferralEstimate => Key::RefPublish,
            Read::SplitEstimate => Key::WalletSettle,
            Read::SplitStandard => Key::ToolsReferral,
            Read::WalletGoes => Key::WalletWithdraw,
            Read::Outcome => Key::RailVerdicts,
            Read::PanelPaper => Key::DeskImport,
            Read::PackArrival => Key::VerdictPickPack,
            Read::PanelPool => Key::PanelPoolReread,
            Read::PanelLanded => Key::PanelLandedRead,
            Read::NetCheck => Key::SetChain,
            Read::TokenAdd => Key::SettingsTokensAdd,
            Read::TokenFill => Key::SettingsHomeTokens,
            Read::ArchiveRestore => Key::SettingsArchiveRestore,
            Read::ArchiveExport => Key::SettingsArchiveExport,
            Read::HandOver => Key::SettingsHandOver,
            Read::CompanySave => Key::SettingsHomeCompany,
            Read::CompanyProgress => Key::CompanyRefresh,
            Read::NotifySend => Key::NavAlertsView,
            Read::SilenceDeliver => Key::SilenceSend,
            Read::DeskSubsChain => Key::SubsRefresh,
            Read::DeskTracksCheck => Key::DeskRelationTrackCheck,
            Read::DispatchPointer => Key::ColCase,
            Read::DispatchServing => Key::DispatchGoNote,
            Read::ExitRetrieve => Key::DoFetchLedger,
            Read::RegistrySave => Key::SetRegistry,
            Read::RosterMembers => Key::RosterReadLedger,
            Read::NameCard => Key::NameCardRead,
            Read::GuildCard => Key::NameCardRead,
            Read::CardLookup => Key::NameCardRead,
            Read::GuildFollow => Key::GuildReadAgain,
            Read::SeatStatus => Key::StatusTitle,
            Read::KitsKeep => Key::KitsTake,
            Read::DropKind => Key::DropRelease,
            Read::Watch => Key::NavAlertsView,
            Read::Ledger => Key::NavLogView,
            Read::VerifierBooks => Key::NavHome,
            Read::RosterBook => Key::IdSeatGrantee,
            Read::ChainAlign => Key::AlignRecheck,
            Read::CarryPlan => Key::SetChain,
            Read::WalletGas => Key::GuildRefresh,
            Read::CarryNeed => Key::NeedCheck,
            Read::DraftCarry => Key::NeedToDraft,
            Read::TokenList => Key::SettingsHomeTokens,
            Read::Bridge => Key::BridgeToOp,
            Read::BridgeTrial => Key::BridgeDepositKey,
            Read::EthSendTrial => Key::SweepSend,
            Read::RotateCost => Key::RotateSends,
            Read::CasePost | Read::CasePostSend => Key::MsgTab,
        }
    }

    pub fn lands_ledger(self) -> bool {
        matches!(self, Read::ArchiveRestore | Read::ExitRetrieve)
    }

    pub fn signs(self) -> bool {
        matches!(self, Read::CasePostSend)
    }

    pub fn writes(self) -> bool {
        matches!(
            self,
            Read::ArchiveRestore | Read::ArchiveExport | Read::NoteExport | Read::AuditInput | Read::VerdictExport | Read::KitFetch | Read::HandOver | Read::CompanySave | Read::NotifySend | Read::SilenceDeliver | Read::RegistrySave | Read::ExitRetrieve | Read::RosterMembers | Read::ComplaintSix | Read::InboxScan | Read::CasePost | Read::CasePostSend
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum Kind {
    Signed,
    Desk,
    LongRead,
    Read(Read),
    Audit,
    Path,
    Drain,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lane {
    Signing,
    Own,
}

impl Kind {
    pub fn follows_source(self) -> bool {
        match self {
            Kind::Read(r) => !r.writes(),
            Kind::LongRead | Kind::Audit => true,
            Kind::Signed | Kind::Desk | Kind::Path | Kind::Drain => false,
        }
    }

    pub const JOBS: [Kind; 3] = [
        Kind::Signed,
        Kind::Desk,
        Kind::LongRead,
    ];

    pub fn all() -> Vec<Kind> {
        let mut out = Kind::JOBS.to_vec();
        out.extend(Read::ALL.iter().map(|r| Kind::Read(*r)));
        out.extend([Kind::Audit, Kind::Path, Kind::Drain]);
        out
    }

    pub fn lane(self) -> Lane {
        match self {
            Kind::Signed | Kind::Desk => Lane::Signing,
            _ => Lane::Own,
        }
    }

    pub fn waited_at_quit(self) -> bool {
        match self {
            Kind::LongRead | Kind::Path | Kind::Drain => false,
            Kind::Read(r) => r.writes(),
            _ => true,
        }
    }

    pub fn as_str(self) -> String {
        match self {
            Kind::Read(r) => format!("read-{}", r.as_str()),
            other => format!("{other:?}").to_ascii_lowercase(),
        }
    }
}

const THREAD_HEAD: &str = "desk-";

pub const QUIT_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

thread_local! {
    static THREAD_FAILS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn pretend_thread_fails(on: bool) {
    THREAD_FAILS.with(|f| f.set(on));
}

pub struct Joined<T> {
    hand: std::thread::JoinHandle<()>,
    got: std::sync::mpsc::Receiver<T>,
}

impl<T> Joined<T> {
    pub fn is_finished(&self) -> bool {
        self.hand.is_finished()
    }

    pub fn join(self) -> std::thread::Result<T> {
        self.hand.join()?;
        self.got.try_recv().map_err(|_| Box::new(PANIC_OPAQUE) as Box<dyn std::any::Any + Send>)
    }
}

pub fn start_named<T: Send + 'static>(name: &str, work: impl FnOnce() -> T + Send + 'static) -> std::io::Result<Joined<T>> {
    if THREAD_FAILS.with(std::cell::Cell::get) {
        return Err(std::io::Error::new(std::io::ErrorKind::OutOfMemory, "the system would not start a thread (pretended)"));
    }
    let (tx, got) = std::sync::mpsc::channel();
    let action = galeed_chain::action::current().map(|a| a.worker());
    let hand = crate::task::start_named(&format!("{THREAD_HEAD}{name}"), move || {
        let _action = match action {
            Some(a) => galeed_chain::action::enter(a),
            None => galeed_chain::action::open(None),
        };
        let _ = tx.send(work());
    })?;
    Ok(Joined { hand, got })
}

type Counts = std::sync::Mutex<std::collections::HashMap<std::path::PathBuf, Arc<AtomicU64>>>;

fn count_of(all: &Counts, home: &std::path::Path) -> Arc<AtomicU64> {
    all.lock().unwrap_or_else(|p| p.into_inner()).entry(home.to_path_buf()).or_default().clone()
}

fn epoch_of(home: &std::path::Path) -> Arc<AtomicU64> {
    static E: OnceLock<Counts> = OnceLock::new();
    count_of(E.get_or_init(Default::default), home)
}

fn locks_of(home: &std::path::Path) -> Arc<AtomicU64> {
    static L: OnceLock<Counts> = OnceLock::new();
    count_of(L.get_or_init(Default::default), home)
}

#[derive(Clone, Debug)]
pub struct Ticket {
    at: u64,
    now: Arc<AtomicU64>,
    locks_at: u64,
    locks: Arc<AtomicU64>,
}

pub fn ticket(home: &std::path::Path) -> Ticket {
    let now = epoch_of(home);
    let locks = locks_of(home);
    Ticket { at: now.load(Ordering::SeqCst), now, locks_at: locks.load(Ordering::SeqCst), locks }
}

impl Ticket {
    pub fn moved(&self) -> bool {
        self.now.load(Ordering::SeqCst) != self.at || self.locks.load(Ordering::SeqCst) != self.locks_at
    }
}

pub fn locked(home: &std::path::Path) {
    locks_of(home).fetch_add(1, Ordering::SeqCst);
}

pub fn cut_when_moved(t: Option<Ticket>) {
    if let Some(t) = t {
        galeed_chain::action::unwanted_when(Arc::new(move || t.moved()));
    }
}

pub fn new_epoch(home: &std::path::Path) {
    epoch_of(home).fetch_add(1, Ordering::SeqCst);
}

thread_local! {
    static HELD: std::cell::RefCell<Option<Ticket>> = const { std::cell::RefCell::new(None) };
}

pub fn hold_ticket(t: Option<Ticket>) {
    HELD.with(|h| *h.borrow_mut() = t.clone());
    galeed_store::ticket::hold(t.map(|t| (t.at, t.now)));
}

pub fn held_ticket() -> Option<Ticket> {
    HELD.with(|h| h.borrow().clone())
}

pub fn panic_said(p: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = p.downcast_ref::<&str>() {
        return s.to_string();
    }
    if let Some(s) = p.downcast_ref::<String>() {
        return s.clone();
    }
    PANIC_OPAQUE.to_string()
}

pub const PANIC_OPAQUE: &str = "(no words)";

pub fn quit_deadline() -> std::time::Instant {
    std::time::Instant::now() + QUIT_WAIT
}

pub fn join_until<T>(hands: Vec<Joined<T>>, until: std::time::Instant) -> usize {
    let mut joined = 0;
    for h in hands {
        while !h.is_finished() && std::time::Instant::now() < until {
            std::thread::park_timeout(std::time::Duration::from_millis(10));
        }
        if h.is_finished() {
            let _ = h.join();
            joined += 1;
        }
    }
    joined
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Reaped {
    pub flying: Vec<Kind>,
    pub waited: Vec<Kind>,
    pub joined: usize,
    pub not_waited: Vec<Kind>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_its_lane_and_its_quit_rule_and_reads_have_their_names() {
        let mut names: Vec<&str> = Read::ALL.iter().map(|r| r.as_str()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), Read::ALL.len(), "读道名各不同");
        let signing: Vec<Kind> = Kind::all().into_iter().filter(|k| k.lane() == Lane::Signing).collect();
        assert_eq!(signing, vec![Kind::Signed, Kind::Desk], "签名道 = 经常驻主钥取钥的作业");
        assert!(Kind::Signed.waited_at_quit() && Kind::Desk.waited_at_quit() && Kind::Read(Read::ArchiveExport).waited_at_quit());
        assert!(!Kind::Read(Read::Wallet).waited_at_quit() && !Kind::Path.waited_at_quit());
    }

    #[test]
    fn a_reading_is_dropped_by_a_seat_change_and_by_a_lock_and_a_signing_job_by_neither() {
        let home = std::env::temp_dir().join(format!("galeed-cut-{}", std::process::id()));
        for (what, move_on) in [("seat", new_epoch as fn(&std::path::Path)), ("lock", locked)] {
            for kind in Kind::all() {
                let held = kind.follows_source().then(|| ticket(&home));
                let (go, wait) = std::sync::mpsc::channel::<()>();
                let (began, begun) = std::sync::mpsc::channel::<bool>();
                let hand = start_named("test", move || {
                    cut_when_moved(held);
                    let _ = began.send(galeed_chain::action::unwanted());
                    let _ = wait.recv();
                    galeed_chain::action::unwanted()
                }).unwrap();
                assert!(!begun.recv().unwrap(), "{what} {}: wanted while nothing moved", kind.as_str());
                move_on(&home);
                go.send(()).unwrap();
                let dropped = hand.join().unwrap();
                assert_eq!(dropped, kind.follows_source(), "{what} {}", kind.as_str());
                if kind.lane() == Lane::Signing || matches!(kind, Kind::Read(r) if r.writes()) {
                    assert!(!dropped, "{what} {}; victim: one whose send stops half way because the window locked itself", kind.as_str());
                }
            }
        }
        let held = ticket(&home);
        locked(&home);
        assert!(held.moved());
        hold_ticket(Some(held));
        let void = galeed_store::ticket::is_void();
        hold_ticket(None);
        assert!(!void, "a lock drops the asking only: what a pressed long reading keeps on the disk is still kept");
    }

    #[test]
    fn a_thread_that_cannot_start_is_an_error_not_a_panic() {
        pretend_thread_fails(true);
        let got = start_named("test", || 1);
        pretend_thread_fails(false);
        assert_eq!(got.err().map(|e| e.kind()), Some(std::io::ErrorKind::OutOfMemory));
        assert_eq!(start_named("test", || 2).unwrap().join().unwrap(), 2);
    }

    #[test]
    fn a_panic_is_said_in_its_own_words() {
        let p = std::panic::catch_unwind(|| panic!("the words")).err().unwrap();
        assert_eq!(panic_said(p.as_ref()), "the words");
    }
}

#[cfg(test)]
mod whole_reads {
    use super::Read;

    #[test]
    fn a_reading_of_members_whole_starts_only_when_pressed_or_audited_by_itself() {
        let whole: Vec<Read> = Read::ALL.into_iter().filter(|r| r.reads_members_whole()).collect();
        assert_eq!(whole, Vec::<Read>::new(), "行会读成员的各读(值守、统计、承接池)都走快速;整本只在后台审计");
        for r in Read::ALL {
            assert!(r.starts_now(true, true, || false), "{r:?}: 按了照起");
            assert!(r.starts_now(false, false, || false), "{r:?}: 别的席照旧");
            assert_eq!(r.starts_now(false, true, || false), !r.reads_members_whole(), "{r:?}: 行会席不按,整本的不起");
            assert!(r.starts_now(false, true, || true), "{r:?}: 自动审计开着即起");
        }
    }

    #[test]
    fn a_whole_reading_of_another_seat_lives_in_a_closed_list_of_places() {
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
        let mut found: Vec<String> = Vec::new();
        for (krate, sub) in [("app", "src"), ("galeed-cli", "src")] {
            let root = crates.join(krate).join(sub);
            let mut stack = vec![root.clone()];
            while let Some(d) = stack.pop() {
                for e in std::fs::read_dir(&d).unwrap().flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        stack.push(p);
                    } else if p.extension().is_some_and(|x| x == "rs") {
                        let text = std::fs::read_to_string(&p).unwrap();
                        let mark = format!("{}::", "Whole");
                        let code = text.split("#[cfg(test)]\nmod ").next().unwrap_or_default();
                        for l in code.lines().filter(|l| !l.trim_start().starts_with("//")) {
                            for (i, _) in l.match_indices(mark.as_str()) {
                                let name: String = l[i + mark.len()..].chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
                                let at = format!("{krate}/{}:{name}", p.strip_prefix(&root).unwrap().display().to_string().replace('\\', "/"));
                                if !name.is_empty() && !found.contains(&at) {
                                    found.push(at);
                                }
                            }
                        }
                    }
                }
            }
        }
        found.sort();
        let want = [
            "app/cli_app.rs:Typed",
            "app/guildaudit.rs:Audit",
            "app/served.rs:Served",
            "app/watch.rs:Own",
            "galeed-cli/v4/bench.rs:Typed",
        ];
        assert_eq!(found, want.map(String::from).to_vec(), "整本读的凭据在哪里造");
    }
}
