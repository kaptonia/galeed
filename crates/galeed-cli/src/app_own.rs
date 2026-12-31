use crate::cmd::{Opts, Spec, Verb};
use crate::names as n;
use std::sync::OnceLock;

pub trait Port: Send + Sync {
    fn run(&self, verb: &'static str, o: &Opts) -> Verb;

    fn family_row(&self, verb: &str) -> Option<Vec<&'static str>>;

    fn is_local(&self, verb: &str) -> bool;

    fn genesis_asked(&self, data: &std::path::Path, home: &str, key: &str, o: &Opts) -> Result<Result<Vec<u64>, galeed::json::Value>, crate::cmd::Misuse> {
        let _ = (data, home, key, o);
        Ok(Ok(Vec::new()))
    }

    fn home_doc_basis(&self, data: &std::path::Path, account: &str, chain: u64) -> Option<Result<Wide, galeed::json::Value>> {
        let _ = (data, account, chain);
        None
    }

    fn keep_doc(&self, data: &std::path::Path, account: &str, entry_id: &str, doc: &[u8]) -> Result<(), String> {
        let _ = (data, account, entry_id, doc);
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wide {
    pub basis: galeed::json::Value,
    pub issued: u64,
    pub rows: Vec<crate::net::Row>,
}

pub fn home_doc_basis(data: &std::path::Path, account: &str, chain: u64) -> Option<Result<Wide, galeed::json::Value>> {
    PORT.get().and_then(|p| p.home_doc_basis(data, account, chain))
}

pub fn keep_doc(data: &std::path::Path, account: &str, entry_id: &str, doc: &[u8]) -> Result<(), String> {
    match PORT.get() {
        Some(p) => p.keep_doc(data, account, entry_id, doc),
        None => Ok(()),
    }
}

static PORT: OnceLock<&'static dyn Port> = OnceLock::new();

pub fn install(p: &'static dyn Port) {
    let _ = PORT.set(p);
}

pub fn family_row(verb: &str) -> Option<Vec<&'static str>> {
    PORT.get().and_then(|p| p.family_row(verb))
}

pub fn is_local(verb: &str) -> bool {
    PORT.get().is_some_and(|p| p.is_local(verb))
}

pub fn genesis_asked(data: &std::path::Path, home: &str, key: &str, o: &Opts) -> Result<Result<Vec<u64>, galeed::json::Value>, crate::cmd::Misuse> {
    match PORT.get() {
        Some(p) => p.genesis_asked(data, home, key, o),
        None => Ok(Ok(Vec::new())),
    }
}

pub(crate) fn by_app(verb: &'static str, o: &Opts) -> Verb {
    match PORT.get() {
        Some(p) => p.run(verb, o),
        None => Ok(crate::vault_own::refused(crate::vault_own::NO_DESK)),
    }
}

macro_rules! switch_flag {
    (switch $s:path) => {
        $s
    };
}

macro_rules! app_verbs {
    ($( $f:ident = $name:path { single: [$($s:path $(as $k:ident)?),* $(,)?], multi: [$($m:expr),* $(,)?] $(, dirs: [$($d:expr),* $(,)?])? } ;)*) => {
        $( fn $f(o: &Opts) -> Verb { by_app($name, o) } )*

        pub const ROWS: &[(&str, &Spec, crate::rows_own::Run)] = &[
            $( ($name, &Spec { single: &[$($s,)* n::O_VAULT], multi: &[$($m),*], dirs: &[n::O_KIT_DIR $($(, $d)*)?], switches: &[$($(switch_flag!($k $s),)?)*] }, $f) ),*
        ];
    };
}

app_verbs! {
    party_label = n::A_PARTY_LABEL { single: [n::O_DATA, n::O_ROOT, n::O_ADDRESS, n::O_LABEL], multi: [] };
    member_label = n::A_MEMBER_LABEL { single: [n::O_DATA, n::O_GUILD, n::O_ADDRESS, n::O_LABEL], multi: [] };
    complaint_receive = n::A_COMPLAINT_RECEIVE { single: [n::O_DATA, n::O_GUILD, n::O_FILE, n::O_START_BLOCK, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    complaint_dispose = n::A_COMPLAINT_DISPOSE { single: [n::O_DATA, n::O_GUILD, n::O_ID, n::O_DISPOSITION, n::O_NOTE], multi: [] };
    complaint_carry = n::A_COMPLAINT_CARRY { single: [n::O_DATA, n::O_GUILD, n::O_ID, n::O_START_BLOCK, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    panel_draw = n::A_PANEL_DRAW { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_FROM, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    papers_import = n::A_PAPERS_IMPORT { single: [n::O_DATA, n::O_VERIFIER, n::O_FILE, n::O_AUDIT], multi: [] };
    protocol_export = n::A_PROTOCOL_EXPORT { single: [n::O_DATA, n::O_VERIFIER, n::O_DIR], multi: [] };
    protocol_save = n::A_PROTOCOL_SAVE { single: [n::O_DATA, n::O_VERIFIER, n::O_FILE, n::O_HASH], multi: [] };
    invitation_shelve = n::A_INVITATION_SHELVE { single: [n::O_DATA, n::O_VERIFIER, n::O_FROM], multi: [] };
    invitation_receive = n::A_INVITATION_RECEIVE { single: [n::O_DATA, n::O_VERIFIER, n::O_FILE], multi: [] };
    zikaron_dir = n::A_ZIKARON_DIR { single: [n::O_DATA, n::O_ROOT, n::O_DIR], multi: [] };
    kits_keep = n::A_KITS_KEEP { single: [n::O_DATA, n::O_AS, n::O_KEY], multi: [] };
    keybinding_current = n::A_KEYBINDING_CURRENT { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CHAIN, n::O_START_BLOCK, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    guild_dues = n::V_GUILD_DUES { single: [n::O_DATA, n::O_ROOT, n::O_GUILD, n::O_FROM, n::O_TO, n::O_CHAIN, n::O_REGISTRY, n::O_START_BLOCK, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    roster_dues = n::R_DUES_VERB { single: [n::O_DATA, n::O_GUILD, n::O_FROM, n::O_TO, n::O_LOGS, n::O_CHAIN, n::O_REGISTRY, n::O_START_BLOCK, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    silence_options = n::A_SILENCE_OPTIONS { single: [n::O_DATA, n::O_GUILD, n::O_DAYS, n::O_NEAR_DAYS], multi: [] };
    audit_options = n::A_AUDIT_OPTIONS { single: [n::O_DATA, n::O_GUILD, n::O_AUTO as switch, n::O_KITS, n::O_CLEAR as switch], multi: [] };
    seat_report_save = n::A_SEAT_REPORT_SAVE { single: [n::O_DATA, n::O_GUILD, n::O_FILE], multi: [] };
    panel_import = n::A_PANEL_IMPORT { single: [n::O_DATA, n::O_GUILD, n::O_KIND, n::O_FILE, n::O_START_BLOCK, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    panel_claim = n::A_PANEL_CLAIM { single: [n::O_DATA, n::O_GUILD, n::O_VERIFIER, n::O_NOTE, n::O_MEMO, n::O_CLOSE as switch], multi: [] };
    panel_release = n::A_PANEL_RELEASE { single: [n::O_DATA, n::O_ROOT, n::O_VERIFIER], multi: [] };
    panel_invite = n::A_PANEL_INVITE { single: [n::O_DATA, n::O_ROOT, n::O_SEAT, n::O_VERIFIER, n::O_DIR], multi: [] };
    roster_read_members = n::A_ROSTER_READ_MEMBERS { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_JUDGE, n::O_START_BLOCK, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    name_card = n::A_NAME_CARD { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_JUDGE], multi: [] };
    guild_card = n::A_GUILD_CARD { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_GUILD], multi: [] };
    open_sealed = n::A_OPEN_SEALED { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CASE, n::O_MANIFEST, n::O_FROM], multi: [] };
    roster_keep = n::A_ROSTER_KEEP { single: [n::O_DATA, n::O_GUILD, n::O_LISTED, n::O_FIN as switch, n::O_START_BLOCK, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    payout_set = n::A_PAYOUT_SET { single: [n::O_DATA, n::O_ROOT, n::O_ADDRESS], multi: [] };
    payout_read = n::A_PAYOUT_READ { single: [n::O_DATA, n::O_ROOT], multi: [] };
    token_add = n::A_TOKEN_ADD { single: [n::O_DATA, n::O_TOKEN, n::O_LABEL, n::O_DECIMALS, n::O_CHAIN, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    token_decimals = n::A_TOKEN_DECIMALS { single: [n::O_DATA, n::O_TOKEN, n::O_DECIMALS, n::O_CHAIN], multi: [] };
    token_remove = n::A_TOKEN_REMOVE { single: [n::O_DATA, n::O_TOKEN, n::O_CHAIN], multi: [] };
    token_list = n::A_TOKEN_LIST { single: [n::O_DATA, n::O_ROOT, n::O_CHAIN], multi: [] };
    account_receive = n::A_ACCOUNT_RECEIVE { single: [n::O_DATA, n::O_ROOT, n::O_DIR], multi: [] };
    account_take_over = n::A_ACCOUNT_TAKE_OVER { single: [n::O_DATA, n::O_ROOT, n::O_HANDOFF], multi: [] };
    account_hand_over = n::A_ACCOUNT_HAND_OVER { single: [n::O_DATA, n::O_ROOT, n::O_OUT], multi: [] };
    verdict_draft = n::A_VERDICT_DRAFT { single: [n::O_DATA, n::O_ROOT, n::O_CASE, n::O_SEAT, n::O_FILE], multi: [] };
    adopt = n::A_ADOPT { single: [n::O_DATA, n::O_ROOT, n::O_DIR], multi: [] };
    case_pack = n::A_CASE_PACK { single: [n::O_DATA, n::O_ROOT, n::O_CASE, n::O_MANIFEST, n::O_FILE, n::O_NOW, n::O_START_BLOCK, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    precedent_index = n::A_PRECEDENT_INDEX { single: [n::O_DATA, n::O_ROOT], multi: [] };
    dossier_destroy = n::A_DOSSIER_DESTROY { single: [n::O_DATA, n::O_ROOT], multi: [] };
    clause_template = n::A_CLAUSE_TEMPLATE { single: [n::O_DATA, n::O_ROOT, n::O_CATEGORY, n::O_NAME, n::O_FILE], multi: [] };
    wallet_remind = n::A_WALLET_REMIND { single: [n::O_DATA, n::O_ROOT, n::O_EVERY, n::O_DAYS, n::O_AUTO_REGISTER as switch], multi: [] };
    roster_remove = n::A_ROSTER_REMOVE { single: [n::O_DATA, n::O_GUILD, n::O_LISTED], multi: [] };
    roster_adopt = n::A_ROSTER_ADOPT { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_START_BLOCK, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    amanah_status = n::A_AMANAH_STATUS { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_OPEN as switch, n::O_REPLAY, n::O_RECORD], multi: [] };
    exit_note = n::A_EXIT_NOTE { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_FILE], multi: [] };
    complaint_anchor = n::A_COMPLAINT_ANCHOR { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_ID], multi: [] };
    seat_report_send = n::A_SEAT_REPORT_SEND { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_FILE], multi: [] };
    papers_abandon = n::A_PAPERS_ABANDON { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_NOTE, n::O_REASON, n::O_NOW], multi: [] };
    papers_note_export = n::A_PAPERS_NOTE_EXPORT { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_NOTE, n::O_DIR], multi: [] };
    papers_abandon_export = n::A_PAPERS_ABANDON_EXPORT { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_NOTE, n::O_DIR], multi: [] };
    papers_report_pack = n::A_PAPERS_REPORT_PACK { single: [n::O_CHECK_ONLY as switch, n::O_DATA, n::O_AS, n::O_KEY, n::O_NOTE, n::O_BODY, n::O_TEXT, n::O_FILE, n::O_RECIPIENT, n::O_RECIPIENT_FILE, n::O_KIT, n::O_KIT_DIR, n::O_DIR, n::O_NOW, n::O_REPLAY, n::O_RECORD], multi: [] };
    papers_report_commit = n::A_PAPERS_REPORT_COMMIT { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_NOTE], multi: [] };
    papers_service_migrate = n::A_PAPERS_SERVICE_MIGRATE { single: [n::O_ESTIMATE as switch, n::O_DATA, n::O_AS, n::O_KEY, n::O_TO, n::O_TO_KEY_FILE, n::O_REQUEST, n::O_OUT, n::O_NOW, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [] };
    succession_accede = n::A_SUCCESSION_ACCEDE { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_HOLDER, n::O_DECLARATION, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    succession_request = n::A_SUCCESSION_REQUEST { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_HOLDER, n::O_OUT, n::O_START_BLOCK, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    succession_sweep = n::A_SUCCESSION_SWEEP { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CHAIN, n::O_PAYOUT, n::O_LEAVE as switch, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    venue_accept = n::V_VENUE_ACCEPT { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CONTRACT, n::O_CHAIN, n::O_CASE, n::O_SEAT, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    venue_payout = n::V_VENUE_PAYOUT { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CONTRACT, n::O_CHAIN, n::O_PAYOUT, n::O_HOLDER, n::O_ALL as switch, n::O_CODE_HASH, n::O_FROM_BLOCK, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    venue_withdraw = n::V_VENUE_WITHDRAW { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CONTRACT, n::O_CHAIN, n::O_TOKEN, n::O_HOLDER, n::O_ALL as switch, n::O_CODE_HASH, n::O_FROM_BLOCK, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    split_release = n::V_SPLIT_RELEASE { single: [n::O_ESTIMATE as switch, n::O_DATA, n::O_AS, n::O_KEY, n::O_SPLIT, n::O_CHAIN, n::O_TOKEN, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    venue_resign = n::V_VENUE_RESIGN { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CONTRACT, n::O_CHAIN, n::O_CASE, n::O_SEAT, n::O_CATEGORY, n::O_CLAUSE, n::O_STATEMENT, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    venue_rule = n::V_VENUE_RULE { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CONTRACT, n::O_CHAIN, n::O_CASE, n::O_SEAT, n::O_RUNG, n::O_VERDICT, n::O_EXTRA, n::O_NOW, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    judge_succeed = n::V_JUDGE_SUCCEED { single: [n::O_ESTIMATE as switch, n::O_DATA, n::O_AS, n::O_KEY, n::O_TO, n::O_TO_KEY_FILE, n::O_REQUEST, n::O_OUT, n::O_REASON, n::O_STATEMENT, n::O_NOW, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    resend = n::V_RESEND { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_TX, n::O_CAP, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    guild_join = n::V_GUILD_JOIN { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_GUILD, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    guild_leave = n::V_GUILD_LEAVE { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_GUILD, n::O_NOTE_MD, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    referral_declare = n::V_REFERRAL_DECLARE { single: [n::O_ESTIMATE as switch, n::O_DATA, n::O_AS, n::O_KEY, n::O_BROKER, n::O_SPLIT as switch, n::O_PAYOUT, n::O_FROM, n::O_UNTIL, n::O_NOTE_MD, n::O_REPLACES, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC, n::O_SEGMENT] };
    referral_publish = n::V_REFERRAL_PUBLISH { single: [n::O_ESTIMATE as switch, n::O_DATA, n::O_AS, n::O_KEY, n::O_BROKER, n::O_SPLIT as switch, n::O_PAYOUT, n::O_GUILD_BPS, n::O_GUILD_PAYEE, n::O_FROM, n::O_UNTIL, n::O_NOTE_MD, n::O_REPLACES, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC, n::O_SEGMENT] };
    referral_client_add = n::V_REFERRAL_CLIENT_ADD { single: [n::O_ESTIMATE as switch, n::O_DATA, n::O_AS, n::O_KEY, n::O_DECLARATION, n::O_CLIENT, n::O_UNTIL, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    referral_list = n::V_REFERRAL_LIST { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_ISSUER, n::O_DECLARATION, n::O_CHAIN, n::O_REGISTRY, n::O_START_BLOCK, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    payout_cases = n::V_PAYOUT_CASES { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_START_BLOCK, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    payout_verify = n::V_PAYOUT_VERIFY { single: [n::O_DATA, n::O_AS, n::O_ISSUER, n::O_CONTRACT, n::O_CASE, n::O_SEAT, n::O_CHAIN, n::O_REGISTRY, n::O_START_BLOCK, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    dues_declare = n::V_DUES_DECLARE { single: [n::O_ESTIMATE as switch, n::O_DATA, n::O_AS, n::O_KEY, n::O_SPLIT as switch, n::O_PAYOUT, n::O_GUILD_PAYEE, n::O_DUES_BPS, n::O_FROM, n::O_UNTIL, n::O_NOTE_MD, n::O_STOP as switch, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    dues_list = n::V_DUES_LIST { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_ISSUER, n::O_CHAIN, n::O_REGISTRY, n::O_START_BLOCK, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    amanah_publish = n::V_AMANAH_PUBLISH { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_DRAFT, n::O_NAME, n::O_DOC_OUT, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    roster_publish = n::R_PUBLISH_VERB { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_BUILD, n::O_RECEIPT, n::O_ASK, n::O_NOW, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    roster_retire = n::R_RETIRE_VERB { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_ASK, n::O_NOW, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    roster_resume = n::R_RESUME_VERB { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_ASK, n::O_NOW, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    roster_succeed = n::R_SUCCEED_VERB { single: [n::O_ESTIMATE as switch, n::O_DATA, n::O_AS, n::O_KEY, n::O_TO, n::O_TO_KEY_FILE, n::O_REQUEST, n::O_OUT, n::O_ASK, n::O_NOW, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    panel_engage = n::P_ENGAGE_VERB { single: [n::O_ESTIMATE as switch, n::O_DATA, n::O_AS, n::O_KEY, n::O_VENUE, n::O_VENUE_CODE_HASH, n::O_PANEL_BOOK, n::O_STANDARD_CODE_HASH, n::O_ROUTER, n::O_EXPIRES, n::O_ASK, n::O_NOW, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    panel_engage_landed = n::P_ENGAGE_LANDED_VERB { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_TX, n::O_START_BLOCK, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    roster_proposal_execute = n::R_PROPOSAL_EXECUTE_VERB { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_HASH, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    papers_service_publish = n::P_SERVICE_PUBLISH { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_ACCEPT, n::O_REMOVE, n::O_CLEAR as switch, n::O_AGAIN as switch, n::O_NOW, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    venue_advance = n::V_VENUE_ADVANCE { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CONTRACT, n::O_CHAIN, n::O_CASE, n::O_SEAT, n::O_START_BLOCK, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    ledger_retrieve = n::A_LEDGER_RETRIEVE { single: [n::O_DATA, n::O_ROOT, n::O_FILE, n::O_REPLACE as switch, n::O_BACKUP_PASSWORD_FILE], multi: [] };
    registry_save = n::A_REGISTRY_SAVE { single: [n::O_DATA, n::O_ROOT, n::O_REGISTRY, n::O_START_BLOCK, n::O_CHAIN, n::O_BOOK_ADDRESS, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    endpoints_set = n::A_ENDPOINTS_SET { single: [n::O_DATA, n::O_ROOT, n::O_START_BLOCK, n::O_CHAIN, n::O_CLEAR as switch], multi: [n::O_RPC] };
    audit_forget = n::A_AUDIT_FORGET { single: [n::O_DATA, n::O_ROOT], multi: [] };
    notices = n::A_NOTICES { single: [n::O_DATA, n::O_ROOT], multi: [] };
    admission = n::A_ADMISSION { single: [n::O_CARRY as switch, n::O_DATA, n::O_GUILD, n::O_CANDIDATE, n::O_CONCLUSION, n::O_START_BLOCK, n::O_REPLAY, n::O_RECORD, n::O_KITS], multi: [n::O_RPC] };
    duty = n::A_DUTY { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_REPLAY, n::O_RECORD], multi: [] };
    cases = n::A_CASES { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_REPLAY, n::O_RECORD], multi: [] };
    dispatch_pointer = n::A_DISPATCH_POINTER { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_POINTER], multi: [] };
    successions = n::A_SUCCESSIONS { single: [n::O_DATA, n::O_AS, n::O_KEY], multi: [] };
    subscriptions = n::A_SUBSCRIPTIONS { single: [n::O_DATA, n::O_AS, n::O_KEY], multi: [] };
    papers_tracks = n::A_PAPERS_TRACKS { single: [n::O_DATA, n::O_AS, n::O_KEY], multi: [] };
    papers_subscriptions = n::A_PAPERS_SUBSCRIPTIONS { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_REPLAY, n::O_RECORD], multi: [] };
    roster_history = n::A_ROSTER_HISTORY { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_REPLAY, n::O_RECORD], multi: [] };
    guild = n::A_GUILD { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_POINTER], multi: [] };
    complaint_compare = n::A_COMPLAINT_COMPARE { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_ID, n::O_FROM, n::O_TO, n::O_REPLAY, n::O_RECORD], multi: [] };
    quality = n::A_QUALITY { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_REPLAY, n::O_RECORD], multi: [] };
    silence_deliver = n::A_SILENCE_DELIVER { single: [n::O_DATA, n::O_AS, n::O_KEY], multi: [] };
    network_check = n::A_NETWORK_CHECK { single: [n::O_DATA, n::O_ROOT], multi: [] };
    token_fill = n::A_TOKEN_FILL { single: [n::O_DATA, n::O_ROOT], multi: [] };
    submissions = n::A_SUBMISSIONS { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CASE, n::O_CONTRACT], multi: [] };
    wallet = n::A_WALLET { single: [n::O_DATA, n::O_AS, n::O_KEY], multi: [] };
    stuck = n::A_STUCK { single: [n::O_DATA, n::O_ROOT, n::O_TX], multi: [] };
    company = n::A_COMPANY { single: [n::O_DATA, n::O_AS, n::O_KEY], multi: [] };
    company_save = n::A_COMPANY_SAVE { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_COMPANY, n::O_OPEN as switch, n::O_TIME_CHECK as switch, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    roster_estimate = n::A_ROSTER_ESTIMATE { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_OUT], multi: [] };
    self_check = n::A_SELF_CHECK { single: [n::O_DATA], multi: [] };
    home_measure = n::A_HOME_MEASURE { single: [n::O_DATA], multi: [] };
    seat_switch = n::A_SEAT_SWITCH { single: [n::O_DATA, n::O_SEAT], multi: [] };
    seat_open = n::A_SEAT_OPEN { single: [n::O_DATA, n::O_SEAT, n::O_STATEMENT], multi: [] };
    identity_switch = n::A_IDENTITY_SWITCH { single: [n::O_DATA, n::O_ID], multi: [] };
    key_label = n::A_KEY_LABEL { single: [n::O_DATA, n::O_ID, n::O_LABEL], multi: [] };
    vault_reseal = n::A_VAULT_RESEAL { single: [n::O_DATA], multi: [] };
    vault_reset = n::A_VAULT_RESET { single: [n::O_DATA], multi: [] };
    key_words = n::A_KEY_WORDS { single: [n::O_DATA], multi: [] };
    key_primary = n::A_KEY_PRIMARY { single: [n::O_DATA, n::O_ID], multi: [] };
    vault_backup_peek = n::A_VAULT_BACKUP_PEEK { single: [n::O_DATA, n::O_FILE, n::O_BACKUP_PASSWORD_FILE], multi: [] };
    network_choose = n::A_NETWORK_CHOOSE { single: [n::O_DATA, n::O_NAME], multi: [] };
    home_change = n::A_HOME_CHANGE { single: [n::O_DATA, n::O_DIR], multi: [] };
    home_move = n::A_HOME_MOVE { single: [n::O_DATA, n::O_DIR], multi: [] };
    home_cap = n::A_HOME_CAP { single: [n::O_DATA, n::O_BYTES], multi: [] };
    reconcile = n::A_RECONCILE { single: [n::O_DATA], multi: [] };
    chain_read = n::A_CHAIN_READ { single: [n::O_DATA], multi: [] };
    audit_basis = n::A_AUDIT_BASIS { single: [n::O_DATA, n::O_CHAIN, n::O_REGISTRY, n::O_START_BLOCK], multi: [] };
    audit_every = n::A_AUDIT_EVERY { single: [n::O_DATA, n::O_SECS], multi: [] };
    auto_anchor = n::A_AUTO_ANCHOR { single: [n::O_DATA, n::O_AUTO as switch], multi: [] };
    anchor_estimate = n::A_ANCHOR_ESTIMATE { single: [n::O_DATA], multi: [] };
    anchor_resume = n::A_ANCHOR_RESUME { single: [n::O_DATA], multi: [] };
    anchor_bump = n::A_ANCHOR_BUMP { single: [n::O_DATA, n::O_TX, n::O_CAP], multi: [] };
    queue_entry = n::A_QUEUE_ENTRY { single: [n::O_DATA, n::O_ENTRY], multi: [] };
    zone_set = n::A_ZONE_SET { single: [n::O_DATA, n::O_ZONE], multi: [] };
    tail_check = n::A_TAIL_CHECK { single: [n::O_DATA], multi: [] };
    take_writer = n::A_TAKE_WRITER { single: [n::O_DATA, n::O_ROOT], multi: [] };
    cli_path = n::A_CLI_PATH { single: [n::O_DATA, n::O_OPEN as switch], multi: [] };
    proxy_set = n::A_PROXY_SET { single: [n::O_DATA, n::O_WAY], multi: [] };
    bench_write = n::A_BENCH_WRITE { single: [n::O_DATA, n::O_AS], multi: [] };
    roster_judge_add = n::A_ROSTER_JUDGE_ADD { single: [n::O_DATA, n::O_ROOT, n::O_ADDRESS], multi: [] };
    router_set = n::A_ROUTER_SET { single: [n::O_DATA, n::O_ROOT, n::O_ROUTER], multi: [] };
    draw_key_set = n::A_DRAW_KEY_SET { single: [n::O_DATA, n::O_ROOT, n::O_FROM], multi: [] };
    rest_mode = n::A_REST_MODE { single: [n::O_DATA, n::O_STATE as switch], multi: [] };
    judge_message_lines = n::A_MSG_LINES { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CASE, n::O_CONTRACT, n::O_CHAIN, n::O_CHECK, n::O_REPLAY, n::O_RECORD], multi: [] };
    judge_message_list = n::A_MSG_LIST { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CASE, n::O_CONTRACT, n::O_CHAIN, n::O_LINE, n::O_AFTER, n::O_COUNT, n::O_UNREAD as switch, n::O_MESSAGE, n::O_REPLAY, n::O_RECORD], multi: [] };
    judge_message_inbox = n::A_MSG_INBOX { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_REPLAY, n::O_RECORD], multi: [] };
    judge_message_status = n::A_MSG_STATUS { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CHECK as switch], multi: [] };
    judge_message_read = n::A_MSG_READ { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CASE, n::O_CONTRACT, n::O_CHAIN, n::O_LINE, n::O_THROUGH, n::O_REPLAY, n::O_RECORD], multi: [] };
    judge_message_send = n::A_MSG_SEND { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CASE, n::O_CONTRACT, n::O_CHAIN, n::O_LINE, n::O_TEXT, n::O_REPLAY, n::O_RECORD], multi: [] };
    judge_message_send_file = n::A_MSG_SEND_FILE { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CASE, n::O_CONTRACT, n::O_CHAIN, n::O_LINE, n::O_FILE, n::O_TEXT, n::O_REPLAY, n::O_RECORD], multi: [] };
    judge_message_resend = n::A_MSG_RESEND { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CASE, n::O_CONTRACT, n::O_CHAIN, n::O_MESSAGE, n::O_REPLAY, n::O_RECORD], multi: [] };
    judge_message_fetch = n::A_MSG_FETCH { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CASE, n::O_CONTRACT, n::O_CHAIN, n::O_MESSAGE, n::O_OUT, n::O_REPLAY, n::O_RECORD], multi: [], dirs: [n::O_OUT] };
    judge_message_mute = n::A_MSG_MUTE { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CASE, n::O_CONTRACT, n::O_CHAIN, n::O_STATE as switch], multi: [] };
    judge_message_receiving = n::A_MSG_RECEIVING { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CASE, n::O_CONTRACT, n::O_CHAIN, n::O_STATE as switch, n::O_REPLAY, n::O_RECORD], multi: [] };
    judge_settings_messages = n::A_MSG_SETTINGS { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_STATE as switch], multi: [] };
    judge_settings_inbox_add = n::A_MSG_INBOX_ADD { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_URL], multi: [] };
    judge_settings_inbox_remove = n::A_MSG_INBOX_REMOVE { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_URL], multi: [] };
    judge_settings_files_add = n::A_MSG_FILES_ADD { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_URL], multi: [] };
    judge_settings_files_remove = n::A_MSG_FILES_REMOVE { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_URL], multi: [] };
    judge_evidence_list = n::A_EV_LIST { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CASE, n::O_CONTRACT, n::O_CHAIN, n::O_REPLAY, n::O_RECORD], multi: [] };
    judge_evidence_save = n::A_EV_SAVE { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CASE, n::O_CONTRACT, n::O_CHAIN, n::O_MANIFEST, n::O_DIR, n::O_REPLAY, n::O_RECORD], multi: [], dirs: [n::O_DIR] };
    judge_evidence_add = n::A_EV_ADD { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CASE, n::O_CONTRACT, n::O_CHAIN, n::O_VERIFIER, n::O_FROM, n::O_MANIFEST, n::O_REPLAY, n::O_RECORD], multi: [n::O_FILE], dirs: [n::O_FROM] };
    judge_evidence_drop = n::A_EV_DROP { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CASE, n::O_CONTRACT, n::O_CHAIN, n::O_MANIFEST, n::O_REPLAY, n::O_RECORD], multi: [] };
    rest_add = n::A_REST_ADD { single: [n::O_DATA, n::O_CHAIN, n::O_BASE, n::O_REST_KEY_FILE], multi: [] };
    rest_remove = n::A_REST_REMOVE { single: [n::O_DATA, n::O_CHAIN, n::O_BASE], multi: [] };
    log_index_add = n::A_LOG_INDEX_ADD { single: [n::O_DATA, n::O_CHAIN, n::O_URL], multi: [] };
    log_index_remove = n::A_LOG_INDEX_REMOVE { single: [n::O_DATA, n::O_CHAIN, n::O_URL], multi: [] };
    log_asks = n::A_LOG_ASKS { single: [n::O_DATA, n::O_ASKS], multi: [] };
    chain_list = n::A_CHAIN_LIST { single: [n::O_DATA], multi: [] };
    chain_test = n::A_CHAIN_TEST { single: [n::O_DATA, n::O_PRESET, n::O_CHAIN, n::O_NAME, n::O_FROM_BLOCK, n::O_REGISTRY, n::O_BOOK_ADDRESS], multi: [n::O_ENDPOINT] };
    chain_add = n::A_CHAIN_ADD { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_PRESET, n::O_CHAIN, n::O_NAME, n::O_FROM_BLOCK, n::O_REGISTRY, n::O_BOOK_ADDRESS, n::O_REPLAY, n::O_RECORD], multi: [n::O_ENDPOINT, n::O_STANDARD_FROM_BLOCK, n::O_VENUE_ADDRESS, n::O_TOKEN_ADDRESS] };
    chain_remove = n::A_CHAIN_REMOVE { single: [n::O_DATA, n::O_CHAIN], multi: [] };
    chain_align = n::A_CHAIN_ALIGN { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_FIX as switch, n::O_HOME_RULINGS as switch, n::O_CHAIN, n::O_REPLAY, n::O_RECORD], multi: [] };
    chain_bridge = n::A_CHAIN_BRIDGE { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CHAIN, n::O_TO_CHAIN, n::O_AMOUNT, n::O_ESTIMATE as switch, n::O_NOW, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    wallet_send = n::A_WALLET_SEND { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_CHAIN, n::O_TO, n::O_TO_AGAIN, n::O_AMOUNT, n::O_ALL as switch, n::O_ESTIMATE as switch, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC] };
    chain_bridge_next = n::A_CHAIN_BRIDGE_NEXT { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_ID, n::O_ESTIMATE as switch, n::O_NOW, n::O_SENDS_OUT, n::O_REPLAY, n::O_RECORD], multi: [] };
    chain_bridge_list = n::A_CHAIN_BRIDGE_LIST { single: [n::O_DATA, n::O_AS, n::O_KEY, n::O_SCAN as switch, n::O_TX, n::O_CHAIN, n::O_NOW, n::O_REPLAY, n::O_RECORD], multi: [] };
    addrbook_list = n::A_ADDRBOOK_LIST { single: [n::O_DATA, n::O_ROOT, n::O_QUERY], multi: [] };
    addrbook_add = n::A_ADDRBOOK_ADD { single: [n::O_DATA, n::O_ROOT, n::O_ADDRESS, n::O_LABEL], multi: [] };
    addrbook_rename = n::A_ADDRBOOK_RENAME { single: [n::O_DATA, n::O_ROOT, n::O_ADDRESS, n::O_LABEL], multi: [] };
    addrbook_readdress = n::A_ADDRBOOK_READDRESS { single: [n::O_DATA, n::O_ROOT, n::O_ADDRESS, n::O_TO], multi: [] };
    addrbook_remove = n::A_ADDRBOOK_REMOVE { single: [n::O_DATA, n::O_ROOT, n::O_ADDRESS], multi: [] };
    face_consent = n::A_FACE_CONSENT { single: [n::O_DATA, n::O_IDENTITY, n::O_ROLE], multi: [] };
    draft_save = n::A_DRAFT_SAVE { single: [n::O_DATA, n::O_ROOT, n::O_FILE], multi: [] };
    draft_read = n::A_DRAFT_READ { single: [n::O_DATA, n::O_ROOT], multi: [] };
    draft_carry = n::A_DRAFT_CARRY { single: [n::O_DATA, n::O_ROOT, n::O_VENUE, n::O_CHAIN, n::O_START_BLOCK, n::O_REPLAY, n::O_RECORD], multi: [n::O_RPC, n::O_STANDARD_FROM_BLOCK, n::O_VENUE_ADDRESS, n::O_TOKEN_ADDRESS] };
    card_save = n::A_CARD_SAVE { single: [n::O_DATA, n::O_ROOT, n::O_NAME, n::O_HOME_PAGE, n::O_NOTE_MD], multi: [] };
    card_read = n::A_CARD_READ { single: [n::O_DATA, n::O_ROOT], multi: [] };
    roster_draft_save = n::A_ROSTER_DRAFT_SAVE { single: [n::O_DATA, n::O_ROOT, n::O_FILE], multi: [] };
    roster_draft_read = n::A_ROSTER_DRAFT_READ { single: [n::O_DATA, n::O_ROOT], multi: [] };
    covenant_draft_save = n::A_COVENANT_DRAFT_SAVE { single: [n::O_DATA, n::O_ROOT, n::O_FILE], multi: [] };
    covenant_draft_read = n::A_COVENANT_DRAFT_READ { single: [n::O_DATA, n::O_ROOT], multi: [] };
    guild_card_draft_save = n::A_GUILD_CARD_DRAFT_SAVE { single: [n::O_DATA, n::O_ROOT, n::O_NAME, n::O_HOME_PAGE, n::O_NOTE_MD], multi: [] };
    guild_card_draft_read = n::A_GUILD_CARD_DRAFT_READ { single: [n::O_DATA, n::O_ROOT], multi: [] };
}
