#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    Cli(&'static str),
    ClientOnly,
    Itself,
}

pub type Row = (&'static str, Verb, bool);

use galeed_cli::names as n;
use Verb::{ClientOnly, Cli, Itself};

pub const CLIENT_ONLY: [&str; 59] = [
    "Show",
    "Quit",
    "NewIdentity",
    "DropFresh",
    "Unlock",
    "Lock",
    "HideWords",
    "SetAutoLock",
    "SetLang",
    "SetAppearance",
    "CatchUp",
    "SetCliDesktop",
    "SetCliAnchor",
    "SetCliAlone",
    "CliAloneOff",
    "CliPassAdd",
    "CliPassDrop",
    "SetPin",
    "ChangePin",
    "RecoverWords",
    "RecoverKeystore",
    "Reseal",
    "RevealWords",
    "SetPrimary",
    "RestoreBackup",
    "SetMachineAside",
    "Peek",
    "TakeNext",
    "MissItem",
    "CheckRuns",
    "AuditTick",
    "Desk.ReportGate",
    "Read.InboxScan",
    "Read.PayoutCode",
    "Read.ReferralEstimate",
    "Read.SplitEstimate",
    "Read.SplitStandard",
    "Read.WalletGoes",
    "Read.EngageEstimate",
    "Read.DropKind",
    "Read.Watch",
    "Read.Ledger",
    "Read.VerifierBooks",
    "Read.RosterBook",
    "Read.PanelPaper",
    "Read.PackArrival",
    "Read.SweepFigures",
    "Read.SignFigures",
    "StartRun.Stamps",
    "StartRun.Wallet",
    "ChooseChain",
    "ReadChainGas",
    "CheckUpdate",
    "FetchUpdate",
    "CancelUpdate",
    "OpenUpdate",
    "SetUpdateCheck",
    "SetUpdateFetch",
    "SetUpdateSmall",
];

pub const FAMILY: [Row; 90] = [
    ("Show", ClientOnly, false),
    ("SelfCheck", Cli(n::A_SELF_CHECK), false),
    ("Measure", Cli(n::A_HOME_MEASURE), false),
    ("Quit", ClientOnly, false),
    ("SwitchRole", Cli(n::A_SEAT_SWITCH), false),
    ("ReadIdentities", Cli(n::KEY_LIST), false),
    ("NewIdentity", ClientOnly, false),
    ("ConfirmIdentity", Cli(n::KEY_NEW), false),
    ("DropFresh", ClientOnly, false),
    ("ImportIdentity", Cli(n::KEY_IMPORT), false),
    ("SwitchIdentity", Cli(n::A_IDENTITY_SWITCH), false),
    ("DeleteIdentity", Cli(n::KEY_DELETE), false),
    ("NameIdentity", Cli(n::A_KEY_LABEL), false),
    ("SetPin", ClientOnly, false),
    ("Unlock", ClientOnly, false),
    ("Reseal", ClientOnly, false),
    ("ResetEmptyKeybox", Cli(n::A_VAULT_RESET), false),
    ("SetMachineAside", ClientOnly, false),
    ("Lock", ClientOnly, false),
    ("ChangePin", ClientOnly, false),
    ("RecoverWords", ClientOnly, false),
    ("RecoverKeystore", ClientOnly, false),
    ("RevealWords", ClientOnly, false),
    ("HideWords", ClientOnly, false),
    ("BackupKey", Cli(n::KEY_EXPORT), false),
    ("SetAutoLock", ClientOnly, false),
    ("SetPrimary", ClientOnly, false),
    ("ExportBackup", Cli(n::VAULT_BACKUP), false),
    ("PeekBackup", Cli(n::A_VAULT_BACKUP_PEEK), false),
    ("Peek", ClientOnly, false),
    ("RestoreBackup", ClientOnly, false),
    ("Resume", Cli(n::A_ANCHOR_RESUME), false),
    ("CatchUp", ClientOnly, false),
    ("ChooseNetwork", Cli(n::A_NETWORK_CHOOSE), false),
    ("OpenHome", Cli(n::A_HOME_CHANGE), false),
    ("ChangeHome", Cli(n::A_HOME_CHANGE), false),
    ("MigrateHome", Cli(n::A_HOME_MOVE), false),
    ("SetCap", Cli(n::A_HOME_CAP), false),
    ("Reconcile", Cli(n::A_RECONCILE), false),
    ("ReadChain", Cli(n::A_CHAIN_READ), false),
    ("SetEndpoints", Cli(n::A_ENDPOINTS_SET), false),
    ("SetRestMode", Cli(n::A_REST_MODE), false),
    ("SetLogAsks", Cli(n::A_LOG_ASKS), false),
    ("AddRest", Cli(n::A_REST_ADD), false),
    ("RemoveRest", Cli(n::A_REST_REMOVE), false),
    ("AddLogIndex", Cli(n::A_LOG_INDEX_ADD), false),
    ("RemoveLogIndex", Cli(n::A_LOG_INDEX_REMOVE), false),
    ("AddChain", Cli(n::A_CHAIN_ADD), false),
    ("ChooseChain", ClientOnly, false),
    ("CheckChain", Cli(n::A_CHAIN_TEST), false),
    ("RemoveChain", Cli(n::A_CHAIN_REMOVE), false),
    ("ReadChains", Cli(n::A_CHAIN_LIST), false),
    ("ReadChainGas", ClientOnly, false),
    ("ListChains", Cli(n::A_CHAIN_LIST), false),
    ("Genesis", Cli(n::V_INIT), false),
    ("Adopt", Cli(n::A_ADOPT), false),
    ("ReadLedger", Cli(n::V_SHOW), false),
    ("OpenEntry", Cli(n::V_SHOW), false),
    ("Annotate", Cli(n::V_ANNOTATION), false),
    ("Audit", Cli(n::V_AUDIT), false),
    ("SetAuditEvery", Cli(n::A_AUDIT_EVERY), false),
    ("SetAutoAnchor", Cli(n::A_AUTO_ANCHOR), false),
    ("EstimateGas", Cli(n::A_ANCHOR_ESTIMATE), false),
    ("SendBatch", Cli(n::V_ANCHOR), true),
    ("BumpFee", Cli(n::A_ANCHOR_BUMP), true),
    ("QueueEntry", Cli(n::A_QUEUE_ENTRY), false),
    ("SetLang", ClientOnly, false),
    ("SetZone", Cli(n::A_ZONE_SET), false),
    ("SetAppearance", ClientOnly, false),
    ("CheckTail", Cli(n::A_TAIL_CHECK), false),
    ("TakeWriter", Cli(n::A_TAKE_WRITER), false),
    ("ReadCliPath", Cli(n::A_CLI_PATH), false),
    ("SetCliPath", Cli(n::A_CLI_PATH), false),
    ("SetCliAnchor", ClientOnly, false),
    ("SetCliDesktop", ClientOnly, false),
    ("SetCliAlone", ClientOnly, false),
    ("CliAloneOff", ClientOnly, false),
    ("CliPassAdd", ClientOnly, false),
    ("CliPassDrop", ClientOnly, false),
    ("SendAsked", Cli(n::V_ANCHOR), true),
    ("SetProxy", Cli(n::A_PROXY_SET), false),
    ("FaceConsent", Cli(n::A_FACE_CONSENT), false),
    ("CheckUpdate", ClientOnly, false),
    ("FetchUpdate", ClientOnly, false),
    ("CancelUpdate", ClientOnly, false),
    ("OpenUpdate", ClientOnly, false),
    ("SetUpdateCheck", ClientOnly, false),
    ("SetUpdateFetch", ClientOnly, false),
    ("SetUpdateSmall", ClientOnly, false),
    ("Desk", Itself, false),
];

pub const DESK: [Row; 208] = [
    ("Read.CasePost", Cli(n::A_MSG_LIST), false),
    ("Read.CasePostSend", Cli(n::A_MSG_SEND), false),
    ("RotateVerifier", Cli(n::A_PAPERS_SERVICE_MIGRATE), true),
    ("HandOver", Cli(n::A_ACCOUNT_HAND_OVER), false),
    ("TakeNext", ClientOnly, false),
    ("MissItem", ClientOnly, false),
    ("CheckRuns", ClientOnly, false),
    ("Retrieve", Cli(n::A_LEDGER_RETRIEVE), false),
    ("SaveRegistry", Cli(n::A_REGISTRY_SAVE), false),
    ("WriteEndpoints", Cli(n::A_ENDPOINTS_SET), false),
    ("Rescan", Cli(n::V_AUDIT), false),
    ("ForgetChecked", Cli(n::A_AUDIT_FORGET), false),
    ("AuditTick", ClientOnly, false),
    ("ReloadNotices", Cli(n::A_NOTICES), false),
    ("Sign.Annotate", Cli(n::V_ANNOTATION), false),
    ("Sign.MintAmanah", Cli(n::V_AMANAH), false),
    ("Sign.Anchor", Cli(n::V_ANCHOR), true),
    ("Sign.Doc", Cli(n::V_REGISTRY_DOC), false),
    ("Sign.Register", Cli(n::V_AMANAH_PUBLISH), true),
    ("Sign.DocRepublish", Cli(n::V_JUDGE_DOC_PUBLISH), true),
    ("Sign.BindKey", Cli(n::V_KEYBINDING), false),
    ("Sign.OpenSealed", Cli(n::A_OPEN_SEALED), false),
    ("Sign.ClearDelegation", Cli(n::V_CLEAR_DELEGATION), true),
    ("Sign.RouterDeploy", Cli(n::V_ROUTER_DEPLOY), true),
    ("Sign.AcceptSeat", Cli(n::V_VENUE_ACCEPT), true),
    ("Sign.SetStatus", Cli(n::A_AMANAH_STATUS), true),
    ("Sign.ResignSeat", Cli(n::V_VENUE_RESIGN), true),
    ("Sign.AdvanceSeat", Cli(n::V_VENUE_ADVANCE), true),
    ("Sign.ExitNote", Cli(n::A_EXIT_NOTE), false),
    ("Sign.RotateKey", Cli(n::V_JUDGE_SUCCEED), true),
    ("Sign.Accede", Cli(n::A_SUCCESSION_ACCEDE), true),
    ("Sign.Request", Cli(n::A_SUCCESSION_REQUEST), false),
    ("Sign.Sweep", Cli(n::A_SUCCESSION_SWEEP), true),
    ("Sign.Bridge", Cli(n::A_CHAIN_BRIDGE), true),
    ("Sign.BridgeNext", Cli(n::A_CHAIN_BRIDGE_NEXT), true),
    ("Sign.EthSend", Cli(n::A_WALLET_SEND), true),
    ("Sign.WriteSuccession", Cli(n::V_SUCCESSION), false),
    ("Sign.SetPayout", Cli(n::V_VENUE_PAYOUT), true),
    ("Sign.Withdraw", Cli(n::V_VENUE_WITHDRAW), true),
    ("Sign.SplitRelease", Cli(n::V_SPLIT_RELEASE), true),
    ("Sign.SignNote", Cli(n::P_NOTE_SIGN), false),
    ("Sign.DispatchEntry", Cli(n::V_DISPATCH), false),
    ("Sign.JoinGuild", Cli(n::V_GUILD_JOIN), true),
    ("Sign.LeaveGuild", Cli(n::V_GUILD_LEAVE), true),
    ("Sign.ReferralDeclare", Cli(n::V_REFERRAL_DECLARE), true),
    ("Sign.ReferralClient", Cli(n::V_REFERRAL_CLIENT_ADD), true),
    ("Sign.ReferralPublish", Cli(n::V_REFERRAL_PUBLISH), true),
    ("Sign.ReferralClientPublish", Cli(n::V_REFERRAL_CLIENT_ADD), true),
    ("Sign.DuesPublish", Cli(n::V_DUES_DECLARE), true),
    ("Sign.RuleSeat", Cli(n::V_VENUE_RULE), true),
    ("Sign.RosterPublish", Cli(n::R_PUBLISH_VERB), true),
    ("Sign.CovenantPublish", Cli(n::V_COVENANT_PUBLISH), true),
    ("Sign.CardPublish", Cli(n::V_GUILD_CARD_PUBLISH), true),
    ("Sign.RosterStatus", Cli(n::R_RESUME_VERB), true),
    ("Sign.Succeed", Cli(n::R_SUCCEED_VERB), true),
    ("Sign.Engage", Cli(n::P_ENGAGE_VERB), true),
    ("Sign.CompanyExecute", Cli(n::R_PROPOSAL_EXECUTE_VERB), true),
    ("Sign.ComplaintAnchor", Cli(n::A_COMPLAINT_ANCHOR), true),
    ("Sign.ReportSend", Cli(n::A_SEAT_REPORT_SEND), true),
    ("Sign.Resend", Cli(n::V_RESEND), true),
    ("Desk.PassIssue", Cli(n::P_PASS_SIGN), false),
    ("Desk.Abandon", Cli(n::A_PAPERS_ABANDON), false),
    ("Desk.Refusal", Cli(n::P_REFUSAL_SIGN), false),
    ("Desk.ReportGate", ClientOnly, false),
    ("Desk.ReportSign", Cli(n::A_PAPERS_REPORT_PACK), false),
    ("Desk.ReportCommit", Cli(n::A_PAPERS_REPORT_COMMIT), true),
    ("Desk.ServicePublish", Cli(n::P_SERVICE_PUBLISH), true),
    ("Desk.ServiceMigrate", Cli(n::A_PAPERS_SERVICE_MIGRATE), true),
    ("Desk.AlignFix", Cli(n::A_CHAIN_ALIGN), true),
    ("Desk.Carry", Cli(n::A_CHAIN_ADD), true),
    ("LongRead.Profiles", Cli(n::A_QUALITY), false),
    ("LongRead.Door", Cli(n::P_DOOR), false),
    ("Export.Archive", Cli(n::V_EXPORT), false),
    ("StartRun.Stamps", ClientOnly, false),
    ("StartRun.Wallet", ClientOnly, false),
    ("Read.DutyUncommitted", Cli(n::A_DUTY), false),
    ("Read.DutyChainTime", Cli(n::A_DUTY), false),
    ("Read.DutyProfiles", Cli(n::A_DUTY), false),
    ("Read.DutySubscriptions", Cli(n::A_DUTY), false),
    ("Read.DutyServed", Cli(n::A_DUTY), false),
    ("Read.EngagedCheck", Cli(n::A_DUTY), false),
    ("Read.Wallet", Cli(n::A_WALLET), false),
    ("Read.RosterHistory", Cli(n::A_ROSTER_HISTORY), false),
    ("Read.CaseChain", Cli(n::A_CASES), false),
    ("Read.Stuck", Cli(n::A_STUCK), false),
    ("Read.RosterEstimate", Cli(n::A_ROSTER_ESTIMATE), false),
    ("Read.LedgerBare", Cli(n::V_SHOW), false),
    ("Read.Submissions", Cli(n::A_SUBMISSIONS), false),
    ("Read.CommittedAll", Cli(n::A_SUBMISSIONS), false),
    ("Read.Successions", Cli(n::A_SUCCESSIONS), false),
    ("Read.MovedOn", Cli(n::A_SUCCESSIONS), false),
    ("Read.Admission", Cli(n::A_ADMISSION), false),
    ("Read.SubsChain", Cli(n::A_SUBSCRIPTIONS), false),
    ("Read.ComplaintSix", Cli(n::A_COMPLAINT_RECEIVE), false),
    ("Read.ComplaintCompare", Cli(n::A_COMPLAINT_COMPARE), false),
    ("Read.Guild", Cli(n::A_GUILD), false),
    ("Read.GuildFigures", Cli(n::V_GUILD_DUES), false),
    ("Read.GuildDraw", Cli(n::A_PANEL_DRAW), true),
    ("Read.GuildCase", Cli(n::A_SUBMISSIONS), false),
    ("Read.NewCases", Cli(n::A_CASES), false),
    ("Read.QuoteType", Cli(n::V_VENUE_CHECK), false),
    ("Read.PanelPool", Cli(n::P_ENGAGE_VERB), false),
    ("Read.PanelLanded", Cli(n::P_ENGAGE_LANDED_VERB), false),
    ("Read.Outcome", Cli(n::V_VENUE_OUTCOME), false),
    ("Read.PanelPaper", ClientOnly, false),
    ("Read.PackArrival", ClientOnly, false),
    ("Read.SweepFigures", ClientOnly, false),
    ("Read.SignFigures", ClientOnly, false),
    ("Read.NetCheck", Cli(n::A_NETWORK_CHECK), false),
    ("Read.TokenAdd", Cli(n::A_TOKEN_ADD), false),
    ("Read.TokenFill", Cli(n::A_TOKEN_FILL), false),
    ("Read.ArchiveRestore", Cli(n::V_IMPORT), false),
    ("Read.ArchiveExport", Cli(n::V_EXPORT), false),
    ("Read.HandOver", Cli(n::A_ACCOUNT_HAND_OVER), false),
    ("Read.CompanySave", Cli(n::A_COMPANY_SAVE), false),
    ("Read.CompanyProgress", Cli(n::A_COMPANY), false),
    ("Read.NotifySend", Cli(n::A_DUTY), false),
    ("Read.SilenceDeliver", Cli(n::A_SILENCE_DELIVER), false),
    ("Read.DeskSubsChain", Cli(n::A_PAPERS_SUBSCRIPTIONS), false),
    ("Read.DeskTracksCheck", Cli(n::A_PAPERS_TRACKS), false),
    ("Read.DispatchPointer", Cli(n::A_DISPATCH_POINTER), false),
    ("Read.DispatchServing", Cli(n::P_SERVING), false),
    ("Read.ExitRetrieve", Cli(n::A_LEDGER_RETRIEVE), false),
    ("Read.RegistrySave", Cli(n::A_REGISTRY_SAVE), false),
    ("Read.RosterMembers", Cli(n::A_ROSTER_READ_MEMBERS), false),
    ("Read.NameCard", Cli(n::A_NAME_CARD), false),
    ("Read.GuildCard", Cli(n::A_GUILD_CARD), false),
    ("Read.GuildFollow", Cli(n::A_GUILD), false),
    ("Read.CardLookup", Cli(n::A_GUILD_CARD), false),
    ("Read.SeatStatus", Cli(n::R_FETCH_VERB), false),
    ("Read.KitsKeep", Cli(n::A_KITS_KEEP), false),
    ("Read.VenueCode", Cli(n::V_VENUE_CHECK), false),
    ("Read.NoteExport", Cli(n::A_PAPERS_NOTE_EXPORT), false),
    ("Read.AuditInput", Cli(n::V_AUDIT), false),
    ("Read.VerdictExport", Cli(n::V_JUDGMENT_EXPORT), false),
    ("Read.KitFetch", Cli(n::V_KIT_FETCH), false),
    ("Read.ArchiveAudit", Cli(n::V_AUDIT), false),
    ("Read.ReportPair", Cli(n::P_PAIR), false),
    ("Read.RefusalPair", Cli(n::P_PAIR_REFUSAL), false),
    ("Read.InboxScan", ClientOnly, false),
    ("Read.ReferralList", Cli(n::V_REFERRAL_LIST), false),
    ("Read.PayoutCases", Cli(n::V_PAYOUT_CASES), false),
    ("Read.PayoutVerify", Cli(n::V_PAYOUT_VERIFY), false),
    ("Read.PayoutCode", ClientOnly, false),
    ("Read.ReferralEstimate", ClientOnly, false),
    ("Read.SplitEstimate", ClientOnly, false),
    ("Read.SplitStandard", ClientOnly, false),
    ("Read.WalletGoes", ClientOnly, false),
    ("Read.EngageEstimate", ClientOnly, false),
    ("Read.DropKind", ClientOnly, false),
    ("Read.Watch", ClientOnly, false),
    ("Read.Ledger", ClientOnly, false),
    ("Read.VerifierBooks", ClientOnly, false),
    ("Read.RosterBook", ClientOnly, false),
    ("Read.ChainAlign", Cli(n::A_CHAIN_ALIGN), false),
    ("Read.CarryPlan", Cli(n::A_CHAIN_ADD), false),
    ("Read.WalletGas", Cli(n::A_WALLET), false),
    ("Read.CarryNeed", Cli(n::A_CHAIN_ADD), false),
    ("Read.DraftCarry", Cli(n::A_DRAFT_CARRY), false),
    ("Read.TokenList", Cli(n::A_TOKEN_LIST), false),
    ("Read.Bridge", Cli(n::A_CHAIN_BRIDGE_LIST), false),
    ("Read.BridgeTrial", Cli(n::A_CHAIN_BRIDGE), false),
    ("Read.EthSendTrial", Cli(n::A_WALLET_SEND), false),
    ("Read.RotateCost", Cli(n::V_JUDGE_SUCCEED), false),
    ("Record.LabelParty", Cli(n::A_PARTY_LABEL), false),
    ("Record.WriteBench", Cli(n::A_BENCH_WRITE), false),
    ("Record.SetRouter", Cli(n::A_ROUTER_SET), false),
    ("Record.SetDrawer", Cli(n::A_DRAW_KEY_SET), false),
    ("Record.SaveJudgeDraft", Cli(n::A_DRAFT_SAVE), false),
    ("Record.SaveJudgeCard", Cli(n::A_CARD_SAVE), false),
    ("Record.SaveRoster", Cli(n::A_ROSTER_DRAFT_SAVE), false),
    ("Record.SaveGuildCard", Cli(n::A_GUILD_CARD_DRAFT_SAVE), false),
    ("Record.LabelMember", Cli(n::A_MEMBER_LABEL), false),
    ("Record.BookAdd", Cli(n::A_ADDRBOOK_ADD), false),
    ("Record.BookRename", Cli(n::A_ADDRBOOK_RENAME), false),
    ("Record.BookReaddress", Cli(n::A_ADDRBOOK_READDRESS), false),
    ("Record.BookRemove", Cli(n::A_ADDRBOOK_REMOVE), false),
    ("Record.DisposeComplaint", Cli(n::A_COMPLAINT_DISPOSE), false),
    ("Record.ImportDispatch", Cli(n::A_PAPERS_IMPORT), false),
    ("Record.ExportProtocolTable", Cli(n::A_PROTOCOL_EXPORT), false),
    ("Record.SaveProtocol", Cli(n::A_PROTOCOL_SAVE), false),
    ("Record.ShelveInvitation", Cli(n::A_INVITATION_SHELVE), false),
    ("Record.ReceiveRequest", Cli(n::A_INVITATION_RECEIVE), false),
    ("Record.SetKitDir", Cli(n::A_ZIKARON_DIR), false),
    ("Record.SetSilenceOptions", Cli(n::A_SILENCE_OPTIONS), false),
    ("Record.SetAuditOptions", Cli(n::A_AUDIT_OPTIONS), false),
    ("Record.SaveSeatReport", Cli(n::A_SEAT_REPORT_SAVE), false),
    ("Record.KeepPrecedentIndex", Cli(n::A_PRECEDENT_INDEX), false),
    ("Record.ImportPanelPaper", Cli(n::A_PANEL_IMPORT), false),
    ("Record.ClaimEngagement", Cli(n::A_PANEL_CLAIM), false),
    ("Record.FileAdmission", Cli(n::A_ADMISSION), false),
    ("Record.SetPayout", Cli(n::A_PAYOUT_SET), false),
    ("Record.AddToken", Cli(n::A_TOKEN_ADD), false),
    ("Record.SetTokenDecimals", Cli(n::A_TOKEN_DECIMALS), false),
    ("Record.RemoveToken", Cli(n::A_TOKEN_REMOVE), false),
    ("Record.ReceiveAccount", Cli(n::A_ACCOUNT_RECEIVE), false),
    ("Record.TakeOver", Cli(n::A_ACCOUNT_TAKE_OVER), false),
    ("Record.SaveTemplates", Cli(n::A_CLAUSE_TEMPLATE), false),
    ("Record.ReleaseSubscription", Cli(n::A_PANEL_RELEASE), false),
    ("Record.MakeInvitation", Cli(n::A_PANEL_INVITE), false),
    ("Record.KeepListed", Cli(n::A_ROSTER_KEEP), false),
    ("Record.VouchListed", Cli(n::A_ROSTER_KEEP), false),
    ("Record.RemoveListed", Cli(n::A_ROSTER_REMOVE), false),
    ("Record.DestroyHeld", Cli(n::A_DOSSIER_DESTROY), false),
    ("Record.TakePack", Cli(n::A_CASE_PACK), false),
    ("Record.SaveVerdictDraft", Cli(n::A_VERDICT_DRAFT), false),
    ("Record.SaveWalletPrefs", Cli(n::A_WALLET_REMIND), false),
    ("Record.Adopt", Cli(n::A_ADOPT), false),
];

pub const CARRIERS: [&str; 8] = ["Sign", "Desk", "LongRead", "Read", "ReadAgain", "Export", "StartRun", "Record"];

pub const BOTH: [Row; 1] = [("Sign.RosterStatus", Cli(n::R_RETIRE_VERB), true)];

fn rows() -> impl Iterator<Item = &'static Row> {
    FAMILY.iter().chain(DESK.iter()).chain(BOTH.iter())
}

pub fn answers(verb: &str) -> bool {
    rows().any(|(_, v, _)| *v == Cli(verb_static(verb)))
}

pub fn sends(verb: &str) -> bool {
    rows().any(|(_, v, s)| *s && matches!(v, Cli(x) if *x == verb))
}

fn verb_static(verb: &str) -> &'static str {
    rows().find_map(|(_, v, _)| match v {
        Cli(x) if *x == verb => Some(*x),
        _ => None,
    })
    .unwrap_or("")
}

pub fn of_desk(name: &str) -> Verb {
    DESK.iter().find(|(k, _, _)| *k == name).map_or(ClientOnly, |(_, v, _)| *v)
}

macro_rules! named {
    ($(#[$em:meta])* pub enum $closed:ident { $( $(#[$m:meta])* $name:ident $( ( $($tup:tt)* ) )? $( { $($body:tt)* } )? ),* $(,)? }) => {
        $(#[$em])*
        pub enum $closed { $( $(#[$m])* $name $( ( $($tup)* ) )? $( { $($body)* } )? ),* }

        impl $closed {
            pub const NAMES: &'static [&'static str] = &[$(stringify!($name)),*];

            #[allow(dead_code)]
            pub fn name(&self) -> &'static str {
                match self {
                    $( $closed::$name { .. } => stringify!($name), )*
                }
            }
        }
    };
}
pub(crate) use named;

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(t: &[Row]) -> Vec<&'static str> {
        let mut k: Vec<&'static str> = t.iter().map(|(k, _, _)| *k).collect();
        k.sort();
        k
    }

    #[test]
    fn every_press_has_a_row_and_every_row_a_press() {
        let mut family: Vec<&str> = crate::action::Action::NAMES.to_vec();
        family.sort();
        assert_eq!(keys(&FAMILY), family, "the family's action table");
        let mut desk: Vec<String> = crate::desk_action::Action::NAMES.iter().filter(|n| !CARRIERS.contains(n)).map(|n| n.to_string()).collect();
        let carried = |group: &str, names: &[&str]| names.iter().map(|n| format!("{group}.{n}")).collect::<Vec<_>>();
        desk.extend(carried("Sign", crate::work::Signing::NAMES));
        desk.extend(carried("Desk", crate::work::DeskJob::NAMES));
        desk.extend(carried("LongRead", crate::work::Reading::NAMES));
        desk.extend(crate::desk_task::Read::ALL.iter().map(|r| format!("Read.{r:?}")));
        desk.extend(carried("Export", crate::desk_action::ExportHow::NAMES));
        desk.extend(carried("StartRun", crate::desk_action::Run::NAMES));
        desk.extend(carried("Record", crate::desk_action::Record::NAMES));
        desk.sort();
        assert_eq!(keys(&DESK).iter().map(|k| k.to_string()).collect::<Vec<_>>(), desk, "this desk's action table");
        for c in CARRIERS {
            assert!(crate::desk_action::Action::NAMES.contains(&c), "{c} carries presses");
        }
    }

    #[test]
    fn every_exit_of_the_command_line_is_one_of_the_windows() {
        for v in galeed_cli::exit::Verb::ALL {
            if let Some(e) = v.exit() {
                assert!(crate::exit::Act::ALL.iter().any(|a| a.exit() == Some(e)), "{v:?}: the window has no press for {e:?}");
            }
        }
    }

    #[test]
    fn each_verb_is_the_command_lines_and_window_only_presses_are_closed() {
        for (k, v, _) in rows() {
            if let Cli(verb) = v {
                assert!(galeed_cli::verbs::VERBS.contains(verb), "{k}: {verb} is not a verb of the command line");
            }
        }
        let mut only: Vec<&str> = rows().filter(|(_, v, _)| *v == ClientOnly).map(|(k, _, _)| *k).collect();
        only.sort();
        let mut closed = CLIENT_ONLY.to_vec();
        closed.sort();
        assert_eq!(only, closed);
    }
}
