use crate::feature::Feature;
use crate::key::Address;
use crate::keystore::Params;
use crate::shell::{Page, Shell};
use crate::task::{Done, Kind, Reaped, Spawned};
use crate::trace;

#[derive(Clone, PartialEq, Eq)]
pub enum ImportForm {
    Words(crate::secret::Secret),
    PrivateKey { key: crate::secret::Secret, keyfile: Option<KeyFileOut> },
    Keystore { path: String, password: crate::secret::Secret },
}

#[derive(Clone, PartialEq, Eq)]
pub struct KeyFileOut {
    pub password: crate::secret::Secret,
    pub again: crate::secret::Secret,
    pub dir: String,
}

impl std::fmt::Debug for ImportForm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImportForm::Words(_) => f.write_str("Words(…)"),
            ImportForm::PrivateKey { keyfile, .. } => write!(f, "PrivateKey {{ key: …, keyfile: {} }}", if keyfile.is_some() { "…" } else { "none" }),
            ImportForm::Keystore { path, .. } => write!(f, "Keystore {{ path: {path:?}, password: … }}"),
        }
    }
}

macro_rules! closed_actions {
    ($(#[$em:meta])* pub enum $closed:ident { $( $(#[$m:meta])* $name:ident $( ( $($tup:tt)* ) )? $( { $($body:tt)* } )? ),* $(,)? }) => {
        $(#[$em])*
        pub enum $closed { $( $(#[$m])* $name $( ( $($tup)* ) )? $( { $($body)* } )? ),* }

        impl $closed {
            pub const NAMES: &'static [&'static str] = &[$(stringify!($name)),*];

            pub fn name(&self) -> &'static str {
                match self {
                    $( $closed::$name { .. } => stringify!($name), )*
                }
            }
        }
    };
}

closed_actions! {
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Action {
    Show(Page),
    SelfCheck,
    Measure,
    Quit,
    SwitchRole { to: crate::roles::Role },
    ReadIdentities,
    NewIdentity,
    ConfirmIdentity { answers: Vec<(usize, crate::secret::Secret)>, label: String, network: String },
    DropFresh,
    ImportIdentity { form: ImportForm, seat: crate::roles::Role, label: String, network: String },
    SwitchIdentity { id: String },
    DeleteIdentity { id: String, pin: crate::secret::Secret },
    NameIdentity { id: String, label: String },
    SetPin { pin: crate::secret::Secret, again: crate::secret::Secret },
    Unlock { pin: crate::secret::Secret },
    Reseal { pin: crate::secret::Secret },
    ResetEmptyKeybox,
    SetMachineAside,
    Lock,
    ChangePin { old: crate::secret::Secret, pin: crate::secret::Secret, again: crate::secret::Secret },
    RecoverWords { words: crate::secret::Secret, pin: crate::secret::Secret, again: crate::secret::Secret },
    RecoverKeystore { path: String, password: crate::secret::Secret, pin: crate::secret::Secret, again: crate::secret::Secret },
    RevealWords { pin: crate::secret::Secret },
    HideWords,
    BackupKey { pin: crate::secret::Secret, password: crate::secret::Secret, again: crate::secret::Secret, dir: String },
    SetAutoLock { on: bool, secs: u64 },
    SetPrimary { id: String, pin: crate::secret::Secret },
    ExportBackup { pin: crate::secret::Secret, password: crate::secret::Secret, again: crate::secret::Secret, dir: String },
    PeekBackup { path: String, password: crate::secret::Secret },
    Peek { ask: crate::peekx::Ask },
    RestoreBackup { path: String, password: crate::secret::Secret, how: RestoreHow },
    Resume,
    CatchUp,
    ChooseNetwork { name: String },
    OpenHome { root: String },
    ChangeHome { root: String },
    MigrateHome { to: String },
    SetCap { bytes: u64 },
    Reconcile,
    ReadChain,
    SetEndpoints { specs: String },
    SetLogAsks { n: u64 },
    Genesis { statement: String },
    Adopt { dir: String },
    ReadLedger,
    OpenEntry { id: String },
    Annotate { subject: String, note_md: String },
    Audit,
    SetAuditEvery { secs: u64 },
    SetAutoAnchor { on: bool },
    EstimateGas { count: usize },
    SendBatch { count: usize },
    BumpFee { tx: String, cap: u64 },
    QueueEntry { id: String },
    SetLang { lang: crate::lang::Lang },
    SetZone { zone: crate::when::Zone },
    SetAppearance { appearance: String },
    CheckTail { every: bool },
    TakeWriter,
    ReadCliPath,
    SetCliPath { on: bool },
    SetCliAnchor { to: crate::machine::CliAnchor },
    SetCliDesktop { on: bool },
    CheckUpdate,
    FetchUpdate,
    CancelUpdate,
    OpenUpdate,
    SetUpdateCheck { on: bool },
    SetUpdateFetch { on: bool },
    SetCliAlone { lasts: crate::machine::Lasts, pin: crate::secret::Secret },
    CliAloneOff,
    SendAsked { count: usize },
    SetProxy { choice: String },
    Desk(crate::desk_door::Ask),
    SetRestMode { on: bool },
    AddRest { chain: String, base: String, key: crate::secret::Secret },
    RemoveRest { chain: String, base: String },
    AddLogIndex { chain: String, url: String },
    RemoveLogIndex { chain: String, url: String },
    AddChain { name: String, chain: String, from_block: String, nodes: String, rest: String, log_indexes: String, index_cleared: bool, registry: String, revocations: String, book: String },
    ChooseChain { name: String, chain: String, from_block: String, nodes: String, rest: String, log_indexes: String, index_cleared: bool, registry: String, revocations: String, book: String },
    CheckChain { name: String, chain: String, from_block: String, nodes: String, rest: String, log_indexes: String, registry: String, revocations: String, book: String },
    RemoveChain { chain: String },
    ReadChains,
    ReadChainGas,
    ListChains,
    FaceConsent { identity: String, role: String, pin: crate::secret::Secret },
    CliPassAdd { note: String, pin: crate::secret::Secret },
    CliPassDrop { tag: String },
    SetUpdateSmall { on: bool },
}

}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RestoreHow {
    FirstRun,
    Settings { pin: crate::secret::Secret },
    Locked { pin: crate::secret::Secret, again: crate::secret::Secret },
}

impl Action {
    pub fn forget_pin(&mut self) {
        match self {
            Action::BackupKey { pin, .. }
            | Action::DeleteIdentity { pin, .. }
            | Action::RevealWords { pin }
            | Action::ExportBackup { pin, .. }
            | Action::SetCliAlone { pin, .. }
            | Action::FaceConsent { pin, .. }
            | Action::CliPassAdd { pin, .. } => pin.clear(),
            Action::SetPin { pin, again } | Action::RecoverWords { pin, again, .. } | Action::RecoverKeystore { pin, again, .. } => {
                pin.clear();
                again.clear();
            }
            Action::Unlock { pin } | Action::Reseal { pin } | Action::SetPrimary { pin, .. } | Action::RestoreBackup { how: RestoreHow::Settings { pin }, .. } => pin.clear(),
            Action::RestoreBackup { how: RestoreHow::Locked { pin, again }, .. } => {
                pin.clear();
                again.clear();
            }
            Action::ChangePin { old, pin, again } => {
                old.clear();
                pin.clear();
                again.clear();
            }
            _ => {}
        }
    }

    pub fn gate_pin(&self) -> Option<&crate::secret::Secret> {
        match self {
            Action::SetPin { pin, .. }
            | Action::Unlock { pin }
            | Action::Reseal { pin }
            | Action::RecoverWords { pin, .. }
            | Action::RecoverKeystore { pin, .. }
            | Action::SetPrimary { pin, .. }
            | Action::RestoreBackup { how: RestoreHow::Settings { pin } | RestoreHow::Locked { pin, .. }, .. } => Some(pin),
            Action::ChangePin { old, .. } => Some(old),
            _ => None,
        }
    }

    pub fn hand_pin(&mut self) -> Option<crate::secret::Secret> {
        let cell = match self {
            Action::BackupKey { pin, .. }
            | Action::DeleteIdentity { pin, .. }
            | Action::RevealWords { pin }
            | Action::ExportBackup { pin, .. }
            | Action::SetCliAlone { pin, .. }
            | Action::FaceConsent { pin, .. }
            | Action::CliPassAdd { pin, .. }
            | Action::SetPin { pin, .. }
            | Action::Unlock { pin }
            | Action::Reseal { pin }
            | Action::RecoverWords { pin, .. }
            | Action::RecoverKeystore { pin, .. }
            | Action::SetPrimary { pin, .. }
            | Action::RestoreBackup { how: RestoreHow::Settings { pin } | RestoreHow::Locked { pin, .. }, .. } => pin,
            Action::ChangePin { old, .. } => old,
            _ => return None,
        };
        if cell.is_empty() {
            return None;
        }
        Some(std::mem::take(cell))
    }

    pub fn pin_asked(&self) -> Option<&crate::secret::Secret> {
        match self {
            Action::BackupKey { pin, .. }
            | Action::DeleteIdentity { pin, .. }
            | Action::RevealWords { pin }
            | Action::ExportBackup { pin, .. }
            | Action::SetCliAlone { pin, .. }
            | Action::FaceConsent { pin, .. }
            | Action::CliPassAdd { pin, .. } => Some(pin),
            Action::SetPrimary { .. } | Action::RestoreBackup { .. } => None,
            Action::SetPin { .. }
            | Action::Unlock { .. }
            | Action::Reseal { .. }
            | Action::ChangePin { .. }
            | Action::RecoverWords { .. }
            | Action::RecoverKeystore { .. } => None,
            _ => None,
        }
    }

    pub fn needs_key(&self) -> bool {
        match self {
            Action::Desk(_) => true,
            Action::Genesis { .. }
            | Action::Annotate { .. }
            | Action::SendBatch { .. }
            | Action::BumpFee { .. }
            | Action::SetPrimary { .. }
            | Action::ExportBackup { .. }
            | Action::RestoreBackup { how: RestoreHow::FirstRun | RestoreHow::Settings { .. }, .. }
            | Action::ConfirmIdentity { .. }
            | Action::ImportIdentity { .. }
            | Action::DeleteIdentity { .. }
            | Action::BackupKey { .. }
            | Action::SetCliDesktop { .. }
            | Action::SetUpdateCheck { .. }
            | Action::SetUpdateFetch { .. }
            | Action::SetUpdateSmall { .. }
            | Action::SetCliAlone { .. }
            | Action::CliAloneOff
            | Action::AddRest { .. }
            | Action::FaceConsent { .. }
            | Action::CliPassAdd { .. }
            | Action::CliPassDrop { .. } => true,
            Action::RevealWords { .. } => false,
            Action::CheckUpdate | Action::FetchUpdate | Action::CancelUpdate | Action::OpenUpdate => false,
            Action::NameIdentity { .. } => false,
            Action::Show(_)
            | Action::SelfCheck
            | Action::Quit
            | Action::Measure
            | Action::ReadIdentities
            | Action::NewIdentity
            | Action::DropFresh
            | Action::SwitchRole { .. }
            | Action::SwitchIdentity { .. }
            | Action::SetPin { .. }
            | Action::Unlock { .. }
            | Action::Reseal { .. }
            | Action::ResetEmptyKeybox
            | Action::SetMachineAside
            | Action::Lock
            | Action::SetAutoLock { .. }
            | Action::RestoreBackup { how: RestoreHow::Locked { .. }, .. }
            | Action::PeekBackup { .. }
            | Action::Peek { .. }
            | Action::Resume
            | Action::CatchUp
            | Action::ChooseNetwork { .. }
            | Action::ChangePin { .. }
            | Action::RecoverWords { .. }
            | Action::RecoverKeystore { .. }
            | Action::HideWords
            | Action::OpenHome { .. }
            | Action::ChangeHome { .. }
            | Action::TakeWriter
            | Action::MigrateHome { .. }
            | Action::SetCap { .. }
            | Action::Reconcile
            | Action::ReadChain
            | Action::SetEndpoints { .. }
            | Action::SetLogAsks { .. }
            | Action::SetRestMode { .. }
            | Action::RemoveRest { .. }
            | Action::AddLogIndex { .. }
            | Action::RemoveLogIndex { .. }
            | Action::AddChain { .. }
            | Action::CheckChain { .. }
            | Action::ChooseChain { .. }
            | Action::RemoveChain { .. }
            | Action::ReadChains
            | Action::ReadChainGas
            | Action::ListChains
            | Action::Adopt { .. }
            | Action::ReadLedger
            | Action::OpenEntry { .. }
            | Action::Audit
            | Action::SetAuditEvery { .. }
            | Action::SetAutoAnchor { .. }
            | Action::QueueEntry { .. }
            | Action::EstimateGas { .. }
            | Action::SetLang { .. }
            | Action::SetZone { .. }
            | Action::SetAppearance { .. }
            | Action::SetProxy { .. }
            | Action::SetCliAnchor { .. }
            | Action::SendAsked { .. }
            | Action::ReadCliPath
            | Action::SetCliPath { .. }
            | Action::CheckTail { .. } => false,
        }
    }

    pub fn halts_when_locked(&self) -> bool {
        matches!(self, Action::Audit | Action::SendBatch { .. } | Action::BumpFee { .. } | Action::Resume | Action::CatchUp)
    }

    pub fn feature(&self) -> Feature {
        match self {
            Action::Show(_) | Action::SelfCheck | Action::Quit => Feature::H1,
            Action::SwitchRole { .. }
            | Action::ReadIdentities
            | Action::NewIdentity
            | Action::ConfirmIdentity { .. }
            | Action::DropFresh
            | Action::ImportIdentity { .. }
            | Action::NameIdentity { .. }
            | Action::SwitchIdentity { .. }
            | Action::DeleteIdentity { .. }
            | Action::SetPin { .. }
            | Action::Unlock { .. }
            | Action::Reseal { .. }
            | Action::ResetEmptyKeybox
            | Action::SetMachineAside
            | Action::Lock
            | Action::SetAutoLock { .. }
            | Action::ChangePin { .. }
            | Action::RecoverWords { .. }
            | Action::RecoverKeystore { .. }
            | Action::RevealWords { .. }
            | Action::HideWords
            | Action::SetPrimary { .. }
            | Action::CatchUp
            | Action::FaceConsent { .. }
            | Action::BackupKey { .. } => Feature::H2,
            Action::ExportBackup { .. } | Action::PeekBackup { .. } | Action::RestoreBackup { .. } => Feature::H4,
            Action::Peek { ask } => match ask {
                crate::peekx::Ask::Landing { .. } => Feature::H3,
            },
            Action::Resume => Feature::J1,
            Action::OpenHome { .. } | Action::ChangeHome { .. } | Action::TakeWriter | Action::MigrateHome { .. } | Action::SetCap { .. } => Feature::H3,
            Action::Measure => Feature::H3,
            | Action::Reconcile
            | Action::ReadChain
            | Action::SetEndpoints { .. }
            | Action::SetLogAsks { .. }
            | Action::SetRestMode { .. }
            | Action::AddRest { .. }
            | Action::RemoveRest { .. }
            | Action::AddLogIndex { .. }
            | Action::RemoveLogIndex { .. }
            | Action::ChooseNetwork { .. }
            | Action::AddChain { .. }
            | Action::CheckChain { .. }
            | Action::ChooseChain { .. }
            | Action::RemoveChain { .. }
            | Action::ReadChains
            | Action::ReadChainGas
            | Action::ListChains
            | Action::SetProxy { .. } => Feature::H4,
            Action::Genesis { .. } | Action::Adopt { .. } => Feature::H5,
            Action::ReadLedger | Action::OpenEntry { .. } | Action::Annotate { .. } => Feature::J1,
            Action::Audit | Action::SetAuditEvery { .. } => Feature::J13,
            Action::QueueEntry { .. } | Action::SetAutoAnchor { .. } | Action::SetCliAnchor { .. } | Action::SendAsked { .. } => Feature::J1,
            Action::EstimateGas { .. } | Action::SendBatch { .. } | Action::BumpFee { .. } => Feature::J1,
            Action::SetLang { .. } | Action::SetZone { .. } => Feature::H6,
            Action::CheckUpdate | Action::FetchUpdate | Action::CancelUpdate | Action::OpenUpdate | Action::SetUpdateCheck { .. } | Action::SetUpdateFetch { .. } | Action::SetUpdateSmall { .. } => Feature::H1,
            Action::ReadCliPath | Action::SetCliPath { .. } | Action::SetCliDesktop { .. } | Action::SetCliAlone { .. } | Action::CliAloneOff | Action::CliPassAdd { .. } | Action::CliPassDrop { .. } => Feature::H6,
            Action::Desk(_) => Feature::H6,
            Action::SetAppearance { .. } => Feature::H0,
            Action::CheckTail { .. } => Feature::H4,
        }
    }

    pub fn exit(&self) -> Option<crate::exitgate::Exit> {
        use crate::exitgate::Exit;
        match self {
            Action::Show(..) => None,
            Action::SelfCheck => None,
            Action::Measure => None,
            Action::Quit => None,
            Action::SwitchRole { .. } => None,
            Action::ReadIdentities => None,
            Action::NewIdentity => None,
            Action::ConfirmIdentity { .. } => None,
            Action::DropFresh => None,
            Action::ImportIdentity { .. } => None,
            Action::SwitchIdentity { .. } => None,
            Action::DeleteIdentity { .. } => None,
            Action::NameIdentity { .. } => None,
            Action::SetPin { .. } => None,
            Action::Unlock { .. } => None,
            Action::Reseal { .. } => None,
            Action::ResetEmptyKeybox => None,
            Action::SetMachineAside => None,
            Action::Lock => None,
            Action::ChangePin { .. } => None,
            Action::RecoverWords { .. } => None,
            Action::RecoverKeystore { .. } => None,
            Action::RevealWords { .. } => None,
            Action::HideWords => None,
            Action::BackupKey { .. } => None,
            Action::SetAutoLock { .. } => None,
            Action::SetPrimary { .. } => None,
            Action::ExportBackup { .. } => None,
            Action::PeekBackup { .. } => None,
            Action::Peek { .. } => None,
            Action::RestoreBackup { .. } => None,
            Action::Resume => None,
            Action::CatchUp => None,
            Action::ChooseNetwork { .. } => None,
            Action::OpenHome { .. } => None,
            Action::ChangeHome { .. } => None,
            Action::TakeWriter => None,
            Action::MigrateHome { .. } => None,
            Action::SetCap { .. } => None,
            Action::Reconcile => None,
            Action::ReadChain => None,
            Action::SetEndpoints { .. } => None,
            Action::SetLogAsks { .. } => None,
            Action::SetRestMode { .. } | Action::AddRest { .. } | Action::RemoveRest { .. } => None,
            Action::AddLogIndex { .. } | Action::RemoveLogIndex { .. } => None,
            Action::AddChain { .. } | Action::CheckChain { .. } | Action::ListChains => None,
            Action::ChooseChain { .. } => None,
            Action::RemoveChain { .. } => None,
            Action::ReadChains => None,
            Action::ReadChainGas => None,
            Action::Genesis { .. } => None,
            Action::Adopt { .. } => None,
            Action::ReadLedger => None,
            Action::OpenEntry { .. } => None,
            Action::Annotate { .. } => None,
            Action::Audit => None,
            Action::SetAuditEvery { .. } => None,
            Action::SetAutoAnchor { .. } => None,
            Action::EstimateGas { .. } => None,
            Action::SendBatch { .. } => Some(Exit::Send),
            Action::BumpFee { .. } => None,
            Action::QueueEntry { .. } => None,
            Action::SetLang { .. } => None,
            Action::SetZone { .. } => None,
            Action::SetAppearance { .. } => None,
            Action::SetProxy { .. } => None,
            Action::SetCliAnchor { .. } => None,
            Action::ReadCliPath => None,
            Action::SetCliPath { .. } => None,
            Action::SetCliDesktop { .. } | Action::SetCliAlone { .. } | Action::CliAloneOff | Action::CliPassAdd { .. } | Action::CliPassDrop { .. } => None,
            Action::CheckUpdate | Action::FetchUpdate | Action::CancelUpdate | Action::OpenUpdate | Action::SetUpdateCheck { .. } | Action::SetUpdateFetch { .. } | Action::SetUpdateSmall { .. } => None,
            Action::FaceConsent { .. } => None,
            Action::SendAsked { .. } => None,
            Action::Desk(_) => None,
            Action::CheckTail { .. } => None,
        }
    }

    pub fn reads_only(&self) -> bool {
        matches!(
            self,
            Action::Show(_)
                | Action::Quit
                | Action::SelfCheck
                | Action::ReadLedger
                | Action::OpenEntry { .. }
                | Action::ReadIdentities
                | Action::Measure
                | Action::ListChains
        )
    }

    pub fn takes_turn(&self) -> bool {
        self.writes_ledger() || matches!(self, Action::QueueEntry { .. } | Action::Resume | Action::CatchUp | Action::Adopt { .. })
    }

    pub fn writes_ledger(&self) -> bool {
        matches!(
            self,
            Action::Genesis { .. }
                | Action::Annotate { .. }
                | Action::SendBatch { .. }
                | Action::BumpFee { .. }
        )
    }

    pub fn is_legal(&self) -> bool {
        matches!(
            self,
            Action::Genesis { .. }
                | Action::Annotate { .. }
                | Action::SendBatch { .. }
                | Action::BumpFee { .. }
        )
    }

    pub fn verb(&self) -> Option<&'static str> {
        match self {
            Action::Genesis { .. } => Some("init"),
            Action::Annotate { .. } => Some("annotation"),
            Action::SendBatch { .. } | Action::BumpFee { .. } | Action::SendAsked { .. } => Some("anchor"),
            Action::FaceConsent { .. } => Some("face-consent"),
            Action::Audit => Some("audit"),
            Action::EstimateGas { .. } => None,
            _ => None,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Applied {
    Desk(galeed_glue::door::Reply),
    DeskLater(u64),
    Shown(Page),
    Started(Kind),
    Refused(Kind),
    Stopped(Reaped),
    Seated(crate::roles::Role),
    Identities(usize),
    FreshWords,
    FreshDropped,
    IdentityMade { id: String, seats: Vec<(crate::roles::Role, Address)>, restored: bool },
    IdentityNamed { id: String, label: String },
    IdentitySwitched { id: String },
    IdentityKept { id: String },
    IdentityDeleted { id: String },
    Unlocked,
    LockedUp,
    KeyboxReset,
    MachineAside { from: String, to: String },
    PinChanged,
    AutoLockSet { on: bool, secs: u64 },
    PrimarySet { id: String },
    BackupRestored(crate::backup::Restored),
    Resumed(Result<(), crate::fault::Fault>),
    SeatKept(crate::roles::Role),
    CaughtUp { audit: bool, resume: bool },
    NetworkChosen { name: String, filled: bool },
    AutoAnchor(bool),
    Recovered,
    WordsShown,
    WordsHidden,
    KeyBackedUp { path: String, address: Address },
    Homed { root: String, mode: crate::lock::Mode },
    Migrated { root: String },
    Capped(u64),
    Endpoints(usize),
    LogAsks(u64),
    RestMode(bool),
    RestAdded { base: String },
    RestKeyed { base: String },
    RestRemoved { left: usize },
    LogIndexAdded { url: String, added: bool },
    LogIndexRemoved { left: usize },
    ChainsListed(usize),
    ChainRemoved { chain: u64 },
    Genesised { id: String, queued: usize, next: Next },
    AdoptedInPlace { entries: usize, linked: usize, label: String },
    Opened { id: String, bytes: usize },
    Annotated(String),
    Every(u64),
    Gas { count: usize, gas: u64, calldata: String },
    Queued { id: String, queued: usize, next: Next },
    Spoken(crate::lang::Lang),
    Zoned(crate::when::Zone),
    Appeared(String),
    ProxySet(String),
    CliAnchorSet(crate::machine::CliAnchor),
    CliDesktopSet(bool),
    Update(crate::update::Did),
    CliAloneSet(Option<Option<u64>>),
    CliPassAdded { pass: crate::secret::Secret, row: galeed_seal::credential::Row },
    CliPassDropped { tag: String },
    CliPathRead(galeed_os::cli_path::State),
    SendAsked { count: usize },
    Trouble(crate::fault::Fault),
    Consented { text: String },
}

fn after_vault_shut(shell: &mut Shell) {
    shell.reread_vault();
    if !shell.unlocked() {
        shell.after_lock();
    }
}

pub fn held_back(shell: &Shell, a: &Action) -> Option<crate::fault::Known> {
    if shell.rekeying && !matches!(a, Action::Show(_) | Action::Quit | Action::SelfCheck) {
        return Some(crate::fault::Known::Rekeying);
    }
    if shell.swapping && !a.reads_only() {
        return Some(crate::fault::Known::Rekeying);
    }
    if a.halts_when_locked() && !shell.unlocked() {
        return Some(crate::fault::Known::Locked);
    }
    if a.needs_key() && !shell.unlocked() {
        return Some(crate::fault::Known::Locked);
    }
    None
}

pub fn gate_landed(shell: &mut Shell, root: Option<std::path::PathBuf>, then: Action, _pass: &crate::exitgate::Pass, stale: bool) -> Option<Applied> {
    let here = shell.home.as_ref().map(|h| h.root().to_path_buf());
    if stale || here != root {
        if shell.tasks.in_flight(Kind::Gate) {
            return None;
        }
        return Some(apply(shell, then));
    }
    trace::mark(then.feature());
    if let Some(k) = held_back(shell, &then) {
        return Some(shell.trouble(crate::fault::Fault::known(k, String::new())));
    }
    Some(match then {
        other => apply(shell, other),
    })
}

pub fn apply(shell: &mut Shell, a: Action) -> Applied {
    trace::mark(a.feature());
    shell.moved += 1;
    if crate::casepost::leaves(a.name()) {
        crate::casepost::leave(crate::deskcore::now());
    }
    if let Some(k) = held_back(shell, &a) {
        return shell.trouble(crate::fault::Fault::known(k, String::new()));
    }
    if a.takes_turn() {
        self::home::pen_again(shell);
    }
    if matches!(&a, Action::FaceConsent { pin, .. } if pin.is_empty()) && shell.machine.cli_anchor != galeed_seal::machine::CliAnchor::Send {
        return shell.trouble(crate::fault::Fault::known(crate::fault::Known::CliQueueOnly, String::new()));
    }
    if pin_wanted(&a).is_some() {
        let mut rest = a;
        let pin = rest.hand_pin().unwrap_or_default();
        rest.forget_pin();
        if shell.opened.is_some() {
            return body(shell, rest);
        }
        return vault(shell, move || {
            crate::keybox::check_pin(pin.expose())?;
            Ok(crate::task::Vault::Gate(Box::new(rest)))
        });
    }
    body(shell, a)
}

pub fn pin_wanted(a: &Action) -> Option<&crate::secret::Secret> {
    match a {
        Action::FaceConsent { pin, .. } if pin.is_empty() => None,
        _ => a.pin_asked(),
    }
}

pub fn set_basis_now(shell: &mut Shell, chain: &str, registry: &str, from_block: &str) -> Result<u64, crate::fault::Fault> {
    match set_basis(shell, chain, registry, from_block)? {
        audit::Basis::Saved(c) => Ok(c),
    }
}

pub use self::audit::basis_question;

pub fn basis_kept(shell: &mut Shell, chain: &str, registry: &str, from_block: &str) -> Result<u64, crate::fault::Fault> {
    let audit::Basis::Saved(c) = audit::basis_answered(shell, chain, registry, from_block)?;
    Ok(c)
}

pub fn apply_opened(shell: &mut Shell, a: Action, opened: crate::keybox::Opened) -> Applied {
    shell.opened = Some(opened);
    apply(shell, a)
}

fn vault(shell: &mut Shell, work: impl FnOnce() -> Result<crate::task::Vault, crate::fault::Fault> + Send + 'static) -> Applied {
    match shell.tasks.spawn(Kind::Vault, move || work().map(Done::Vault)) {
        Spawned::Started => Applied::Started(Kind::Vault),
        Spawned::InFlight => Applied::Refused(Kind::Vault),
    }
}

pub fn vault_landed(shell: &mut Shell, got: Result<crate::task::Vault, crate::fault::Fault>) -> Applied {
    use crate::task::Vault;
    match got {
        Ok(Vault::Opened) => {
            shell.after_unlock();
            if let Some(f) = crate::keybox::take_reseal_trouble() {
                return shell.trouble(f);
            }
            Applied::Unlocked
        }
        Ok(Vault::Changed) => {
            shell.after_unlock();
            Applied::PinChanged
        }
        Ok(Vault::Recovered) => {
            shell.after_unlock();
            Applied::Recovered
        }
        Ok(Vault::Gate(a)) => {
            shell.reread_vault();
            if shell.lock_pending {
                return shell.trouble(crate::fault::Fault::known(crate::fault::Known::Locked, String::new()));
            }
            if let Some(k) = held_back(shell, &a) {
                return shell.trouble(crate::fault::Fault::known(k, String::new()));
            }
            body(shell, *a)
        }
        Ok(Vault::PrimarySet { id }) => {
            shell.rekeying = false;
            shell.unload();
            shell.after_unlock();
            Applied::PrimarySet { id }
        }
        Ok(Vault::Restored(done)) => {
            shell.rekeying = false;
            shell.unload();
            shell.after_unlock();
            shell.set_aside.extend(done.aside.iter().cloned());
            Applied::BackupRestored(done)
        }
        Ok(Vault::Identity { row, restored, made, was, lands, unwritten }) => identity_landed(shell, row, restored, made, was, lands, unwritten),
        Err(f) => {
            shell.rekeying = false;
            shell.new_label = None;
            after_vault_shut(shell);
            shell.trouble(f)
        }
    }
}

fn busy_for_rekey(shell: &Shell) -> Option<crate::fault::Fault> {
    let others: Vec<Kind> = shell.tasks.flying().into_iter().filter(|k| k.writes_local()).collect();
    (!others.is_empty()).then(|| {
        crate::fault::Fault::known(crate::fault::Known::BusyForRekey, others.iter().map(|k| k.as_str()).collect::<Vec<_>>().join(" "))
    })
}

pub fn apply_settled(shell: &mut Shell, a: Action) -> Applied {
    let first = apply(shell, a);
    if let Applied::Started(k) = first {
        if lands_said(k) {
            return said_settled(shell, k);
        }
    }
    if first == Applied::Started(Kind::Gate) {
        return gate_settled(shell);
    }
    if first != Applied::Started(Kind::Vault) {
        return first;
    }
    loop {
        if let Some(done) = shell.vault_said.take() {
            return done;
        }
        let finished = shell.tasks.finished_in_flight(Kind::Vault);
        shell.drain_hold();
        if shell.vault_said.is_none() {
            if finished && shell.tasks.in_flight(Kind::Vault) {
                return shell.trouble(crate::fault::Fault::known(crate::fault::Known::OutcomeLost, Kind::Vault.as_str().to_string()));
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}

pub fn wait_path(shell: &mut Shell, wait: crate::platform::Wait) -> crate::task::Spawned {
    shell.tasks.spawn(Kind::Path, move || wait().map(Done::Path))
}

pub fn lands_said(k: Kind) -> bool {
    crate::landing::goes_back(k, crate::landing::Back::Said)
}

pub fn landed(shell: &mut Shell, k: Kind, got: Result<Done, crate::fault::Fault>) -> Applied {
    let lost = |shell: &mut Shell| shell.trouble(crate::fault::Fault::known(crate::fault::Known::OutcomeLost, k.as_str().to_string()));
    match (k, got) {
        (Kind::Gas, got) => gas_landed(shell, got),
        (Kind::Seat, got) => seat_landed(shell, got),
        (Kind::Genesis, Ok(Done::GenesisAsked(r))) => genesis::landed(shell, r),
        (Kind::Migrate, Ok(Done::Copied { old, root })) => match migrate_landed(shell, &old, &root) {
            Ok(root) => Applied::Migrated { root },
            Err(f) => shell.trouble(f),
        },
        (_, Err(f)) => shell.trouble(f),
        (_, Ok(_)) => lost(shell),
    }
}

fn gate_settled(shell: &mut Shell) -> Applied {
    shell.gate_said = None;
    loop {
        if let Some(done) = shell.gate_said.take() {
            if done != Applied::Started(Kind::Gate) {
                return done;
            }
        }
        let finished = shell.tasks.finished_in_flight(Kind::Gate);
        let got = shell.drain_at(0.0);
        if let Some(f) = got.iter().filter(|o| o.kind == Kind::Gate && !o.stale).find_map(|o| o.result.as_ref().err()) {
            return Applied::Trouble(f.clone());
        }
        shell.keep_back(got);
        if shell.gate_said.is_none() {
            if (finished && shell.tasks.in_flight(Kind::Gate)) || !shell.tasks.in_flight(Kind::Gate) {
                return shell.trouble(crate::fault::Fault::known(crate::fault::Known::OutcomeLost, Kind::Gate.as_str().to_string()));
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}

fn said_settled(shell: &mut Shell, k: Kind) -> Applied {
    loop {
        if let Some(done) = shell.said.remove(&k) {
            if done != Applied::Started(k) {
                return done;
            }
        }
        let finished = shell.tasks.finished_in_flight(k);
        shell.drain_hold();
        if !shell.said.contains_key(&k) {
            if (finished && shell.tasks.in_flight(k)) || !shell.tasks.in_flight(k) {
                return shell.trouble(crate::fault::Fault::known(crate::fault::Known::OutcomeLost, k.as_str().to_string()));
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}

pub fn gas_landed(shell: &mut Shell, got: Result<Done, crate::fault::Fault>) -> Applied {
    if got.is_err() {
        shell.fees_left.clear();
    }
    match got {
        Ok(Done::Gas { count, gas, calldata, fees, fees_left, head_time, lane }) => {
            if let Some(t) = head_time {
                shell.note_chain_time(t);
            }
            shell.gas = Some((count, gas));
            shell.gas_lane = Some(lane);
            shell.fees = Some(fees);
            shell.fees_left = fees_left;
            Applied::Gas { count, gas, calldata }
        }
        Ok(_) => shell.trouble(crate::fault::Fault::known(crate::fault::Known::OutcomeLost, Kind::Gas.as_str().to_string())),
        Err(f) => {
            shell.gas = None;
            shell.gas_lane = None;
            shell.fees = None;
            shell.trouble(f)
        }
    }
}

fn update_dir() -> Result<std::path::PathBuf, crate::fault::Fault> {
    Ok(crate::update::dir_in(&crate::home::machine_dir()?))
}

fn update_check(shell: &mut Shell) -> Applied {
    if !crate::update::may_go(shell.update.auto) {
        return Applied::Update(crate::update::Did::Nothing);
    }
    if shell.tasks.in_flight(Kind::UpdateFetch) || shell.tasks.in_flight(Kind::UpdateCheck) {
        return Applied::Refused(Kind::UpdateCheck);
    }
    let dir = match update_dir() {
        Ok(d) => d,
        Err(f) => return shell.trouble(f),
    };
    let (src, here, takes_small, stop) = (crate::update::source(), crate::update::here(), shell.machine.takes_small(), shell.update.fresh_stop());
    match shell.tasks.spawn(Kind::UpdateCheck, move || {
        let got = crate::update::check(&src, here, takes_small, &stop, &crate::update::name_here);
        let at = crate::when::wall_secs();
        crate::update::note_checked(&dir, at);
        Ok(Done::Updated(Box::new(crate::update::Landed::Checked { at, got })))
    }) {
        Spawned::Started => Applied::Started(Kind::UpdateCheck),
        Spawned::InFlight => Applied::Refused(Kind::UpdateCheck),
    }
}

pub fn update_fetch_of(shell: &mut Shell, release: crate::update::Release) -> Applied {
    if !crate::update::may_go(shell.update.auto) {
        return Applied::Update(crate::update::Did::Nothing);
    }
    let dir = match update_dir() {
        Ok(d) => d,
        Err(f) => return shell.trouble(f),
    };
    if shell.tasks.in_flight(Kind::UpdateFetch) {
        return Applied::Refused(Kind::UpdateFetch);
    }
    let (src, stop, rel) = (crate::update::source(), shell.update.fresh_stop(), release.clone());
    match shell.tasks.spawn(Kind::UpdateFetch, move || {
        let count = |done: u64, total: u64| crate::task::count(Kind::UpdateFetch, done >> 10, total >> 10);
        let stage = |at: u8| crate::task::stage_at(Kind::UpdateFetch, at);
        let got = crate::update::fetch(&src, &rel, &dir, &stop, &count, &stage);
        Ok(Done::Updated(Box::new(crate::update::Landed::Fetched { release: rel, got })))
    }) {
        Spawned::Started => {
            shell.update.phase = crate::update::Phase::Fetching(release);
            Applied::Started(Kind::UpdateFetch)
        }
        Spawned::InFlight => Applied::Refused(Kind::UpdateFetch),
    }
}

fn update_fetch(shell: &mut Shell) -> Applied {
    match shell.update.release().cloned() {
        Some(r) if !matches!(shell.update.phase, crate::update::Phase::Fetching(_)) => update_fetch_of(shell, r),
        _ => Applied::Update(crate::update::Did::Nothing),
    }
}

fn update_open(shell: &mut Shell) -> Applied {
    let (path, did) = match shell.update.phase.clone() {
        crate::update::Phase::Ready(r) => (r.path.clone(), crate::update::open_checked(&r, &crate::update::opener())),
        crate::update::Phase::Summed(r) => (r.path.clone(), crate::update::open_summed(&r, &crate::update::opener())),
        _ => return Applied::Update(crate::update::Did::Nothing),
    };
    match &did {
        crate::update::Did::Unmatched(_) => {
            if let Some(dir) = path.parent() {
                crate::update::clear(dir);
            }
            shell.update.phase = crate::update::Phase::Unknown;
        }
        crate::update::Did::Nothing => return Applied::Update(crate::update::Did::Shown(path.display().to_string())),
        _ => {}
    }
    Applied::Update(did)
}

pub fn behind(shell: &mut Shell, kind: Kind, work: impl FnOnce() -> Result<Done, crate::fault::Fault> + Send + 'static) -> Spawned {
    shell.tasks.spawn(kind, work)
}

fn body(shell: &mut Shell, a: Action) -> Applied {
    if a.writes_ledger() {
        if let Some(s) = shell.unfetched.as_ref() {
            return shell.trouble(crate::restorex::fault(s));
        }
    }
    if a.takes_turn() {
        if let Err(f) = shell.take_turn() {
            return shell.trouble(f);
        }
    }
    match a {
        Action::Show(p) => {
            shell.page = p;
            Applied::Shown(p)
        }
        Action::SelfCheck => {
            match shell.tasks.spawn(Kind::SelfCheck, || crate::probe::run().map(Done::Check)) {
                Spawned::Started => Applied::Started(Kind::SelfCheck),
                Spawned::InFlight => Applied::Refused(Kind::SelfCheck),
            }
        }
        Action::Measure => match remeasure(shell) {
            None => shell.trouble(crate::fault::Fault::known(crate::fault::Known::NoHome, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::Tail001).to_string()))),
            Some(Spawned::Started) => Applied::Started(Kind::Archive),
            Some(Spawned::InFlight) => Applied::Refused(Kind::Archive),
        },
        Action::Quit => {
            for w in shell.words.iter_mut().flatten() {
                w.clear();
            }
            shell.words = None;
            shell.new_words = None;
            shell.door_off = true;
            shell.door_sync();
            Applied::Stopped(shell.tasks.shutdown())
        }

        Action::SwitchRole { to } => match switch_role(shell, to) {
            Ok(a) => a,
            Err(f) => shell.trouble(f),
        },
        Action::ReadIdentities => match crate::register::view() {
            Ok(r) => {
                let n = r.rows.len();
                shell.seat_identities(Some(r));
                Applied::Identities(n)
            }
            Err(f) => shell.trouble(f),
        },
        Action::NewIdentity => match crate::identity::fresh() {
            Ok(f) => {
                shell.new_words = Some(f);
                Applied::FreshWords
            }
            Err(f) => shell.trouble(f),
        },
        Action::ConfirmIdentity { answers, label, network } => match confirm_identity(shell, &answers, &label, &network) {
            Ok(started) => started,
            Err(f) => shell.trouble(f),
        },
        Action::DropFresh => {
            shell.new_words = None;
            Applied::FreshDropped
        }
        Action::ImportIdentity { form, seat, label, network } => match import_identity(shell, form, seat, &label, &network) {
            Ok(started) => started,
            Err(f) => shell.trouble(f),
        },
        Action::SwitchIdentity { id } => switch_identity(shell, &id),
        Action::NameIdentity { id, label } => match name_identity(shell, &id, &label) {
            Ok(row) => Applied::IdentityNamed { id: row.id, label: row.label },
            Err(f) => shell.trouble(f),
        },
        Action::DeleteIdentity { id, pin: _ } => match delete_identity(shell, &id) {
            Ok(id) => Applied::IdentityDeleted { id },
            Err(f) => shell.trouble(f),
        },
        Action::SetPin { pin, again } => {
            if let Err(f) = same_twice(&pin, &again) {
                return shell.trouble(f);
            }
            vault(shell, move || {
                if crate::keybox::pin_trouble(pin.expose()).is_none()
                    && matches!(crate::keybox::state()?, crate::keybox::State::Absent)
                {
                    let (n, at) = crate::local::set_aside_sealed()?;
                    if n > 0 {
                        crate::local::note_trouble(crate::local::set_aside_said(n, at.as_deref()));
                    }
                }
                crate::keybox::set_pin(pin.expose()).map(|_| crate::task::Vault::Opened)
            })
        }
        Action::Unlock { pin } => vault(shell, move || {
            crate::keybox::unlock(pin.expose())?;
            crate::local::after_open();
            Ok(crate::task::Vault::Opened)
        }),
        Action::Reseal { pin } => vault(shell, move || {
            crate::keybox::reseal(pin.expose())?;
            crate::local::after_open();
            Ok(crate::task::Vault::Opened)
        }),
        Action::ResetEmptyKeybox => match crate::keybox::reset_empty() {
            Ok(()) => {
                shell.after_lock();
                Applied::KeyboxReset
            }
            Err(f) => shell.trouble(f),
        },
        Action::SetMachineAside => set_machine_aside(shell),
        Action::Lock => {
            if shell.tasks.flying().into_iter().any(|k| k.writes_local()) {
                shell.begin_lock();
            } else {
                crate::keybox::lock();
                shell.after_lock();
            }
            Applied::LockedUp
        }
        Action::ChangePin { old, pin, again } => {
            if let Err(f) = same_twice(&pin, &again) {
                return shell.trouble(f);
            }
            vault(shell, move || crate::keybox::change_pin(old.expose(), pin.expose()).map(|_| crate::task::Vault::Changed))
        }
        Action::RecoverWords { words, pin, again } => {
            if let Err(f) = same_twice(&pin, &again) {
                return shell.trouble(f);
            }
            let fresh = match crate::identity::from_words(words.expose()) {
                Ok(f) => f,
                Err(f) => return shell.trouble(f),
            };
            vault(shell, move || {
                crate::identity::recover_with(&fresh, pin.expose())?;
                crate::local::after_open();
                Ok(crate::task::Vault::Recovered)
            })
        }
        Action::RecoverKeystore { path, password, pin, again } => {
            if let Err(f) = same_twice(&pin, &again) {
                return shell.trouble(f);
            }
            let bytes = match std::fs::read(&path) {
                Ok(b) => b,
                Err(e) => return shell.trouble(crate::fault::classify(&e, &path)),
            };
            vault(shell, move || {
                let secret = crate::keystore::decrypt_typed(&bytes, &password)?;
                crate::key::recover_with(&secret, pin.expose())?;
                crate::local::after_open();
                Ok(crate::task::Vault::Recovered)
            })
        }
        Action::RevealWords { pin: _ } => match reveal_words(shell) {
            Ok(()) => Applied::WordsShown,
            Err(f) => {
                after_vault_shut(shell);
                shell.trouble(f)
            }
        },
        Action::HideWords => {
            for w in shell.words.iter_mut().flatten() {
                w.clear();
            }
            shell.words = None;
            Applied::WordsHidden
        }
        Action::ChooseNetwork { name } => match choose_network(shell, &name) {
            Ok(filled) => Applied::NetworkChosen { name, filled },
            Err(f) => shell.trouble(f),
        },
        Action::SetAutoLock { on, secs } => match set_auto_lock(shell, on, secs) {
            Ok((on, secs)) => Applied::AutoLockSet { on, secs },
            Err(f) => shell.trouble(f),
        },
        Action::SetPrimary { id, pin } => {
            if let Some(f) = busy_for_rekey(shell) {
                return shell.trouble(f);
            }
            let started = vault(shell, move || {
                crate::keybox::unlock(pin.expose())?;
                crate::rekey::set_primary(&id, pin.expose())?;
                Ok(crate::task::Vault::PrimarySet { id })
            });
            shell.rekeying = started == Applied::Started(Kind::Vault);
            started
        }
        Action::ExportBackup { pin: _, password, again, dir } => match export_backup(shell, password, &again, &dir) {
            Ok(Spawned::Started) => Applied::Started(Kind::Backup),
            Ok(Spawned::InFlight) => Applied::Refused(Kind::Backup),
            Err(f) => shell.trouble(f),
        },
        Action::Peek { ask } => match shell.tasks.spawn(Kind::Peek, move || {
            let got = crate::peekx::read(&ask);
            Ok(Done::Peeked(Box::new((ask, got))))
        }) {
            Spawned::Started => Applied::Started(Kind::Peek),
            Spawned::InFlight => Applied::Refused(Kind::Peek),
        },
        Action::PeekBackup { path, password } => {
            match shell.tasks.spawn(Kind::Backup, move || crate::backup::peek(std::path::Path::new(&path), password.expose()).map(|s| Done::BackupSeen { path, summary: s })) {
                Spawned::Started => Applied::Started(Kind::Backup),
                Spawned::InFlight => Applied::Refused(Kind::Backup),
            }
        }
        Action::RestoreBackup { path, password, how } => {
            if let RestoreHow::Locked { pin, again } = &how {
                if let Err(f) = same_twice(pin, again) {
                    return shell.trouble(f);
                }
                if let Some(t) = crate::keybox::pin_trouble(pin.expose()) {
                    return shell.trouble(crate::fault::Fault::known(crate::fault::Known::PinShape, t.as_str().to_string()));
                }
            }
            if let Some(f) = busy_for_rekey(shell) {
                return shell.trouble(f);
            }
            let started = vault(shell, move || {
                let at = std::path::Path::new(&path);
                let done = match &how {
                    RestoreHow::FirstRun => crate::backup::restore(at, password.expose(), crate::backup::From::FirstRun),
                    RestoreHow::Settings { pin } => crate::keybox::unlock(pin.expose())
                        .and_then(|_| crate::backup::restore(at, password.expose(), crate::backup::From::Settings(pin.expose()))),
                    RestoreHow::Locked { pin, .. } => crate::backup::restore(at, password.expose(), crate::backup::From::Locked(pin.expose())),
                };
                Ok(crate::task::Vault::Restored(done?))
            });
            shell.rekeying = started == Applied::Started(Kind::Vault);
            started
        }
        Action::Resume => Applied::Resumed(resume(shell)),
        Action::Desk(ask) => crate::desk_door::apply(shell, ask),
        Action::CatchUp => catch_up(shell),
        Action::BackupKey { pin: _, password, again, dir } => match backup_key(shell, password, &again, &dir) {
            Ok(Spawned::Started) => Applied::Started(Kind::Keystore),
            Ok(Spawned::InFlight) => Applied::Refused(Kind::Keystore),
            Err(f) => shell.trouble(f),
        },
        Action::OpenHome { root } => match open_home(shell, &root) {
            Ok(mode) => Applied::Homed { root, mode },
            Err(f) => shell.trouble(f),
        },
        Action::ChangeHome { root } => match change_home(shell, &root) {
            Ok(mode) => Applied::Homed { root, mode },
            Err(f) => shell.trouble(f),
        },
        Action::TakeWriter => match take_writer(shell) {
            Ok((root, mode)) => Applied::Homed { root, mode },
            Err(f) => shell.trouble(f),
        },
        Action::MigrateHome { to } => migrate_begin(shell, &to),
        Action::SetCap { bytes } => match set_cap(shell, bytes) {
            Ok(n) => Applied::Capped(n),
            Err(f) => shell.trouble(f),
        },

        Action::Reconcile => {
            let Some(root) = shell.home.as_ref().map(|h| h.root().to_path_buf()) else {
                return shell.trouble(crate::fault::Fault::known(
                    crate::fault::Known::NoHome,
                    String::new(),
                ));
            };
            match shell.tasks.spawn(Kind::Reconcile, move || reconcile(&root)) {
                Spawned::Started => Applied::Started(Kind::Reconcile),
                Spawned::InFlight => Applied::Refused(Kind::Reconcile),
            }
        }
        Action::ReadChain => {
            let eps = shell.endpoints.clone();
            let Some(who) = shell.anchor else {
                return shell.trouble(crate::fault::Fault::known(
                    crate::fault::Known::KeychainMissing,
                    crate::lang::both_of(|| crate::lang::t(crate::lang::Key::Tail002).to_string()),
                ));
            };
            let chain = shell.settings.chain_id();
            match shell.tasks.spawn(Kind::Chain, move || read_chain(&eps, &who, chain))
            {
                Spawned::Started => Applied::Started(Kind::Chain),
                Spawned::InFlight => Applied::Refused(Kind::Chain),
            }
        }
        Action::SetEndpoints { specs } => match set_endpoints(shell, &specs) {
            Ok(n) => Applied::Endpoints(n),
            Err(f) => shell.trouble(f),
        },
        Action::SetLogAsks { n } => match set_log_asks(shell, n) {
            Ok(n) => Applied::LogAsks(n),
            Err(f) => shell.trouble(f),
        },
        Action::SetRestMode { on } => match set_rest_mode(shell, on) {
            Ok(on) => Applied::RestMode(on),
            Err(f) => shell.trouble(f),
        },
        Action::AddRest { chain, base, key } => match add_rest(shell, &chain, &base, &key) {
            Ok(rest::Added::Row(base)) => Applied::RestAdded { base },
            Ok(rest::Added::Keyed(base)) => Applied::RestKeyed { base },
            Err(f) => shell.trouble(f),
        },
        Action::RemoveRest { chain, base } => match remove_rest(shell, &chain, &base) {
            Ok(left) => Applied::RestRemoved { left },
            Err(f) => shell.trouble(f),
        },
        Action::AddLogIndex { chain, url } => match archive::add_log_index(shell, &chain, &url) {
            Ok((url, added)) => Applied::LogIndexAdded { url, added },
            Err(f) => shell.trouble(f),
        },
        Action::RemoveLogIndex { chain, url } => match archive::remove_log_index(shell, &chain, &url) {
            Ok(left) => Applied::LogIndexRemoved { left },
            Err(f) => shell.trouble(f),
        },
        Action::AddChain { name, chain, from_block, nodes, rest, log_indexes, index_cleared, registry, revocations, book } => {
            let cells = chain::Cells { name: &name, chain: &chain, from_block: &from_block, nodes: &nodes, rest: &rest, log_indexes: &log_indexes, registry: &registry, revocations: &revocations, book: &book };
            match chain::add_chain(shell, &cells, index_cleared) {
                Ok(Spawned::Started) => Applied::Started(Kind::ChainCheck),
                Ok(Spawned::InFlight) => Applied::Refused(Kind::ChainCheck),
                Err(f) => shell.trouble(f),
            }
        }
        Action::ChooseChain { name, chain, from_block, nodes, rest, log_indexes, index_cleared, registry, revocations, book } => {
            let cells = chain::Cells { name: &name, chain: &chain, from_block: &from_block, nodes: &nodes, rest: &rest, log_indexes: &log_indexes, registry: &registry, revocations: &revocations, book: &book };
            match chain::choose_chain(shell, &cells, index_cleared) {
                Ok(Spawned::Started) => Applied::Started(Kind::ChainCheck),
                Ok(Spawned::InFlight) => Applied::Refused(Kind::ChainCheck),
                Err(f) => shell.trouble(f),
            }
        }
        Action::CheckChain { name, chain, from_block, nodes, rest, log_indexes, registry, revocations, book } => {
            let cells = chain::Cells { name: &name, chain: &chain, from_block: &from_block, nodes: &nodes, rest: &rest, log_indexes: &log_indexes, registry: &registry, revocations: &revocations, book: &book };
            match chain::test_chain(shell, &cells) {
                Ok(Spawned::Started) => Applied::Started(Kind::ChainCheck),
                Ok(Spawned::InFlight) => Applied::Refused(Kind::ChainCheck),
                Err(f) => shell.trouble(f),
            }
        }
        Action::ListChains => Applied::ChainsListed(shell.settings.chains.len()),
        Action::RemoveChain { chain } => match chain::remove_chain(shell, &chain) {
            Ok(chain) => Applied::ChainRemoved { chain },
            Err(f) => shell.trouble(f),
        },
        Action::ReadChainGas => {
            let Some(who) = shell.anchor else {
                return shell.trouble(crate::fault::Fault::known(crate::fault::Known::KeychainMissing, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::Tail002).to_string())));
            };
            let write = shell.settings.chain_id();
            let chains: Vec<(u64, Vec<String>)> = shell.settings.chains.iter().filter(|c| Some(c.chain_id) != write).map(|c| (c.chain_id, chain::check_nodes(shell, c))).collect();
            let turn = shell.chain_gas.begin();
            match shell.tasks.spawn(Kind::ChainGas, move || Ok(crate::chainpages::read_gas(chains, who, turn))) {
                Spawned::Started => Applied::Started(Kind::ChainGas),
                Spawned::InFlight => Applied::Refused(Kind::ChainGas),
            }
        }
        Action::ReadChains => match chain::read_chains(shell) {
            Ok(Spawned::Started) => Applied::Started(Kind::ChainReads),
            Ok(Spawned::InFlight) => Applied::Refused(Kind::ChainReads),
            Err(f) => shell.trouble(f),
        },

        Action::Genesis { statement } => genesis::asked_first(shell, statement),
        Action::ReadLedger => {
            let Some(root) = shell.home.as_ref().map(|h| h.root().to_path_buf()) else {
                return shell.trouble(crate::fault::Fault::known(
                    crate::fault::Known::NoHome,
                    crate::lang::both_of(|| crate::lang::t(crate::lang::Key::Tail003).to_string()),
                ));
            };
            let report = shell.audit.as_ref().map(|a| a.report.clone());
            let remembered = shell.remembered.clone();
            let wall = (shell.clock)();
            let queue = shell.queue.clone();
            let mine = shell.anchor;
            let r#gen = shell.rows_gen;
            let fragment = shell.audit.as_ref().map(|a| a.fragment.clone());
            let rows_of = (queue.clone(), mine);
            match shell.tasks.spawn(Kind::Ledger, move || {
                let home = crate::home::Home::open(&root)?;
                let ledger = home.ledger()?;
                let survey = ledger.survey()?;
                let mut t = crate::ledgerx::table_remembering(&survey, report.as_ref(), &queue, remembered.as_ref(), wall)?;
                let pile = ledger.pile_of(survey)?;
                let handed = crate::succeedx::handed_over(&pile.items, mine);
                if let Some(f) = &fragment {
                    crate::ledgerx::stamp(&mut t.rows, &pile.items, f);
                }
                let places = galeed_seal::queue::places_of(&pile.items);
                Ok(Done::Ledger { rows: t.rows, strays: t.strays, handed, places, r#gen })
            }) {
                Spawned::Started => {
                    shell.rows_of = Some(rows_of);
                    Applied::Started(Kind::Ledger)
                }
                Spawned::InFlight => Applied::Refused(Kind::Ledger),
            }
        }
        Action::OpenEntry { id } => match open_entry(shell, &id) {
            Ok((id, n)) => Applied::Opened { id, bytes: n },
            Err(f) => shell.trouble(f),
        },
        Action::Annotate { subject, note_md } => match annotate(shell, &subject, &note_md) {
            Ok(id) => Applied::Annotated(id),
            Err(f) => shell.trouble(f),
        },
        Action::Audit => match start_audit(shell) {
            Ok(s) => match s {
                Spawned::Started => Applied::Started(Kind::Audit),
                Spawned::InFlight => Applied::Refused(Kind::Audit),
            },
            Err(f) => shell.trouble(f),
        },
        Action::SetAuditEvery { secs } => {
            match shell.commit_settings(|s| s.audit_every = secs) {
                Ok(()) => Applied::Every(secs),
                Err(f) => shell.trouble(f),
            }
        }
        Action::SetAutoAnchor { on } => match shell.commit_settings(|s| s.auto_anchor = on) {
            Ok(()) => Applied::AutoAnchor(on),
            Err(f) => shell.trouble(f),
        },
        Action::EstimateGas { count } => match gas_ask(shell, count) {
            Ok(ask) => match shell.tasks.spawn(Kind::Gas, move || estimate_on(ask)) {
                Spawned::Started => {
                    shell.gas = None;
                    shell.gas_lane = None;
                    shell.fees = None;
                    shell.said.remove(&Kind::Gas);
                    shell.gas_asked = Some(shell.gas_epoch);
                    Applied::Started(Kind::Gas)
                }
                Spawned::InFlight => Applied::Refused(Kind::Gas),
            },
            Err(f) => {
                shell.gas = None;
                shell.gas_lane = None;
                shell.fees = None;
                shell.trouble(f)
            }
        },
        Action::SendBatch { count } => match send_batch(shell, count) {
            Ok(s) => match s {
                Spawned::Started => Applied::Started(Kind::Anchor),
                Spawned::InFlight => Applied::Refused(Kind::Anchor),
            },
            Err(f) => shell.trouble(f),
        },
        Action::BumpFee { tx, cap } => match bump_batch(shell, &tx, cap) {
            Ok(s) => match s {
                Spawned::Started => Applied::Started(Kind::Anchor),
                Spawned::InFlight => Applied::Refused(Kind::Anchor),
            },
            Err(f) => shell.trouble(f),
        },

        Action::QueueEntry { id } => match queue_entry(shell, &id) {
            Ok((id, q)) => Applied::Queued { id, queued: q.queued, next: q.next },
            Err(f) => shell.trouble(f),
        },

        Action::SetLang { lang } => match set_lang(shell, lang) {
            Ok(l) => Applied::Spoken(l),
            Err(f) => shell.trouble(f),
        },
        Action::SetZone { zone } => match set_zone(shell, zone) {
            Ok(z) => Applied::Zoned(z),
            Err(f) => shell.trouble(f),
        },
        Action::SetAppearance { appearance } => match set_appearance(shell, &appearance) {
            Ok(a) => Applied::Appeared(a),
            Err(f) => shell.trouble(f),
        },
        Action::SetProxy { choice } => match set_proxy(shell, &choice) {
            Ok(c) => Applied::ProxySet(c),
            Err(f) => shell.trouble(f),
        },
        Action::ReadCliPath => {
            let s = cli_path_now();
            shell.cli_path = Some(s.clone());
            shell.ai_config = cli_beside().filter(|_| !matches!(s, galeed_os::cli_path::State::Unsupported(_))).map(|cli| ai_config(&cli, crate::platform::data_named().as_deref()));
            Applied::CliPathRead(s)
        }
        Action::SetCliPath { on } => match crate::action::cli_beside() {
            Some(cli) => match shell.tasks.spawn(Kind::CliPath, move || cli_path_set(&cli, on)) {
                Spawned::Started => Applied::Started(Kind::CliPath),
                Spawned::InFlight => Applied::Refused(Kind::CliPath),
            },
            None => shell.trouble(crate::fault::Fault::known(crate::fault::Known::CliPathUnsupported, String::new())),
        },
        Action::SetCliDesktop { on } => {
            if shell.machine.cli_path() == crate::machine::CliPath::Alone {
                return shell.trouble(crate::fault::Fault::known(crate::fault::Known::CliAloneOn, String::new()));
            }
            match crate::machine::update(|m| m.cli_desktop = on) {
                Ok(m) => {
                    shell.machine = m;
                    Applied::CliDesktopSet(on)
                }
                Err(f) => shell.trouble(f),
            }
        }
        Action::CheckUpdate => update_check(shell),
        Action::FetchUpdate => update_fetch(shell),
        Action::CancelUpdate => {
            shell.update.stop.store(true, std::sync::atomic::Ordering::SeqCst);
            Applied::Update(crate::update::Did::Cancelled)
        }
        Action::OpenUpdate => update_open(shell),
        Action::SetUpdateCheck { on } => match crate::own::update_check_set(on) {
            Ok(m) => {
                shell.machine = m;
                Applied::Update(crate::update::Did::CheckSet(on))
            }
            Err(f) => shell.trouble(f),
        },
        Action::SetUpdateFetch { on } => match crate::machine::update(|m| m.update_fetch = on) {
            Ok(m) => {
                shell.machine = m;
                Applied::Update(crate::update::Did::FetchSet(on))
            }
            Err(f) => shell.trouble(f),
        },
        Action::SetUpdateSmall { on } => {
            let was = shell.machine.takes_small();
            match crate::machine::update(|m| m.update_small = Some(on)) {
                Ok(m) => {
                    shell.machine = m;
                    if was != on {
                        let checking = shell.tasks.in_flight(Kind::UpdateCheck);
                        shell.update.relined(on, checking);
                        shell.sweep_update();
                    }
                    Applied::Update(crate::update::Did::SmallSet(on))
                }
                Err(f) => shell.trouble(f),
            }
        }
        Action::SetCliAlone { lasts, .. } => match cli_alone_on(shell, lasts) {
            Ok(expires) => Applied::CliAloneSet(Some(expires)),
            Err(f) => shell.trouble(f),
        },
        Action::CliAloneOff => match cli_alone_off(shell) {
            Ok(()) => Applied::CliAloneSet(None),
            Err(f) => shell.trouble(f),
        },
        Action::FaceConsent { identity, role, .. } => match face::face_consent(shell, &identity, &role) {
            Ok(text) => Applied::Consented { text },
            Err(f) => shell.trouble(f),
        },
        Action::CliPassAdd { note, .. } => match cli_pass_add(shell, &note) {
            Ok((pass, row)) => Applied::CliPassAdded { pass, row },
            Err(f) => shell.trouble(f),
        },
        Action::CliPassDrop { tag } => match cli_pass_drop(shell, &tag) {
            Ok(()) => Applied::CliPassDropped { tag },
            Err(f) => shell.trouble(f),
        },
        Action::SetCliAnchor { to } => match crate::machine::update(|m| m.cli_anchor = to) {
            Ok(m) => {
                shell.machine = m;
                Applied::CliAnchorSet(to)
            }
            Err(f) => shell.trouble(f),
        },
        Action::SendAsked { count } => match count {
            0 => shell.trouble(crate::fault::Fault::known(crate::fault::Known::QueueEmpty, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::Tail030).to_string()))),
            n => Applied::SendAsked { count: n },
        },
        Action::CheckTail { every } => match check_tail(shell, every) {
            Ok(Spawned::Started) => Applied::Started(Kind::Fetch),
            Ok(Spawned::InFlight) => Applied::Refused(Kind::Fetch),
            Err(f) => shell.trouble(f),
        },

        Action::Adopt { dir } => match adopt(shell, &dir) {
            Ok(a) => {
                Applied::AdoptedInPlace {
                    entries: a.sighting_entries,
                    linked: a.linked,
                    label: a.label,
                }
            }
            Err(f) => shell.trouble(f),
        },
    }
}



static LANDED_TAMPER: std::sync::OnceLock<fn(&std::path::Path)> = std::sync::OnceLock::new();

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Next {
    Send,
    Wait,
    Held,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Enqueued {
    pub queued: usize,
    pub next: Next,
}


use galeed_send::batch::Batch;

pub const ANCHOR_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

mod archive;
mod audit;
mod face;
mod genesis;
mod home;
mod identity;
pub use self::identity::seats_with_entries;
mod keys;
mod office;
mod ledger;
mod queue;
mod rest;
mod chain;
mod tail;
use self::archive::*;
use self::rest::*;
pub use self::rest::{add_refused, key_read_in};
pub use self::archive::log_index_refused;
use self::audit::*;
use self::genesis::*;
pub use self::genesis::count_turn;
pub use self::home::*;
pub use self::identity::*;
use self::keys::*;
use self::office::*;
pub use self::office::{follow_register, settle, Back, Followed, Seating};
use self::ledger::*;
pub use self::queue::*;
use self::tail::*;
pub use self::chain::{cells_of, chain_checked, custom_settle, record_of, Cells, Then};

pub fn cli_beside() -> Option<std::path::PathBuf> {
    galeed_os::cli_path::beside_this_program()
}

pub fn ai_config(cli: &std::path::Path, data: Option<&std::path::Path>) -> String {
    use galeed::json::Value;
    let o = |k: &str, v: Value| Value::Obj(vec![(k.to_string(), v)]);
    let mut server = vec![("command".to_string(), Value::Str(cli.display().to_string())), ("args".to_string(), Value::Arr(vec![Value::Str("mcp".to_string())]))];
    if let Some(d) = data {
        server.push(("env".to_string(), o(galeed_os::DATA_VAR, Value::Str(d.display().to_string()))));
    }
    let server = Value::Obj(server);
    String::from_utf8_lossy(&galeed::json::canon_bytes(&o("mcpServers", o("galeed", server)))).into_owned()
}

pub fn ai_config_with_pass(config: &str, pass: &str) -> Option<String> {
    use galeed::json::Value;
    let mut v = galeed::json::parse(config.as_bytes()).ok()?;
    let Value::Obj(top) = &mut v else { return None };
    let Value::Obj(servers) = &mut top.iter_mut().find(|(k, _)| k == "mcpServers")?.1 else { return None };
    let Value::Obj(server) = &mut servers.iter_mut().find(|(k, _)| k == "galeed")?.1 else { return None };
    let mut env = match server.iter().find(|(k, _)| k == "env") {
        Some((_, Value::Obj(e))) => e.clone(),
        _ => Vec::new(),
    };
    env.retain(|(k, _)| k != galeed_seal::credential::PASS_ENV);
    env.push((galeed_seal::credential::PASS_ENV.to_string(), Value::Str(pass.to_string())));
    server.retain(|(k, _)| k != "env");
    server.push(("env".to_string(), Value::Obj(env)));
    Some(String::from_utf8_lossy(&galeed::json::canon_bytes(&v)).into_owned())
}

fn cli_path_now() -> galeed_os::cli_path::State {
    match cli_beside() {
        Some(cli) => galeed_os::cli_path::state(&cli),
        None => galeed_os::cli_path::State::Unsupported(String::new()),
    }
}

fn cli_alone_on(shell: &mut Shell, lasts: crate::machine::Lasts) -> Result<Option<u64>, crate::fault::Fault> {
    if !lasts.ok() {
        return Err(crate::fault::Fault::known(crate::fault::Known::MachineShape, crate::machine::member::CLI_ALONE.to_string()));
    }
    let issued = crate::lastread::now_secs();
    let term = galeed_seal::credential::Term { issued, expires: lasts.expires(issued) };
    crate::keybox::issue_credential(term)?;
    match crate::machine::update(|m| m.cli_alone = Some(lasts)) {
        Ok(m) => shell.machine = m,
        Err(f) => {
            let _ = crate::keybox::drop_credential();
            return Err(f);
        }
    }
    shell.credential = Some(term);
    shell.passes.clear();
    Ok(term.expires)
}

fn cli_pass_add(shell: &mut Shell, note: &str) -> Result<(crate::secret::Secret, galeed_seal::credential::Row), crate::fault::Fault> {
    match crate::keybox::add_pass(note, crate::lastread::now_secs()) {
        Ok((pass, row)) => {
            shell.passes.push(row.clone());
            Ok((pass, row))
        }
        Err(f) => {
            match f.which() {
                Some(crate::fault::Known::CredentialExpired) => cli_alone_ended(shell, crate::fault::Known::CredentialExpired),
                Some(crate::fault::Known::CredentialShape) => cli_alone_ended(shell, crate::fault::Known::CredentialReclaimed),
                Some(crate::fault::Known::CredentialMissing) if shell.machine.cli_alone.is_some() => cli_alone_ended(shell, crate::fault::Known::CredentialMissing),
                _ => {}
            }
            Err(f)
        }
    }
}

fn cli_pass_drop(shell: &mut Shell, tag: &str) -> Result<(), crate::fault::Fault> {
    let done = crate::keybox::drop_pass(tag);
    shell.reread_credential();
    done
}

fn cli_alone_off(shell: &mut Shell) -> Result<(), crate::fault::Fault> {
    crate::keybox::drop_credential()?;
    shell.credential = None;
    shell.passes.clear();
    shell.machine = crate::machine::update(|m| m.cli_alone = None)?;
    Ok(())
}

pub fn cli_alone_ended(shell: &mut Shell, why: crate::fault::Known) {
    let had = match crate::keybox::drop_credential() {
        Ok(had) => had,
        Err(f) => {
            shell.faults.push(f);
            return;
        }
    };
    alone_ended(shell, why, had);
}

pub fn alone_ended(shell: &mut Shell, why: crate::fault::Known, had: bool) {
    shell.credential = None;
    shell.passes.clear();
    if shell.machine.cli_alone.is_none() && !had {
        return;
    }
    match crate::machine::update(|m| m.cli_alone = None) {
        Ok(m) => shell.machine = m,
        Err(f) => shell.faults.push(f),
    }
    shell.faults.push(crate::fault::Fault::known(why, crate::places::credential_file()));
}

fn cli_path_set(cli: &std::path::Path, on: bool) -> Result<Done, crate::fault::Fault> {
    use crate::fault::{Fault, Known};
    use galeed_os::cli_path::{disable, enable, Refused};
    let got = if on { enable(cli) } else { disable(cli) };
    got.map(Done::CliPath).map_err(|r| match r {
        Refused::Taken(what) => Fault::known(Known::CliPathTaken, what),
        Refused::Cancelled => Fault::known(Known::CliPathCancelled, String::new()),
        Refused::NotAllowed(said) => Fault::known(Known::CliPathNotAllowed, said),
        Refused::Unsupported(why) => Fault::known(Known::CliPathUnsupported, why),
        Refused::TooLong(n) => Fault::known(Known::CliPathNotAllowed, crate::lang::both_of(|| crate::lang::fill1(crate::lang::Key::TailCliPathTooLong, &n.to_string()))),
    })
}

#[cfg(test)]
mod ai_config_tests {
    #[test]
    fn the_config_copied_carries_the_key_just_made() {
        use galeed::json::Value;
        let base = super::ai_config(std::path::Path::new("/opt/galeed/bin/galeed"), None);
        let with = super::ai_config_with_pass(&base, "glp_test").expect("in shape");
        let v = galeed::json::parse(with.as_bytes()).expect("json");
        let server = v.member("mcpServers").and_then(|m| m.member("galeed")).expect("the server");
        assert_eq!(server.member("env").and_then(|e| e.member(galeed_seal::credential::PASS_ENV)), Some(&Value::Str("glp_test".into())));
        assert_eq!(server.member("command"), Some(&Value::Str("/opt/galeed/bin/galeed".into())));
        assert_eq!(server.member("args"), Some(&Value::Arr(vec![Value::Str("mcp".into())])));
        let mut back = galeed::json::parse(with.as_bytes()).expect("json");
        if let Value::Obj(top) = &mut back {
            if let Some((_, Value::Obj(servers))) = top.iter_mut().find(|(k, _)| k == "mcpServers") {
                if let Some((_, Value::Obj(s))) = servers.iter_mut().find(|(k, _)| k == "galeed") {
                    s.retain(|(k, _)| k != "env");
                }
            }
        }
        assert_eq!(String::from_utf8_lossy(&galeed::json::canon_bytes(&back)), base, "nothing else changed");
        assert!(super::ai_config_with_pass("not json", "glp_test").is_none());
        assert!(super::ai_config_with_pass(r#"{"mcpServers":{}}"#, "glp_test").is_none());
    }

    #[test]
    fn the_config_copied_carries_the_data_folder_this_window_was_given() {
        use galeed::json::Value;
        let cli = std::path::Path::new("/opt/galeed/bin/galeed");
        let data = std::env::temp_dir().join("gl-data-copied");
        let bare = super::ai_config(cli, None);
        let v = galeed::json::parse(bare.as_bytes()).expect("json");
        assert_eq!(v.member("mcpServers").and_then(|m| m.member("galeed")).and_then(|s| s.member("env")), None, "not given: no env, the config as before");
        let given = super::ai_config(cli, Some(&data));
        let v = galeed::json::parse(given.as_bytes()).expect("json");
        let server = v.member("mcpServers").and_then(|m| m.member("galeed")).expect("the server");
        assert_eq!(server.member("env").and_then(|e| e.member(galeed_os::DATA_VAR)), Some(&Value::Str(data.display().to_string())), "given: the same folder for the AI app's command line");
        assert_eq!(server.member("command"), Some(&Value::Str(cli.display().to_string())));
        let keyed = super::ai_config_with_pass(&given, "glp_test").expect("in shape");
        let v = galeed::json::parse(keyed.as_bytes()).expect("json");
        let env = v.member("mcpServers").and_then(|m| m.member("galeed")).and_then(|s| s.member("env")).expect("env");
        assert_eq!(env.member(galeed_os::DATA_VAR), Some(&Value::Str(data.display().to_string())), "a program key added keeps the data folder");
        assert_eq!(env.member(galeed_seal::credential::PASS_ENV), Some(&Value::Str("glp_test".into())));
        let again = super::ai_config_with_pass(&keyed, "glp_other").expect("in shape");
        let v = galeed::json::parse(again.as_bytes()).expect("json");
        let env = v.member("mcpServers").and_then(|m| m.member("galeed")).and_then(|s| s.member("env")).expect("env");
        assert_eq!(env.member(galeed_seal::credential::PASS_ENV), Some(&Value::Str("glp_other".into())), "a new key replaces the old one");
        assert_eq!(env.member(galeed_os::DATA_VAR), Some(&Value::Str(data.display().to_string())));
    }
}
