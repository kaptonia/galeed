use crate::lang::{t, Key};
use galeed_store::codes::Code;
use crate::local::Unread;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Next {
    Network,
    Stations,
    Passcode,
    Recover,
    Wait,
    Reread,
    Disk,
    File,
    Upgrade,
    Input,
    Seat,
    Settings,
    Funds,
    Retry,
    Other,
    OverAsks,
    Rewrite,
    AddFirst,
    FillGap,
    SignAgain,
}

impl Next {
    pub const ALL: [Next; 20] = [
        Next::Network,
        Next::Stations,
        Next::Passcode,
        Next::Recover,
        Next::Wait,
        Next::Reread,
        Next::Disk,
        Next::File,
        Next::Upgrade,
        Next::Input,
        Next::Seat,
        Next::Settings,
        Next::Funds,
        Next::Retry,
        Next::Other,
        Next::OverAsks,
        Next::Rewrite,
        Next::AddFirst,
        Next::FillGap,
        Next::SignAgain,
    ];

    pub const fn key(self) -> Key {
        match self {
            Next::Network => Key::FaultNextNetwork,
            Next::Stations => Key::FaultNextStations,
            Next::Passcode => Key::FaultNextPasscode,
            Next::Recover => Key::FaultNextRecover,
            Next::Wait => Key::FaultNextWait,
            Next::Reread => Key::FaultNextReread,
            Next::Disk => Key::FaultNextDisk,
            Next::File => Key::FaultNextFile,
            Next::Upgrade => Key::FaultNextUpgrade,
            Next::Input => Key::FaultNextInput,
            Next::Seat => Key::FaultNextSeat,
            Next::Settings => Key::FaultNextSettings,
            Next::Funds => Key::FaultNextFunds,
            Next::Retry => Key::FaultNextRetry,
            Next::Other => Key::FaultNextOther,
            Next::OverAsks => Key::FaultNextOverAsks,
            Next::Rewrite => Key::FaultNextRewrite,
            Next::AddFirst => Key::FaultNextAddFirst,
            Next::FillGap => Key::FaultNextNonceGap,
            Next::SignAgain => Key::FaultNextRequestGap,
        }
    }
}

macro_rules! names {
    ($($member:ident = $name:expr => $next:ident,)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
        pub enum Name {
            $($member,)*
        }

        impl Name {
            pub const ALL: &'static [Name] = &[$(Name::$member,)*];

            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Name::$member => $name,)*
                }
            }

            pub const fn next(self) -> Next {
                match self {
                    $(Name::$member => Next::$next,)*
                }
            }
        }
    };
}

names! {
    GreyBrokenChain = crate::state::GREY_BROKEN_CHAIN => Other,
    GreyPending = crate::state::GREY_PENDING => Wait,
    GreyHanded = crate::state::GREY_HANDED => Wait,
    GreyPenLooking = crate::state::GREY_PEN_LOOKING => Wait,
    GreyPenUnread = crate::state::GREY_PEN_UNREAD => File,
    GreyOtherWindow = crate::state::GREY_OTHER_WINDOW => Wait,
    GreyNoPen = crate::state::GREY_NO_PEN => Wait,
    RegistryShape = "registry-shape" => Input,
    RegistryNoNode = "registry-no-node" => Network,
    RegistryCheckDiffers = "registry-check.differs" => Other,
    RegistryCheckNoCode = "registry-check.no-code" => Other,
    VenueCodeMismatch = "venue-code-mismatch" => Input,
    VenueNoCode = "venue-no-code" => Input,
    AgeIdentity = crate::keybind::R_NO_IDENTITY => Other,
    RecipientForm = "recipient-form" => Input,
    SmallOrder = "small-order" => Input,
    RefusalBundle = crate::doorcheck::R_BUNDLE => File,
    RefusalUnpaired = crate::doorcheck::R_UNPAIRED => Other,
    PassNotKept = crate::inbox::R_NO_PASS_KEPT => Other,
    HolderNotHere = crate::publish::R_HOLDER_NOT_HERE => Other,
    NoteConflict = crate::publish::R_NOTE_CONFLICT => Input,
    NotAVenue = galeed_venue::read::NOT_A_VENUE => Input,
    NoSuchSeat = galeed_venue::read::NO_SUCH_SEAT => Input,
    CallReverted = galeed_venue::read::REVERTED => Other,
    FileNameEmpty = galeed_evidence::Unlisted::NameEmpty.name() => Input,
    FileNameCharset = galeed_evidence::Unlisted::NameCharset.name() => Input,
    FileNamePath = galeed_evidence::Unlisted::NamePath.name() => Input,
    FileNameJunk = galeed_evidence::Unlisted::NameJunk.name() => Input,
    FileMediaType = galeed_evidence::Unlisted::MediaType.name() => Input,
    SealedNotUnpacked = crate::verdict::SEALED_NOT_UNPACKED => Other,
    ExtraWanted = crate::verdict::EXTRA_WANTED => Other,
    ExtraShape = crate::verdict::EXTRA_SHAPE => Input,
    ExtraUnwanted = crate::verdict::EXTRA_UNWANTED => Input,
    SealedNone = crate::verdict::SEALED_NONE => Other,
    SealedNotFound = crate::verdict::SEALED_NOT_FOUND => File,
    SealedUndecryptable = crate::verdict::SEALED_UNDECRYPTABLE => Other,
    SealedDiffers = crate::verdict::SEALED_DIFFERS => Other,
    SealedUnwritten = crate::verdict::SEALED_UNWRITTEN => Disk,
    CasesLineageUnread = crate::deskcore::cases::LINEAGE_UNREAD => Other,
    SealedUndelivered = crate::verdict::SEALED_UNDELIVERED => Other,
    RegistryCheckUnavailable = crate::endpoints::R_REG_UNREAD => Network,
    DestinationNotAbsolute = "destination-not-absolute" => File,
    DestinationNotWritable = "destination-not-writable" => File,
    LedgerMovedWhileExporting = "ledger-moved-while-exporting" => Reread,
    HandoffNotOneLine = crate::archive::R_NOT_ONE_LINE => Other,
    HandoffUnread = crate::archive::R_HANDOFF_UNREAD => Input,
    HandoffNotBack = crate::archive::R_NOT_BACK => Input,
    HandoffNoteUnread = crate::archive::R_NO_NOTE => Input,
    ContextMoved = "context-moved" => Reread,
    PickedUnreadable = "picked-unreadable" => File,
    PickedFolderUnreadable = crate::deskcore::doorcheck::R_KITS_UNREADABLE => File,
    DispatchUnpicked = crate::deskcore::desk::DISPATCH_UNPICKED => Input,
    ExportUnwritable = "export-unwritable" => File,
    ExportOccupied = "export-occupied" => File,
    StartBlockBad = "start-block-bad" => Input,
    PasscodeLength = "passcode-length" => Input,
    PasscodeAlnum = "passcode-alnum" => Input,
    AllSame = "all-same" => Input,
    Run = "run" => Input,
    DateLike = "date-like" => Input,
    QrTooLong = "qr-too-long" => File,
    QrSelfCheck = "qr-self-check" => Other,
    PasswordLong = "PASSWORD_LONG" => Input,
    BackupNotLanded = "BACKUP_NOT_LANDED" => File,
    Passcode = "passcode" => Passcode,
    Locked = "locked" => Recover,
    LocalLocked = "local-locked" => Passcode,
    LocalSeal = "local-seal" => Disk,
    MachineUnreadable = "machine-unreadable" => Disk,
    FinishPending = "finish-pending" => Passcode,
    WorkerBusy = "worker-busy" => Wait,
    Vault = "vault" => Disk,
    VaultAbsent = "vault-absent" => Other,
    VaultBadVersion = "vault-bad-version" => Upgrade,
    VaultBadMember = "vault-bad-member" => Disk,
    VaultBadIdentities = "vault-bad-identities" => Disk,
    VaultPresent = "vault-present" => Other,
    NoSuchIdentity = "no-such-identity" => Seat,
    Io = "io" => Disk,
    Recovery = "recovery" => Input,
    AlreadyHere = "already-here" => Other,
    PrimaryUndeletable = "primary-undeletable" => Other,
    KeyBound = "key-bound" => Other,
    PasscodeMismatch = "passcode-mismatch" => Passcode,
    WordCount = "word-count" => Input,
    UnknownWord = "unknown-word" => Input,
    Checksum = "checksum" => Input,
    NoKey = "no-key" => Seat,
    KeystoreForm = "keystore-form" => File,
    KeystoreVersion = "keystore-version" => File,
    KeystoreCipher = "keystore-cipher" => File,
    KeystoreKdf = "keystore-kdf" => File,
    KeystoreParams = "keystore-params" => File,
    KeystoreMac = "keystore-mac" => Input,
    KeystoreKey = "keystore-key" => File,
    KeystoreAddress = "keystore-address" => File,
    KeystorePassphrase = "keystore-passphrase" => Input,
    PassphraseEmpty = "passphrase-empty" => Input,
    PenElsewhere = "pen-elsewhere" => Wait,
    PenPending = crate::pen::R_PENDING => Wait,
    PenHanded = crate::pen::R_HANDED => Wait,
    DocNoVersion = crate::publish::R_NO_VERSION => Other,
    RotateNewKeyElsewhere = crate::publish::R_NEW_KEY_ELSEWHERE => Other,
    RotateDocNotRepublished = crate::publish::R_DOC_NOT_REPUBLISHED => Other,
    RotateNotBound = crate::moves::R_NOT_BOUND => Other,
    RotateStatusNotCarried = crate::moves::R_STATUS_NOT_CARRIED => Other,
    RotateListNotRepublished = crate::moves::R_LIST_NOT_REPUBLISHED => Other,
    RotateGuildNotRepublished = crate::moves::R_GUILD_NOT_REPUBLISHED => Other,
    JudgeDocOldForm = crate::amanah::R_DOC_OLD_FORM => Other,
    ReceiveIsHandoff = crate::archive::R_RECEIVE_HANDOFF => Input,
    KeyMaterial = "key-material" => Other,
    HeadMismatch = "head-mismatch" => Other,
    Mnemonic = "mnemonic" => Seat,
    ENumber = "E_NUMBER" => Input,
    UrlScheme = "url-scheme" => Input,
    UrlHost = "url-host" => Input,
    UrlPort = "url-port" => Input,
    UrlForm = "url-form" => Input,
    Dir = "dir" => Disk,
    Lost = "lost" => Disk,
    BadVersion = "bad-version" => Disk,
    Foreign = "foreign" => Disk,
    Tmp = "tmp" => Disk,
    Subdir = "subdir" => Disk,
    OverEntry = "over-entry" => Disk,
    OverPile = "over-pile" => Disk,
    OverCount = "over-count" => Disk,
    Unreadable = "unreadable" => Disk,
    NoAuditThisRound = "no-audit-this-round" => Network,
    Unread = "unread" => Network,
    ChainMismatch = "chain-mismatch" => Network,
    OutsideBasis = "outside-basis" => Network,
    ReceiptUnreadable = "receipt-unreadable" => Network,
    PastHead = "past-head" => Network,
    RegistryUndeployed = galeed_chain::logs::UNDEPLOYED => Settings,
    NoLabel = "NO_LABEL" => Input,
    BehindChain = "behind-chain" => Other,
    OneWitness = "one-witness" => Network,
    DoorUndecided = galeed_cli::door_fast::R_DOOR_UNDECIDED => Other,
    PanelMemberUnread = galeed_cli::names::PANEL_MEMBER_UNREAD => Retry,
    LedgerUndecided = galeed_cli::names::EXCLUDE_UNDECIDED => Retry,
    AuditAborted = crate::guildaudit::R_AUDIT_ABORTED => Retry,
    ChainUnset = galeed_cli::chain::R_CHAIN_UNSET => Settings,
    ChainUnreadable = "chain-unreadable" => Network,
    CasesChainUnread = crate::publish::CHAIN_UNREAD => Network,
    CasesSingleSource = crate::publish::SINGLE_SOURCE => Network,
    DrawerNotHeld = "drawer-not-held" => Input,
    WordsCheck = "words-check" => Input,
    CreateSealFailed = "create-seal-failed" => Disk,
    Interrupted = "interrupted" => Recover,
    NoScanInput = "no-scan-input" => Network,
    DiffNotSeen = "diff-not-seen" => Reread,
    Build = "build" => Other,
    CodeHash = "code-hash" => Settings,
    RosterDraft = "roster-draft" => Reread,
    GstudioNoAcceptCell = "gstudio-no-accept-cell" => Other,
    ComplaintOtherJudge = "complaint-other-judge" => Other,
    QualityUnread = "quality-unread" => Network,
    TenureNotListed = "tenure-not-listed" => Other,
    KeptUnreadable = "kept-unreadable" => Disk,
    SucceedUnconfirmed = "succeed-unconfirmed" => Input,
    SucceedTo = "succeed-to" => Input,
    SucceedCycle = crate::tenure::R_CYCLE => Input,
    SucceedNotOwn = crate::tenure::R_NOT_OWN => Input,
    AlreadySucceeded = "already-succeeded" => Other,
    OwedAnchors = galeed_cli::names::R_OWED_ANCHORS => Other,
    ToNotHeld = crate::moves::R_TO_NOT_HELD => Input,
    BookAbsent = galeed_cli::names::R_BOOK_ABSENT => Other,
    ToZero = galeed_cli::names::R_TO_ZERO => Input,
    ToEntered = galeed_cli::names::R_TO_ENTERED => Input,
    ToServed = galeed_cli::names::R_TO_SERVED => Input,
    ToOpenedHere = galeed_cli::names::R_TO_OPENED_HERE => Input,
    ToOpenedOnChain = galeed_cli::names::R_TO_OPENED_ON_CHAIN => Input,
    AnchoredAlready = galeed_cli::names::R_ON_CHAIN => Other,
    VenueExists = crate::amanah::R_VENUE_EXISTS => Input,
    HouseUncopied = crate::moves::R_HOUSE_UNCOPIED => Disk,
    SweepUnkept = crate::moves::R_SWEEP_UNKEPT => Disk,
    SweepUnsettled = crate::moves::R_SWEEP_UNSETTLED => Network,
    SweepNotMoved = crate::moves::R_SWEEP_NOT_MOVED => Input,
    SweepInFlight = crate::moves::R_SWEEP_IN_FLIGHT => Wait,
    SweepFeeUnread = galeed_cli::succession::SWEEP_FEE_UNREAD => Network,
    PaperNotOurs = crate::archive::R_PAPER_NOT_OURS => Input,
    PaperOther = crate::archive::R_PAPER_OTHER => Other,
    PaperNameless = crate::archive::R_PAPER_NAMELESS => File,
    NotPending = galeed_cli::names::R_NOT_PENDING => Other,
    RequestForm = galeed_cli::names::R_REQUEST_FORM => File,
    RequestUnestimated = galeed_cli::names::R_REQUEST_UNESTIMATED => Other,
    NoBinding = crate::reports::R_NO_BINDING => Other,
    StrangerCard = crate::namecard::R_STRANGER => Other,
    SuccessionPending = crate::served::R_PENDING => Wait,
    CertificateUnwritten = crate::moves::R_CERTIFICATE_UNWRITTEN => Disk,
    KeyRetired = galeed_cli::names::R_KEY_RETIRED => Other,
    Handover = "handover" => Other,
    PanelExpires = "panel-expires" => Input,
    EngageTxPending = galeed_cli::names::R_ENGAGE_TX_PENDING => Wait,
    EngageTxElsewhere = galeed_cli::names::R_ENGAGE_TX_ELSEWHERE => Input,
    EngageTxCarriesNone = galeed_cli::names::R_ENGAGE_TX_CARRIES_NONE => Input,
    PoolEmpty = "pool-empty" => Other,
    NoPanelBook = "no-panel-book" => Other,
    PanelBookKey = crate::panel::R_BOOK_KEY => Input,
    PanelTargetAbsent = crate::panel::R_NO_TARGET => Input,
    EngageLateRoster = crate::panel::R_LATE_ROSTER => Retry,
    EngageLateCheck = crate::panel::R_LATE_CHECK => Retry,
    RosterAdoptNone = "roster-adopt-none" => Other,
    RosterSameAsCurrent = crate::roster::R_SAME_AS_CURRENT => Other,
    RosterAdoptUnreadable = "roster-adopt-unreadable" => Network,
    AdmissionNotAudited = "admission-not-audited" => Reread,
    AdmissionStale = "admission-stale" => Reread,
    AdmissionLedgerForeign = "admission-ledger-foreign" => Other,
    TokenBadAddress = "token-bad-address" => Input,
    TokenInUse = "token-in-use" => Other,
    DoorShut = "door-shut" => File,
    CliAnchorUnread = "cli-anchor-unread" => Settings,
    MachineSettingsUnread = "machine-settings-unread" => Settings,
    TokenLabelEmpty = "token-label-empty" => Input,
    TokenRepeated = "token-repeated" => Other,
    TokenUnknown = "token-unknown" => Settings,
    TokenNoCode = "token-no-code" => Network,
    TokenDecimalsBad = "token-decimals-bad" => Input,
    TokenDecimalsMismatch = "token-decimals-mismatch" => Input,
    AmountEmpty = "amount-empty" => Input,
    AmountForm = "amount-form" => Input,
    AmountTooPrecise = "amount-too-precise" => Input,
    AmountTooLarge = "amount-too-large" => Input,
    DeskReportIncomplete = "desk-report-incomplete" => Input,
    ProtocolNameEmpty = "protocol-name-empty" => Input,
    ProtocolItemEmpty = "protocol-item-empty" => Input,
    ProtocolNotAProtocol = "protocol-not-a-protocol" => File,
    ProtocolInUse = "protocol-in-use" => Other,
    ProtocolUnknown = "protocol-unknown" => Other,
    InboxNotADispatch = "inbox-not-a-dispatch" => File,
    InboxNotForMe = "inbox-not-for-me" => Seat,
    InboxUnknown = "inbox-unknown" => Other,
    AbandonReasonEmpty = "abandon-reason-empty" => Input,
    RefusalNoPass = "refusal-no-pass" => Other,
    RefusalPassLeftKey = "refusal-pass-left-key" => Other,
    NotTheCurrentKey = galeed_cli::names::R_NOT_THE_CURRENT_KEY => Other,
    VenueBook = galeed_cli::names::R_VENUE_BOOK => Other,
    KeyOffLineage = galeed_cli::names::R_KEY_OFF_LINEAGE => Other,
    PassProtocolUnknown = "pass-protocol-unknown" => Other,
    PassCardLeak = "pass-card-leak" => Other,
    PassTaskAbandoned = "pass-task-abandoned" => Other,
    PassPairCrossReference = "pass-pair-cross-reference" => Other,
    ReportBodyUnreadable = "report-body-unreadable" => File,
    ReportGateNotGreen = "report-gate-not-green" => Other,
    ReportRecipientForm = crate::reports::R_RECIPIENT_FORM => Other,
    ReportRecipientModulus = crate::reports::R_RECIPIENT_MODULUS => Other,
    ReportRecipientSmallOrder = crate::reports::R_RECIPIENT_SMALL_ORDER => Other,
    ReportCaseNotOnChain = "report-case-not-on-chain" => Other,
    ReportNotSigned = "report-not-signed" => Other,
    ReportDirInSisterTree = "report-dir-in-zikaron" => File,
    KitAddressed = galeed_cli::zikaron::ADDRESSED => File,
    SubscriptionNotForMe = "subscription-not-for-me" => Seat,
    SubscriptionUnknown = "subscription-unknown" => Other,
    BackupPassword = "backup-password" => Input,
    BackupForeign = "backup-foreign" => File,
    BackupTooNew = "backup-too-new" => Upgrade,
    BackupMalformed = "backup-malformed" => File,
    BackupPasswordShort = "backup-password-short" => Input,
    BackupEntry = "backup-entry" => Other,
    SilenceChainTimeUnread = "silence-chain-time-unread" => Network,
    RemovalReasonEmpty = "removal-reason-empty" => Input,
    ComplaintUnknown = "complaint-unknown" => Other,
    RemoveByComplaint = "remove-by-complaint" => Other,
    ComplaintDisposition = "complaint-disposition" => Input,
    ComplaintNotRemoved = "complaint-not-removed" => Other,
    ComplaintNotDisposed = "complaint-not-disposed" => Other,
    ComplaintDocMissing = "complaint-doc-missing" => Other,
    SeatReportChanged = "seat-report-changed" => Other,
    ComplaintNeedProfile = "complaint-need-profile" => Reread,
    ComplaintPeriodUnread = "complaint-period-unread" => Network,
    ComplaintPeriodInverted = "complaint-period-inverted" => Input,
    ComplaintNotPresented = "complaint-not-presented" => Other,
    CompanyNotCurrent = "company-not-current" => Seat,
    CompanyIdentity = "company-identity" => Input,
    CompanyUnread = "company-unread" => Network,
    CompanyTimeShort = "company-time-short" => Wait,
    CompanyTimeAsk = "company-time-ask" => Wait,
    CompanyStructural = "company-structural" => Other,
    CompanyUnwritable = "company-unwritable" => File,
    CompanyEmpty = "company-empty" => Other,
    CompanyNoKey = "company-no-key" => Seat,
    CompanyFileUnreadable = "company-file-unreadable" => File,
    CompanyAddress = "company-address" => Input,
    CompanyUnsaved = "company-unsaved" => Disk,
    SettingsUnread = crate::endpoints::R_SETTINGS_UNREAD => Settings,
    CompanyProposalUnknown = "company-proposal-unknown" => Other,
    CompanyNotExecutable = "company-not-executable" => Other,
    CompanyBookUnwritable = "company-book-unwritable" => Disk,
    CompanyAfterSend = "company-after-send" => Other,
    SubscriptionNotAnInvitation = "subscription-not-an-invitation" => File,
    SubscriptionInviterUnread = "subscription-inviter-unread" => Network,
    SubscriptionInviterUnpublished = crate::served::R_INVITER_UNPUBLISHED => Other,
    DispatchNoteUnkept = crate::dispatching::R_NOTE_UNKEPT => File,
    InboxNotAbandoned = crate::inbox::R_NOT_ABANDONED => Input,
    ProtocolTableShape = crate::protocols::R_TABLE_SHAPE => File,
    SubscriptionNoRegistry = "subscription-no-registry" => Settings,
    SubscriptionListUnread = "subscription-list-unread" => Network,
    SubscriptionNotListed = "subscription-not-listed" => Other,
    SubscriptionNotMigrated = "subscription-not-migrated" => Other,
    SubscriptionChainUnread = "subscription-chain-unread" => Network,
    SubscriptionAlreadyListed = "subscription-already-listed" => Other,
    ServiceUnreadBefore = "service-unread-before" => Network,
    ServiceReadback = "service-readback" => Reread,
    TrackNoSeat = "track-no-seat" => Seat,
    TrackUnresolved = "track-unresolved" => Other,
    TrackUnanchored = "track-unanchored" => Other,
    InboxOutside = "inbox-outside" => Other,
    InboxTrackUnchecked = "inbox-track-unchecked" => Wait,
    InboxListUnread = "inbox-list-unread" => Reread,
    Send = "send" => Network,
    Receipt = "receipt" => Wait,
    TxVoid = "tx-void" => Other,
    NonceGap = galeed_cli::names::R_NONCE_GAP => FillGap,
    SendUnkept = galeed_cli::names::R_SEND_UNKEPT => Disk,
    InTheWay = galeed_cli::names::R_IN_THE_WAY => Wait,
    RequestGap = crate::moves::R_REQUEST_GAP => SignAgain,
    AlreadyRooted = "already-rooted" => Input,
    NotEmpty = "not-empty" => Input,
    TipForked = "tip-forked" => Input,
    TransactionRefused = "transaction-refused" => Funds,
    EstimateRevert = crate::roster::ESTIMATE_REVERT => Input,
    GasOverCap = "gas-over-cap" => Input,
    Store = "store" => Disk,
    AnchorUncaptured = "anchor-uncaptured" => Wait,
    InsufficientFunds = "insufficient-funds" => Funds,
    NoResend = "no-resend" => Other,
    ResendAboveShown = "resend-above-shown" => Input,
    AmountUnsaved = "amount-unsaved" => Disk,
    RandomUnavailable = "random-unavailable" => Disk,
    ReadingOldData = crate::desk_action::R_READING_OLD_DATA => Other,
    BadAddr = crate::archive::R_BAD_ADDR => Input,
    ChainRead = galeed_cli::names::R_READ => Network,
    VenueRead = galeed_cli::names::R_VENUE_READ => Network,
    ComplaintNone = crate::cli_app::R_NO_COMPLAINT => Input,
    Derive = crate::publish::R_DERIVE => Other,
    EndpointsNone = crate::cli_app::R_NO_NODES => Settings,
    EndpointsNoSection = crate::endpoints::NO_SECTION => Settings,
    EngagementNone = crate::cli_app::R_NOT_ENGAGED => Input,
    EntriesForeign = crate::archive::R_FOREIGN => File,
    JobBroke = crate::cli_app::R_BROKE => Retry,
    NotAStep = crate::cli_app::R_NOT_A_STEP => Retry,
    NotServing = crate::dispatching::HELD_NOT_SERVING => Seat,
    NotifiedUnread = crate::cli_app::R_BOOK_UNREAD => Disk,
    Paper = crate::panel::R_PAPER => Seat,
    PayloadCap = crate::passes::WHY_PAYLOAD => Input,
    Pile = galeed_cli::names::I_PILE => File,
    ReadBroke = crate::work::READ_BROKE => Retry,
    RetrieveClashes = crate::cli_app::R_CLASHES => File,
    RetrieveNotInBackup = crate::exit::R_NOT_IN_BACKUP => File,
    RosterDraftNone = crate::cli_app::R_NO_DRAFT => Settings,
    RosterDraftMoved = crate::roster::R_DRAFT_MOVED => Reread,
    CovenantDraftMoved = crate::desk_action::drafts::R_COVENANT_MOVED => Reread,
    RosterJudgeListed = crate::desk_action::drafts::R_JUDGE_LISTED => Input,
    AlignNoHome = crate::align::R_NO_HOME => Settings,
    AlignNoNode = crate::align::R_NO_NODE => Network,
    AlignNotSent = crate::align::R_NOT_SENT => Retry,
    AlignNoChain = crate::align::R_NO_CHAIN => Settings,
    AlignTestMode = crate::align::R_TEST_MODE => Settings,
    AlignInFlight = crate::align::R_IN_FLIGHT => Retry,
    AlignCarryOther = crate::align::R_CARRY_OTHER => Settings,
    AlignNoGas = crate::align::R_NO_GAS => Funds,
    AlignFirstChain = crate::align::R_FIRST_CHAIN => Network,
    AlignListed = crate::align::R_LISTED => Other,
    AlignContracts = crate::align::R_CONTRACTS => Settings,
    AlignNotAdded = crate::align::R_NOT_ADDED => Settings,
    AlignFewNodes = crate::align::R_FEW_NODES => Network,
    AlignLeft = crate::align::R_LEFT => Retry,
    AlignStartUnfound = crate::align::R_START_UNFOUND => Network,
    AlignStandardAbsent = crate::align::R_STANDARD_ABSENT => Input,
    AlignStandardUnread = crate::align::R_STANDARD_UNREAD => Network,
    BridgeNoLane = crate::bridge::R_NO_LANE => Settings,
    BridgeNotHome = crate::bridge::R_NOT_HOME => Settings,
    BridgeNoBridge = crate::bridge::R_NO_BRIDGE => Network,
    BridgeInFlight = crate::bridge::R_IN_FLIGHT => Retry,
    BridgeUnsaved = crate::bridge::R_UNSAVED => Disk,
    BridgeUnread = crate::bridge::R_UNREAD => Reread,
    EthSendAddress = crate::ethsend::R_ADDRESS => Input,
    EthSendSelf = crate::ethsend::R_SELF => Input,
    EthSendAgain = crate::ethsend::R_AGAIN => Input,
    EthSendReverted = crate::ethsend::R_REVERTED => Input,
    BridgeShort = crate::bridge::R_SHORT => Funds,
    BridgeAllUnsettled = crate::bridge::R_ALL_UNSETTLED => Retry,
    BridgeZero = crate::bridge::R_ZERO => Input,
    BridgeFindOther = crate::bridge::R_FIND_OTHER => Input,
    BridgeFindKind = crate::bridge::R_FIND_KIND => Input,
    BridgeFindPending = crate::bridge::R_FIND_PENDING => Retry,
    BridgeReverted = crate::bridge::R_REVERTED => Retry,
    BridgeL1Short = crate::bridge::R_L1_SHORT => Funds,
    BridgeL1Code = crate::bridge::R_L1_CODE => Input,
    BridgeClaimFails = crate::bridge::R_CLAIM_FAILS => Retry,
    BridgeNotYet = crate::bridge::R_NOT_YET => Retry,
    BridgeProofUnread = crate::bridge::R_PROOF_UNREAD => Network,
    BridgeProofBad = crate::bridge::R_PROOF_BAD => Network,
    BridgeGameType = crate::bridge::R_GAME_TYPE => Network,
    BridgeBackReverted = crate::bridge::R_BACK_REVERTED => Retry,
    BridgeNoFlow = crate::bridge::R_NO_FLOW => Input,
    BridgeNothingNext = crate::bridge::R_NOTHING_NEXT => Input,
    ReaderBent = crate::governing::R_BENT => File,
    ReaderNotText = crate::governing::R_NOT_TEXT => File,
    ReaderGone = crate::governing::R_GONE => File,
    ReaderNoSeat = crate::governing::R_NO_SEAT => Input,
    ReaderExists = crate::governing::R_EXISTS => File,
    ReaderUnsaved = crate::governing::R_UNSAVED => File,
    MsgNotSetUp = galeed_casepost::post::E_NOT_SET_UP => Settings,
    MsgOff = galeed_casepost::post::E_OFF => Settings,
    MsgNotCurrent = galeed_casepost::post::E_NOT_CURRENT => Rewrite,
    MsgClosed = galeed_casepost::post::E_CLOSED => Input,
    MsgEmpty = galeed_casepost::post::E_EMPTY => Input,
    MsgUnsent = galeed_casepost::post::E_UNSENT => Retry,
    MsgNoFiles = galeed_casepost::post::E_NO_FILES => Settings,
    MsgNoMessage = galeed_casepost::post::E_NO_MESSAGE => Input,
    MsgNotFile = galeed_casepost::post::E_NOT_FILE => Input,
    MsgNotMine = galeed_casepost::post::E_NOT_MINE => Input,
    MsgStationHave = galeed_casepost::post::E_STATION_HAVE => Input,
    MsgStationNotIn = galeed_casepost::post::E_STATION_NOT_IN => Input,
    MsgStationLast = galeed_casepost::post::E_STATION_LAST => AddFirst,
    MsgChainUnread = galeed_casepost::post::E_CHAIN_UNREAD => Network,
    MsgStore = galeed_casepost::post::E_STORE => Disk,
    MsgKey = galeed_casepost::refuse::KEY => Other,
    MsgTooLong = galeed_casepost::refuse::TOO_LONG => Input,
    MsgTooLarge = galeed_casepost::refuse::TOO_LARGE => Input,
    MsgFilesMedia = galeed_casepost::refuse::FILES_MEDIA => Settings,
    MsgFilesRefused = galeed_casepost::refuse::FILES_REFUSED => Settings,
    MsgFilesDown = galeed_casepost::refuse::FILES_DOWN => Stations,
    MsgFileGone = galeed_casepost::refuse::FILE_GONE => Network,
    MsgFileHash = galeed_casepost::refuse::FILE_HASH => File,
    MsgFileName = galeed_casepost::refuse::FILE_NAME => File,
    MsgPartiesShort = galeed_casepost::refuse::PARTIES_SHORT => Other,
    MsgLineAlone = galeed_casepost::refuse::LINE_ALONE => Input,
    MsgHiddenLine = galeed_casepost::refuse::HIDDEN_LINE => Input,
    MsgHiddenNoJudge = galeed_casepost::refuse::HIDDEN_NO_JUDGE => Input,
    MsgNotMember = galeed_casepost::refuse::NOT_MEMBER => Other,
    MsgRelayDown = galeed_casepost::refuse::RELAY_DOWN => Stations,
    MsgRelayRefused = galeed_casepost::refuse::RELAY_REFUSED => Stations,
    MsgAuthRefused = galeed_casepost::refuse::AUTH_REFUSED => Stations,
    MsgShape = galeed_casepost::refuse::SHAPE => Network,
    MsgUrl = galeed_casepost::refuse::URL => Input,
    MsgConflict = galeed_casepost::refuse::CONFLICT => Network,
    MsgEntropy = galeed_casepost::refuse::ENTROPY => Other,
    MsgNoCase = crate::casepost::E_NO_CASE => Input,
    MsgNotStandard = crate::casepost::NOT_STANDARD => Input,
    MsgNotBinding = crate::casepost::NOT_BINDING => Other,
    MsgNotJudge = crate::casepost::NOT_JUDGE => Seat,
    EvNotInStore = crate::exhibits::E_NOT_IN_STORE => Input,
    EvNotChecked = crate::exhibits::E_NOT_CHECKED => Input,
    EvSealed = crate::exhibits::E_SEALED => Input,
    EvExists = crate::exhibits::E_EXISTS => Input,
    EvUnsaved = crate::exhibits::E_UNSAVED => Disk,
    ReceivedUnmarked = crate::received::E_UNMARKED => Disk,
    EvNoFiles = crate::exhibits::E_NO_FILES => Input,
    EvNotCommitted = crate::exhibits::E_NOT_COMMITTED => Input,
    EvOnChain = crate::exhibits::E_ON_CHAIN => Input,
    EvPack = crate::exhibits::E_PACK => File,
    EvChain = crate::exhibits::E_CHAIN => Network,
    BookAddress = crate::addrbook::R_ADDRESS => Input,
    BookLabel = crate::addrbook::R_LABEL => Input,
    BookNamed = crate::addrbook::R_NAMED => Input,
    BookNotIn = crate::addrbook::R_NOT_IN => Reread,
    BookVenue = crate::addrbook::R_VENUE => Input,
    Shape = crate::publish::SHAPE => Input,
    SucceedReason = galeed_cli::names::R_SUCCEED_REASON => Input,
    UnknownFile = crate::passscan::WHY_UNKNOWN_FILE => File,
    RestorePendingUnmarked = crate::archive::PENDING_UNMARKED => Disk,
    VerdictNotSent = crate::verdict::SAYS_NOT_LANDED => Retry,
    VerdictDraftUnreadable = crate::verdict::R_DRAFT_UNREADABLE => Disk,
    VerdictDraftCase = crate::verdict::R_DRAFT_CASE => Input,
    AdmissionDocUnread = crate::admission::DOC_UNREAD => Reread,
    DoorNotQueued = crate::desk_door::R_NOT_QUEUED => Settings,
    NotListed = galeed_cli::names::R_NOT_LISTED => Input,
    StudioNoDraft = crate::cli_app::R_NO_STUDIO_DRAFT => Input,
    RosterUnresolved = galeed_cli::names::R_ROSTER_UNRESOLVED => Input,
    RosterUnread = galeed_cli::names::R_ROSTER_UNREAD => Reread,
    NoRoster = crate::panel::R_NO_ROSTER => Other,
    RosterNone = "E_NO_DOCUMENT" => Other,
    RosterRetired = "E_RETIRED" => Other,
    SeatFinal = galeed_cli::names::R_FINAL => Input,
    SeatNotDisputed = galeed_cli::names::R_NOT_DISPUTED => Reread,
    SeatPastWindow = galeed_cli::names::D_PAST_WINDOW => Reread,
    SeatLandsLate = galeed_cli::names::D_LANDS_LATE => Reread,
    DrawerNotAddress = crate::panel::R_DRAWER => Input,
    NothingToHand = crate::pen::R_NOTHING_TO_HAND => Other,
    LedgerNotRead = crate::cli_app::R_LEDGER_UNREAD => Wait,
    WhichAccount = crate::archive::R_WHICH_ACCOUNT => Input,
    PassCardLong = crate::passes::WHY_CARD_LONG => Input,
    VersionUnresolved = galeed_cli::names::R_VERSION => Input,
    WalletNothingClaimable = crate::publish::R_NOTHING_CLAIMABLE => Input,
    NoPayoutRegistered = galeed_cli::names::R_NO_PAYOUT => Input,
    PayoutAlreadyRegistered = galeed_cli::names::D_ALREADY_REGISTERED => Input,
    PayoutIsSigningKey = galeed_cli::names::R_PAYOUT_SIGNING_KEY => Input,
    PayoutDeclared = galeed_cli::names::R_PAYOUT_DECLARED => Input,
    PayoutMixed = galeed_cli::names::R_PAYOUT_MIXED => Input,
    PayoutUndetermined = galeed_cli::names::R_PAYOUT_UNDETERMINED => Network,
    PayoutUnread = galeed_cli::names::R_PAYOUT_UNREAD => Network,
    CovenantNotHere = galeed_cli::names::R_COVENANT_NOT_HERE => Input,
    CovenantUnknown = galeed_cli::names::R_COVENANT_UNKNOWN => Reread,
    NoSeatFound = galeed_cli::names::R_NO_SEAT_FOUND => Reread,
    SplitAbsent = galeed_cli::names::R_SPLIT_ABSENT => Other,
    SplitCode = galeed_cli::names::R_SPLIT_CODE => Other,
    SplitTerms = galeed_cli::names::R_SPLIT_TERMS => Other,
    SplitUnopened = galeed_cli::names::R_SPLIT_UNOPENED => Wait,
    NotASplit = galeed_cli::names::R_NOT_A_SPLIT => Input,
    NothingToSplit = galeed_cli::names::R_NOTHING_TO_SPLIT => Input,
    KeyPublished = galeed_cli::names::R_KEY_PUBLISHED => Input,
    ReferralEarly = galeed_cli::names::R_REFERRAL_EARLY => Input,
    ReferralAwaiting = galeed_cli::names::R_REFERRAL_AWAITING => Wait,
    ReferralVoid = galeed_cli::names::R_REFERRAL_VOID => Input,
    CovenantNoVenue = galeed_cli::names::R_COVENANT_NO_VENUE => Input,
    ReferralCompany = galeed_cli::names::R_REFERRAL_COMPANY => Input,
    PayoutNoContract = galeed_cli::names::R_PAYOUT_NO_CONTRACT => Input,
    ReferralExpired = galeed_cli::names::R_REFERRAL_EXPIRED => Input,
    ReferralIncomplete = galeed_cli::names::R_REFERRAL_INCOMPLETE => Input,
    ReferralReplaced = galeed_cli::names::R_REFERRAL_REPLACED => Input,
    ReferralUnknown = galeed_cli::names::R_REFERRAL_UNKNOWN => Input,
    ReferralUnread = galeed_cli::names::R_REFERRAL_UNREAD => Input,
    ReportKitGone = crate::deskcore::desk::KIT_GONE => Input,
    DeskEnterRefused = crate::deskcore::deskwin::ENTER_REFUSED => Retry,
    DeskQuitWaits = crate::deskcore::deskwin::QUIT_WAITS => Wait,
    NetworkFixed = crate::cli_app::R_NETWORK_FIXED => Input,
    RouterRulesShape = galeed_anchor::router::R_RULES_SHAPE => Input,
    RouterNoDeployer = galeed_cli::v4::router::R_NO_DEPLOYER => Input,
    RouterInitHash = galeed_cli::v4::router::R_INIT_HASH => Input,
    RouterTable = galeed_cli::names::PANEL_ROUTER_TABLE => Input,
    RouterCodeHash = galeed_cli::names::PANEL_ROUTER_CODE_HASH => Input,
    RouterNoCode = galeed_cli::names::PANEL_ROUTER_NO_CODE => Input,
    ArchiveManifest = crate::audit::R_ARCHIVE_MANIFEST => Input,
    ArchiveNoLedger = crate::audit::R_ARCHIVE_NO_LEDGER => Input,
    PasscodeEmpty = galeed_cli::names::R_PASSCODE_EMPTY => Passcode,
    SeatMismatch = galeed_cli::names::R_SEAT => Seat,
    Kdf = galeed_cli::names::R_KDF => File,
    Keystore = galeed_cli::names::R_KEYSTORE => File,
    KeyStore = galeed_cli::names::R_KEY_STORE => Disk,
    LedgerFindings = galeed_cli::names::R_LEDGER_FINDINGS => Reread,
    IdentityUnread = galeed_cli::names::R_IDENTITY => File,
    DomainUnregistered = galeed_cli::names::R_DOMAIN => Other,
    Manifest = galeed_cli::names::R_MANIFEST => File,
    ScanFailed = galeed_cli::names::R_SCAN => Network,
    NoBasis = galeed_cli::names::R_NO_BASIS => Reread,
    NotAmanah = galeed_cli::names::R_NOT_AMANAH => Input,
    NoDocVersion = galeed_cli::names::R_NO_DOC_VERSION => Input,
    DocEntryChoice = galeed_cli::names::R_DOC_ENTRY_CHOICE => Input,
    GuildCopyNotOffered = galeed_cli::names::R_GUILD_COPY => Input,
    OtherChain = galeed_cli::names::R_OTHER_CHAIN => Settings,
    BasisPending = galeed_cli::names::R_BASIS_PENDING => Wait,
    StateUnnamed = galeed_cli::names::R_STATE_UNNAMED => Other,
    SettingsWordUnread = galeed_cli::names::R_SETTINGS => Settings,
    FromNotKey = galeed_cli::names::R_FROM_NOT_KEY => Seat,
    VenueNotDeclared = galeed_cli::names::R_NOT_DECLARED => Input,
    CovenantBehind = crate::publish::R_COVENANT_BEHIND => Input,
    CaseEnded = galeed_cli::names::R_CASE_ENDED => Other,
    QuoteTypeUnencodable = galeed_cli::names::R_QUOTE_TYPE => Other,
    VerifierConflict = galeed_cli::names::R_CONFLICT => Input,
    PanelRefused = galeed_cli::names::R_PANEL => Input,
    NoCovenant = galeed_cli::names::R_NO_COVENANT => Reread,
    BuildRefused = galeed_cli::names::R_BUILD => Input,
    TokenDecimalsUnread = galeed_cli::names::R_TOKEN_DECIMALS_UNREAD => Input,
    SucceedStatement = galeed_cli::names::R_SUCCEED_STATEMENT => Input,
    EngagementsUnreadable = galeed_cli::names::R_ENGAGEMENTS_UNREADABLE => Disk,
    EngageTxNotOnBook = galeed_cli::names::R_ENGAGE_NOT_ON_BOOK => Input,
    TargetNotQuoted = galeed_cli::names::R_TARGET_NOT_QUOTED => Input,
    PanelBookCode = galeed_cli::names::R_PANEL_BOOK_CODE => Input,
    Roundtrip = galeed_cli::names::R_ROUNDTRIP => Other,
    ListedForm = galeed_cli::names::R_LISTED => Input,
    PendingQueue = galeed_cli::names::R_QUEUE => Disk,
    KeyDelegated = "key-delegated" => Other,
    KeyHasCode = "key-has-code" => Seat,
    KeyCodeUnread = "key-code-unread" => Network,
    ScanChainId = "E_CHAIN_ID" => Network,
    ScanNoEndpoint = "E_NO_ENDPOINT" => Network,
    ScanUnanswered = "E_UNANSWERED" => Network,
    ScanTxNotItself = "E_TX_NOT_ITSELF" => Network,
    ScanMalformed = "E_MALFORMED" => Network,
    RoundInFlight = galeed_chain::tasks::IN_FLIGHT => Wait,
    DrawCaseEnded = galeed_cli::v4::DRAW_ENDED => Other,
    DrawOtherRoot = galeed_cli::v4::DRAW_OTHER_ROOT => Other,
    DrawNotArmed = galeed_cli::v4::DRAW_NOT_ARMED => Wait,
    DrawArmingBlock = galeed_cli::v4::DRAW_ARMING_BLOCK => Wait,
    DrawPastDeadline = galeed_cli::v4::DRAW_PAST_DEADLINE => Other,
    DrawPanelUnknown = galeed_cli::v4::DRAW_PANEL_UNKNOWN => Reread,
    DrawNoFunds = galeed_cli::v4::DRAW_NO_FUNDS => Funds,
    PoolNoRegistry = crate::publish::R_POOL_NO_REGISTRY => Settings,
    SuccessionRefused = galeed_cli::names::R_SUCCESSION_REFUSED => Other,
    ComplaintFileUnread = crate::complaints::file::R_NOT_A_FILE => File,
    ComplaintFileNotCanonical = crate::complaints::file::R_NOT_CANONICAL => File,
    ComplaintFileSignature = crate::complaints::file::R_SIG => File,
    ComplaintFileNoSeat = crate::complaints::file::R_NO_SEAT => Input,
    ComplaintFileRolesUnread = crate::complaints::file::R_NOT_STANDARD => Other,
    ComplaintFileNotParty = crate::complaints::file::R_NOT_PARTY => Input,
    ComplaintFileOtherGuild = crate::complaints::file::R_OTHER_GUILD => Input,
    ComplaintFileOtherChain = crate::complaints::file::R_OTHER_CHAIN => Settings,
    ComplaintFileAttachment = crate::complaints::file::R_ATTACHMENT => File,
    ComplaintFilePass = crate::complaints::file::R_PASS => File,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Known {
    Own(Name),
    Store(Code),
    Seal(Unread),
    Chain(crate::desk_chainx::Known),
}

impl Known {
    pub fn all() -> Vec<Known> {
        let mut out: Vec<Known> = Name::ALL.iter().map(|n| Known::Own(*n)).collect();
        out.extend(Code::ALL.iter().map(|c| Known::Store(*c)));
        out.extend(Unread::ALL.iter().map(|u| Known::Seal(*u)));
        out.extend(crate::desk_chainx::Known::ALL.iter().map(|c| Known::Chain(*c)));
        let own: Vec<String> = out.iter().map(|k| k.as_str()).collect();
        out.extend(crate::fault::Known::ALL.iter().filter(|k| !own.iter().any(|o| o == k.as_str())).map(|k| Known::Chain(crate::desk_chainx::Known::Node(*k))));
        out
    }

    pub fn as_str(self) -> String {
        match self {
            Known::Own(n) => n.as_str().to_string(),
            Known::Store(c) => c.as_str().to_string(),
            Known::Seal(u) => crate::lang::with_detail(Name::LocalSeal.as_str(), u.word()),
            Known::Chain(c) => c.key().to_string(),
        }
    }

    pub fn sentence(self) -> Key {
        match self {
            Known::Own(n) => crate::actions::refusal_key(n.as_str()).or_else(|| Key::of_said(n.as_str())),
            Known::Store(c) => Key::of_store_code(c.as_str()),
            Known::Seal(u) => Key::of_local_seal(u.word()),
            Known::Chain(c) => Some(c.sentence()),
        }
        .unwrap_or(Key::RefusalOther)
    }

    pub fn next(self) -> Next {
        match self {
            Known::Own(n) => n.next(),
            Known::Store(c) => match c {
                Code::Absent | Code::NotAFile | Code::BadName | Code::NotADirectory => Next::File,
                Code::Unreadable | Code::Unaccounted | Code::Io => Next::Disk,
                Code::Conflict | Code::TooLarge => Next::Other,
            },
            Known::Seal(u) => match u {
                Unread::NewerVersion => Next::Upgrade,
                Unread::NotSealed | Unread::Truncated | Unread::OtherKind | Unread::Swapped | Unread::Unopenable => Next::Disk,
            },
            Known::Chain(c) => {
                use crate::desk_chainx::Known as C;
                match c {
                    C::NoEndpoint | C::Address | C::Name | C::Connect | C::Handshake | C::Certificate | C::Timeout | C::Overlong | C::NotJson | C::Shape | C::Closed | C::Status | C::OtherChain | C::Behind | C::ReceiptNotKept | C::Unreadable | C::IndexBehind | C::NoAddress => Next::Network,
                    C::NotRecorded | C::Contradiction => Next::Other,
                    C::OverAsks => Next::OverAsks,
                    C::Node(k) if crate::fault::Known::NETWORK.contains(&k) => Next::Network,
                    C::Node(crate::fault::Known::TooEarly) => Next::Wait,
                    C::Node(crate::fault::Known::OfficeNotInWords) => Next::Input,
                    C::Node(k) => Next::ALL.iter().copied().find(|n| Some(n.key()) == k.next()).unwrap_or(Next::Other),
                }
            }
        }
    }

    pub fn of_name(name: &str) -> Option<Known> {
        Name::ALL
            .iter()
            .find(|n| n.as_str() == name)
            .map(|n| Known::Own(*n))
            .or_else(|| Code::ALL.iter().find(|c| c.as_str() == name).map(|c| Known::Store(*c)))
            .or_else(|| crate::fault::Known::ALL.iter().find(|k| k.as_str() == name).map(|k| Known::Chain(crate::desk_chainx::Known::Node(*k))))
    }
}


pub use crate::fault::Class;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    which: Option<Known>,
    name: String,
    tail: String,
    nodes: Option<String>,
}

impl Fault {
    pub fn known(k: Known, tail: impl Into<String>) -> Fault {
        let tail = tail.into();
        Fault { which: Some(k), name: tail.clone(), tail, nodes: None }
    }

    pub fn unknown(tail: impl Into<String>) -> Fault {
        let tail = tail.into();
        Fault { which: None, name: tail.clone(), tail, nodes: None }
    }

    pub fn family(f: &crate::fault::Fault) -> Fault {
        match f.which() {
            Some(k) => Fault { which: Some(Known::Chain(crate::desk_chainx::Known::Node(k))), name: k.as_str().to_string(), tail: f.tail().to_string(), nodes: nodes_said(f.nodes()) },
            None => Fault::unknown(f.said()),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn is_family(&self) -> bool {
        matches!(self.which, Some(Known::Chain(crate::desk_chainx::Known::Node(_))))
    }

    pub fn of(said: impl Into<String>) -> Fault {
        let said = said.into();
        let head = said.split_once(crate::lang::DETAIL_JOIN).map_or(said.as_str(), |(h, _)| h);
        match Known::of_name(&said).or_else(|| Known::of_name(head)) {
            Some(k) => Fault::known(k, said),
            None => Fault::unknown(said),
        }
    }

    pub fn class(&self) -> Class {
        if self.which.is_some() { Class::Known } else { Class::Unknown }
    }

    pub fn which(&self) -> Option<Known> {
        self.which
    }

    pub fn tail(&self) -> &str {
        &self.tail
    }

    pub fn for_page(&self) -> &str {
        self.nodes.as_deref().unwrap_or(&self.tail)
    }

    pub fn human(&self) -> String {
        match self.which {
            Some(k) => t(k.sentence()).to_string(),
            None => self.tail.clone(),
        }
    }

    pub fn next(&self) -> &'static str {
        match self.which {
            Some(k) => t(k.next().key()),
            None => t(crate::deskcore::deskshell::NEXT_ANY),
        }
    }

    pub fn raw(&self) -> String {
        match self.which {
            Some(k) if self.tail.is_empty() || self.tail == k.as_str() => k.as_str(),
            Some(k) => format!("{} · {}", k.as_str(), self.tail),
            None => self.tail.clone(),
        }
    }

    pub fn evidence(&self) -> String {
        format!("{} · {}", self.class().as_str(), self.raw())
    }

    pub fn passthrough(&self) -> bool {
        self.which.is_none()
    }

    pub fn is_network(&self) -> bool {
        self.which.is_some_and(|k| matches!(k.next(), Next::Network | Next::Stations))
    }
}

fn nodes_said(nodes: &[crate::chainx::Why]) -> Option<String> {
    let said: Vec<String> = nodes.iter().flat_map(crate::chainx::kinds_of).map(|(node, kind)| format!("{node}: {}", kind.said())).collect();
    (!said.is_empty()).then(|| said.join(t(Key::RefusalDetailJoin)))
}

pub const STATES: [&str; 8] = [
    crate::panel::R_NO_ROSTER,
    "E_NO_DOCUMENT",
    "E_RETIRED",
    crate::served::R_INVITER_UNPUBLISHED,
    crate::deskcore::cases::NOT_PUBLISHED,
    crate::deskcore::cases::NO_VENUES,
    crate::watch::R_NO_JUDGE_DOC,
    crate::amanah::CROSS_NO_DOC,
];

pub fn is_state(said: &str) -> bool {
    let name = said.split(crate::lang::DETAIL_JOIN).next().unwrap_or(said).trim();
    STATES.contains(&name) || STATES.contains(&said)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_known_member_has_its_words_in_both_languages_and_a_next_step() {
        for k in Known::all() {
            assert_ne!(k.sentence(), Key::RefusalOther, "{} 落进了通用那一句", k.as_str());
            let (zh, en) = crate::lang::both(k.sentence());
            assert!(!zh.is_empty() && !en.is_empty(), "{}", k.as_str());
        }
        for n in Next::ALL {
            let (zh, en) = crate::lang::both(n.key());
            assert!(!zh.is_empty() && !en.is_empty(), "{n:?}");
        }
    }

    #[test]
    fn the_table_holds_every_refusal_line_and_no_other() {
        const NOT_A_REFUSAL: [&str; 5] = ["other", "detail.join", "who.endpoint", "who.node", "who.no-receipt"];
        let family = crate::lang_own::FAMILIES.iter().find(|(prefix, _, _)| *prefix == crate::actions::REFUSAL_PREFIX).expect("the refusal family").1;
        let lines: Vec<&str> = family.iter().map(|(n, _)| *n).filter(|k| !NOT_A_REFUSAL.contains(k)).collect();
        let own: Vec<&str> = Name::ALL.iter().map(|n| n.as_str()).collect();
        for l in &lines {
            assert!(own.contains(l), "{l} 有话而不在闭表");
        }
        let said = crate::lang_own::FAMILIES.iter().find(|(prefix, _, _)| *prefix == "<said>").expect("the said family").1;
        let apart: Vec<&str> = own.iter().copied().filter(|n| !lines.contains(n)).collect();
        for n in &apart {
            assert!(said.iter().any(|(s, _)| s == n), "{n} 在闭表而无一句话");
        }
        assert_eq!(own.len(), lines.len() + apart.len(), "闭表与拒绝句、自成一句的名一一对应(没有重名)");
        let mut spelled: Vec<String> = Known::all().into_iter().map(Known::as_str).collect();
        spelled.sort();
        let before = spelled.len();
        spelled.dedup();
        assert_eq!(before, spelled.len(), "闭表里两员同名");
    }

    #[test]
    fn the_unknown_branch_carries_its_tail_through_unchanged() {
        let f = Fault::of("os said: 设备忙");
        assert_eq!(f.class(), Class::Unknown);
        assert!(f.passthrough());
        assert_eq!(f.human(), "os said: 设备忙");
        assert_eq!(f.raw(), "os said: 设备忙");
        assert_eq!(f.tail(), "os said: 设备忙");
    }

    #[test]
    fn a_known_name_keeps_its_details_in_the_tail() {
        let said = crate::lang::with_detail(Name::RandomUnavailable.as_str(), "entropy: no source");
        let f = Fault::of(said.clone());
        assert_eq!(f.which(), Some(Known::Own(Name::RandomUnavailable)));
        assert_eq!(f.tail(), said, "原话入尾");
        assert!(f.raw().ends_with("entropy: no source"));
        assert_eq!(f.human(), t(Key::RefusalRandomUnavailable));
        assert_eq!(Fault::of("E_IO").which(), Some(Known::Store(Code::Io)));
    }

    #[test]
    fn the_names_block_29_brought_are_each_in_their_step() {
        use galeed_chain::rpc::{Broke, Trouble};
        let of = |t: Trouble| Known::Chain(crate::desk_chainx::Known::of(&t)).next();
        assert_eq!(of(Trouble::Transport(Broke::Unserved { node: "https://a".into(), method: "eth_getLogs".into() })), Next::Network);
        assert_eq!(of(Trouble::Transport(Broke::NoKey { node: "https://a".into() })), Next::Network);
        assert_eq!(Known::Chain(crate::desk_chainx::Known::Node(crate::fault::Known::TooEarly)).next(), Next::Wait);
        assert_eq!(Known::Chain(crate::desk_chainx::Known::Node(crate::fault::Known::OfficeNotInWords)).next(), Next::Input);
    }

    #[test]
    fn the_network_family_is_told_apart() {
        assert!(Fault::of(Name::ChainUnreadable.as_str()).is_network());
        assert!(Fault::known(Known::Chain(crate::desk_chainx::Known::Timeout), "t").is_network());
        assert!(!Fault::of(Name::Passcode.as_str()).is_network());
        let funds = crate::chainx::said_fault("", &galeed_chain::rpc::Trouble::Node("{\"code\":-32000,\"message\":\"insufficient funds\"}".into())).which().expect("a family member");
        assert!(!Fault::known(Known::Chain(crate::desk_chainx::Known::Node(funds)), "f").is_network());
        assert!(!Fault::of("anything else").is_network(), "未知支不归网络族");
        assert!(Fault::of(galeed_cli::names::R_VENUE_READ).is_network());
        for relay in [Name::MsgRelayDown, Name::MsgRelayRefused, Name::MsgAuthRefused, Name::MsgFilesDown] {
            assert_eq!(relay.next(), Next::Stations, "{relay:?}; victim: a judge sent to Settings > Network, where no relay is listed");
            assert!(Fault::of(relay.as_str()).is_network(), "{relay:?}: the command line answers it as before");
        }
    }
}

#[cfg(test)]
#[path = "../tests/window_desk/desk_fault_cover_tests.rs"]
mod cover;
