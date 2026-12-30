use crate::args::Args;
use crate::codes::{Key, Reason};
use crate::names as n;
use crate::out::{self, s, Answer};
use crate::verbs::Need;

pub const PROGRAM: &str = n::BINARY;

pub const WRITE: [&str; 3] = [n::O_LEDGER, n::O_ROOT, n::O_KEY];

const NEEDS: [(&str, &[Need]); 250] = [
    (n::A_BENCH_WRITE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_AS)]),
    (n::A_ROSTER_JUDGE_ADD, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_ADDRESS)]),
    (n::A_ROUTER_SET, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_ROUTER)]),
    (n::A_DRAW_KEY_SET, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_FROM)]),
    (n::A_REST_MODE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_STATE)]),
    (n::A_MSG_LINES, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_CASE), Need::Flag(n::O_CONTRACT)]),
    (n::A_MSG_LIST, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_CASE), Need::Flag(n::O_CONTRACT)]),
    (n::A_MSG_INBOX, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS])]),
    (n::A_MSG_STATUS, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS])]),
    (n::A_MSG_READ, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_CASE), Need::Flag(n::O_CONTRACT), Need::Flag(n::O_LINE)]),
    (n::A_MSG_SEND, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_CASE), Need::Flag(n::O_CONTRACT), Need::Flag(n::O_LINE), Need::Flag(n::O_TEXT)]),
    (n::A_MSG_SEND_FILE, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_CASE), Need::Flag(n::O_CONTRACT), Need::Flag(n::O_LINE), Need::Flag(n::O_FILE)]),
    (n::A_MSG_RESEND, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_CASE), Need::Flag(n::O_CONTRACT), Need::Flag(n::O_MESSAGE)]),
    (n::A_MSG_FETCH, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_CASE), Need::Flag(n::O_CONTRACT), Need::Flag(n::O_MESSAGE), Need::Flag(n::O_OUT)]),
    (n::A_MSG_MUTE, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_CASE), Need::Flag(n::O_CONTRACT), Need::Flag(n::O_STATE)]),
    (n::A_MSG_RECEIVING, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_CASE), Need::Flag(n::O_CONTRACT), Need::Flag(n::O_STATE)]),
    (n::A_MSG_SETTINGS, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_STATE)]),
    (n::A_MSG_INBOX_ADD, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_URL)]),
    (n::A_MSG_INBOX_REMOVE, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_URL)]),
    (n::A_MSG_FILES_ADD, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_URL)]),
    (n::A_MSG_FILES_REMOVE, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_URL)]),
    (n::A_EV_LIST, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_CASE), Need::Flag(n::O_CONTRACT)]),
    (n::A_EV_SAVE, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_CASE), Need::Flag(n::O_CONTRACT), Need::Flag(n::O_DIR)]),
    (n::A_EV_ADD, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_CASE), Need::Flag(n::O_CONTRACT), Need::OneOf(&[n::O_FILE, n::O_FROM, n::O_MANIFEST])]),
    (n::A_EV_DROP, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_CASE), Need::Flag(n::O_CONTRACT), Need::Flag(n::O_MANIFEST)]),
    (n::A_REST_ADD, &[Need::Flag(n::O_DATA), Need::Flag(n::O_BASE)]),
    (n::A_REST_REMOVE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_BASE)]),
    (n::A_LOG_INDEX_ADD, &[Need::Flag(n::O_DATA), Need::Flag(n::O_URL)]),
    (n::A_LOG_INDEX_REMOVE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_URL)]),
    (n::A_LOG_ASKS, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ASKS)]),
    (n::A_CHAIN_LIST, &[Need::Flag(n::O_DATA)]),
    (n::A_CHAIN_TEST, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_PRESET, n::O_CHAIN])]),
    (n::A_CHAIN_ADD, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_PRESET, n::O_CHAIN])]),
    (n::A_CHAIN_REMOVE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_CHAIN)]),
    (n::A_CHAIN_ALIGN, &[Need::Flag(n::O_DATA)]),
    (n::A_CHAIN_BRIDGE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_AMOUNT)]),
    (n::A_WALLET_SEND, &[Need::Flag(n::O_DATA), Need::Flag(n::O_TO), Need::OneOf(&[n::O_AMOUNT, n::O_ALL])]),
    (n::A_CHAIN_BRIDGE_LIST, &[Need::Flag(n::O_DATA)]),
    (n::A_CHAIN_BRIDGE_NEXT, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ID)]),
    (n::A_ADDRBOOK_LIST, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT)]),
    (n::A_ADDRBOOK_ADD, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_ADDRESS), Need::Flag(n::O_LABEL)]),
    (n::A_ADDRBOOK_RENAME, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_ADDRESS), Need::Flag(n::O_LABEL)]),
    (n::A_ADDRBOOK_READDRESS, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_ADDRESS), Need::Flag(n::O_TO)]),
    (n::A_ADDRBOOK_REMOVE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_ADDRESS)]),
    (n::V_ANCHOR, &[Need::OneOf(&[n::O_DATA, n::O_LEDGER])]),
    (n::V_INIT, &[Need::OneOf(&[n::O_KEY, n::O_VAULT]), Need::Flag(n::O_DATA), Need::Flag(n::O_STATEMENT)]),
    (n::V_AMANAH, &[Need::OneOf(&[n::O_KEY, n::O_VAULT]), Need::OneOf(&[n::O_DATA, n::O_LEDGER]), Need::Flag(n::O_VERSION), Need::Flag(n::O_TEXT)]),
    (n::V_JUDGMENT, &[Need::OneOf(&[n::O_KEY, n::O_VAULT]), Need::OneOf(&[n::O_DATA, n::O_LEDGER]), Need::Flag(n::O_AMANAH), Need::Flag(n::O_SUBJECT_CHAIN), Need::Flag(n::O_SUBJECT_CODE_HASH), Need::Flag(n::O_SUBJECT_CONTRACT), Need::Flag(n::O_SUBJECT_ID), Need::Flag(n::O_SEAT), Need::Flag(n::O_VERDICT), Need::Flag(n::O_RUNG)]),
    (n::V_RESIGNATION, &[Need::OneOf(&[n::O_KEY, n::O_VAULT]), Need::OneOf(&[n::O_DATA, n::O_LEDGER]), Need::Flag(n::O_AMANAH), Need::Flag(n::O_SUBJECT_CHAIN), Need::Flag(n::O_SUBJECT_CODE_HASH), Need::Flag(n::O_SUBJECT_CONTRACT), Need::Flag(n::O_SUBJECT_ID), Need::Flag(n::O_CATEGORY), Need::Flag(n::O_STATEMENT)]),
    (n::V_ANNOTATION, &[Need::OneOf(&[n::O_KEY, n::O_VAULT]), Need::OneOf(&[n::O_DATA, n::O_LEDGER]), Need::Flag(n::O_NOTE_MD)]),
    (n::V_SUCCESSION, &[Need::OneOf(&[n::O_KEY, n::O_VAULT]), Need::OneOf(&[n::O_DATA, n::O_LEDGER]), Need::Flag(n::O_TO), Need::Flag(n::O_KIND), Need::Flag(n::O_STATEMENT), Need::AnyOf(&[n::O_EFFECTIVE, n::O_NOW])]),
    (n::V_CLEAR_DELEGATION, &[Need::OneOf(&[n::O_KEY, n::O_VAULT]), Need::Flag(n::O_RPC)]),
    (n::V_KEYBINDING, &[Need::OneOf(&[n::O_KEY, n::O_VAULT]), Need::OneOf(&[n::O_DATA, n::O_LEDGER]), Need::AnyOf(&[n::O_EFFECTIVE, n::O_NOW])]),
    (n::V_DISPATCH, &[Need::OneOf(&[n::O_KEY, n::O_VAULT]), Need::OneOf(&[n::O_DATA, n::O_LEDGER]), Need::Flag(n::O_BODY)]),
    (n::V_ANCHOR_PENDING, &[Need::OneOf(&[n::O_KEY, n::O_VAULT]), Need::OneOf(&[n::O_DATA, n::O_LEDGER]), Need::Flag(n::O_ROOT), Need::Flag(n::O_RPC)]),
    (n::V_AUDIT, &[Need::Flag(n::O_ROOT)]),
    (n::V_PROOFKIT, &[Need::Flag(n::O_KIT)]),
    (n::V_SHOW, &[Need::OneOf(&[n::O_DATA, n::O_LEDGER]), Need::Flag(n::O_ROOT)]),
    (n::V_VERIFY, &[Need::Flag(n::O_ENTRY)]),
    (n::V_EXPORT, &[Need::Flag(n::O_ROOT), Need::Flag(n::O_DATA), Need::Flag(n::O_OUT)]),
    (n::V_IMPORT, &[Need::Flag(n::O_ROOT), Need::Flag(n::O_BUNDLE), Need::Flag(n::O_DATA)]),
    (n::V_KIT_FETCH, &[Need::OneOf(&[n::O_DATA, n::O_LEDGER]), Need::Flag(n::O_TX), Need::Flag(n::O_ENTRY), Need::Flag(n::O_REGISTRY), Need::Flag(n::O_ROOT)]),
    (n::KEY_NEW, &[Need::Flag(n::O_SEAT), Need::Flag(n::O_MNEMONIC_OUT), Need::Flag(n::O_DATA)]),
    (n::KEY_IMPORT, &[Need::OneOf(&[n::O_MNEMONIC_FILE, n::O_KEYSTORE]), Need::Flag(n::O_SEAT), Need::Flag(n::O_DATA)]),
    (n::KEY_EXPORT, &[Need::Flag(n::O_ADDRESS), Need::Flag(n::O_OUT), Need::Flag(n::O_KEYSTORE_PASSPHRASE_FILE), Need::Flag(n::O_DATA)]),
    (n::KEY_LIST, &[Need::Flag(n::O_DATA)]),
    (n::KEY_DELETE, &[Need::Flag(n::O_ADDRESS), Need::Flag(n::O_DATA)]),
    (n::VAULT_STATUS, &[Need::Flag(n::O_DATA)]),
    (n::VAULT_BACKUP, &[Need::Flag(n::O_DATA), Need::Flag(n::O_DIR), Need::Flag(n::O_NOW), Need::Flag(n::O_BACKUP_PASSWORD_FILE)]),
    (n::VAULT_INIT, &[Need::Flag(n::O_PASSCODE_FILE)]),
    (n::P_NOTE_SIGN, &[Need::OneOf(&[n::O_KEY, n::O_VAULT]), Need::Flag(n::O_DATA), Need::Flag(n::O_CASE), Need::Flag(n::O_DEADLINE), Need::Flag(n::O_PROTOCOL), Need::Flag(n::O_SCOPE), Need::Flag(n::O_VERIFIER), Need::Flag(n::O_OUT), Need::AnyOf(&[n::O_ISSUED, n::O_NOW])]),
    (n::P_NOTE_CHECK, &[Need::Flag(n::O_NOTE)]),
    (n::P_NOTE_ENTRY, &[Need::Flag(n::O_NOTE)]),
    (n::P_PASS_SIGN, &[Need::OneOf(&[n::O_KEY, n::O_VAULT]), Need::Flag(n::O_NOTE), Need::Flag(n::O_FROM), Need::Flag(n::O_TO)]),
    (n::P_PASS_CHECK, &[Need::Flag(n::O_PASS)]),
    (n::P_REPORT_SIGN, &[Need::OneOf(&[n::O_KEY, n::O_VAULT]), Need::Flag(n::O_NOTE), Need::Flag(n::O_MANIFEST), Need::Flag(n::O_PROTOCOL), Need::Flag(n::O_OUT), Need::AnyOf(&[n::O_AT, n::O_NOW])]),
    (n::P_REPORT_CHECK, &[Need::Flag(n::O_REPORT)]),
    (n::P_PAIR, &[Need::Flag(n::O_NOTE), Need::Flag(n::O_REPORT), Need::Flag(n::O_CURRENT)]),
    (n::P_REFUSAL_SIGN, &[Need::OneOf(&[n::O_KEY, n::O_VAULT]), Need::Flag(n::O_NOTE), Need::Flag(n::O_PASS), Need::AnyOf(&[n::O_AT, n::O_NOW])]),
    (n::P_REFUSAL_CHECK, &[Need::Flag(n::O_REFUSAL)]),
    (n::P_PAIR_REFUSAL, &[Need::Flag(n::O_REFUSAL), Need::Flag(n::O_CURRENT)]),
    (n::P_QR_ENCODE, &[Need::Flag(n::O_PASS), Need::Flag(n::O_NOTE)]),
    (n::P_QR_DECODE, &[Need::Flag(n::O_PAYLOAD)]),
    (n::P_DOOR, &[Need::Flag(n::O_NOTE)]),
    (n::P_RESOLVE_BENCH, &[Need::Flag(n::O_LOGS)]),
    (n::P_SERVICE_CHECK, &[Need::Flag(n::O_FILE)]),
    (n::P_SERVICE_OF, &[Need::Flag(n::O_ADDRESS), Need::Flag(n::O_REGISTRY), Need::Flag(n::O_RPC)]),
    (n::P_SERVING, &[Need::Flag(n::O_VERIFIER), Need::Flag(n::O_SUBSCRIBER), Need::Flag(n::O_REGISTRY), Need::Flag(n::O_RPC)]),
    (n::V_AMANAH_RESOLVE, &[Need::Flag(n::O_CONTRACT), Need::Flag(n::O_CASE), Need::Flag(n::O_SEAT), Need::Flag(n::O_RPC)]),
    (n::V_REGISTRY_DOC, &[Need::OneOf(&[n::O_KEY, n::O_VAULT]), Need::Flag(n::O_ENTRY)]),
    (n::V_JUDGE_DOC_PUBLISH, &[Need::OneOf(&[n::O_KEY, n::O_VAULT]), Need::OneOf(&[n::O_DATA, n::O_LEDGER]), Need::Flag(n::O_CODE_HASH), Need::Flag(n::O_RPC), Need::Flag(n::O_REGISTRY)]),
    (n::V_TERMS_VERIFY, &[Need::Flag(n::O_HASH), Need::Flag(n::O_FILE)]),
    (n::V_VENUE_CHECK, &[Need::Flag(n::O_CONTRACT), Need::Flag(n::O_CODE_HASH), Need::Flag(n::O_RPC)]),
    (n::V_VENUE_OUTCOME, &[Need::Flag(n::O_CONTRACT), Need::Flag(n::O_CASE), Need::Flag(n::O_SEAT), Need::Flag(n::O_RPC)]),
    (n::V_VENUE_DISCOVER, &[Need::AnyOf(&[n::O_AMANAH, n::O_CODE_HASH]), Need::Flag(n::O_FROM_BLOCK), Need::Flag(n::O_JUDGE), Need::Flag(n::O_RPC)]),
    (n::V_VENUE_ACCEPT_AUTO, &[Need::OneOf(&[n::O_KEY, n::O_VAULT]), Need::Flag(n::O_AMANAH), Need::Flag(n::O_RPC)]),
    (n::V_VENUE_COMMIT, &[Need::OneOf(&[n::O_KEY, n::O_VAULT]), Need::Flag(n::O_CONTRACT), Need::Flag(n::O_CASE), Need::Flag(n::O_MANIFEST_HASH), Need::Flag(n::O_RPC)]),
    (n::V_QUOTE_ENCODE, &[Need::Flag(n::O_CONTRACT), Need::Flag(n::O_VALUES), Need::Flag(n::O_RPC)]),
    (n::V_JUDGMENT_EXPORT, &[Need::OneOf(&[n::O_DATA, n::O_LEDGER]), Need::Flag(n::O_ROOT), Need::Flag(n::O_ENTRY)]),
    (n::V_DISCLAIM, &[Need::OneOf(&[n::O_KEY, n::O_VAULT]), Need::OneOf(&[n::O_DATA, n::O_LEDGER]), Need::Flag(n::O_NOTE_MD), Need::Flag(n::O_RESIGNATION)]),
    (n::R_BUILD_FAMILY, &[Need::Flag(n::O_DOC), Need::Flag(n::O_GUILD)]),
    (n::V_COVENANT_PUBLISH, &[Need::Flag(n::O_VERSION), Need::Flag(n::O_TEXT), Need::Flag(n::O_DATA)]),
    (n::V_GUILD_CARD_PUBLISH, &[Need::Flag(n::O_DATA)]),
    (n::R_DIFF_VERB, &[Need::Flag(n::O_GUILD), Need::Flag(n::O_BUILD), Need::Flag(n::O_LOGS)]),
    (n::R_FETCH_VERB, &[Need::Flag(n::O_REGISTRY), Need::Flag(n::O_FROM_BLOCK), Need::Flag(n::O_WHO), Need::Flag(n::O_RPC)]),
    (n::V_ROUTER_DEPLOY, &[Need::OneOf(&[n::O_KEY, n::O_VAULT]), Need::Flag(n::O_RPC)]),
    (n::R_VERIFY_VERB, &[Need::Flag(n::O_LOGS), Need::Flag(n::O_GUILD)]),
    (n::R_PROPOSAL_STATUS_VERB, &[Need::Flag(n::O_COMPANY), Need::Flag(n::O_FILE), Need::Flag(n::O_RPC)]),
    (n::V_BENCH_REPORT, &[Need::Flag(n::O_LOGS), Need::Flag(n::O_GUILD), Need::Flag(n::O_REGISTRY), Need::Flag(n::O_NOW), Need::Flag(n::O_RPC)]),
    (n::V_HAND_OVER, &[Need::Flag(n::O_LEDGER), Need::Flag(n::O_OUT)]),
    (n::V_TAKE_OVER, &[Need::Flag(n::O_LEDGER), Need::Flag(n::O_HANDOFF)]),
    (n::A_PARTY_LABEL, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_ADDRESS)]),
    (n::A_DRAFT_SAVE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_FILE)]),
    (n::A_DRAFT_READ, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT)]),
    (n::A_DRAFT_CARRY, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_VENUE), Need::Flag(n::O_CHAIN)]),
    (n::A_CARD_SAVE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT)]),
    (n::A_CARD_READ, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT)]),
    (n::A_ROSTER_DRAFT_SAVE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_FILE)]),
    (n::A_ROSTER_DRAFT_READ, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT)]),
    (n::A_COVENANT_DRAFT_SAVE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_FILE)]),
    (n::A_COVENANT_DRAFT_READ, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT)]),
    (n::A_GUILD_CARD_DRAFT_SAVE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT)]),
    (n::A_GUILD_CARD_DRAFT_READ, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT)]),
    (n::A_MEMBER_LABEL, &[Need::Flag(n::O_DATA), Need::Flag(n::O_GUILD), Need::Flag(n::O_ADDRESS)]),
    (n::A_COMPLAINT_RECEIVE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_GUILD), Need::Flag(n::O_FILE)]),
    (n::A_COMPLAINT_DISPOSE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_GUILD), Need::Flag(n::O_ID), Need::Flag(n::O_DISPOSITION)]),
    (n::A_COMPLAINT_CARRY, &[Need::Flag(n::O_DATA), Need::Flag(n::O_GUILD), Need::Flag(n::O_ID)]),
    (n::A_PANEL_DRAW, &[Need::Flag(n::O_DATA)]),
    (n::A_PAPERS_IMPORT, &[Need::Flag(n::O_DATA), Need::Flag(n::O_VERIFIER), Need::Flag(n::O_FILE)]),
    (n::A_PROTOCOL_EXPORT, &[Need::Flag(n::O_DATA), Need::Flag(n::O_VERIFIER)]),
    (n::A_PROTOCOL_SAVE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_VERIFIER), Need::Flag(n::O_FILE)]),
    (n::A_INVITATION_SHELVE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_VERIFIER), Need::Flag(n::O_FROM)]),
    (n::A_INVITATION_RECEIVE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_VERIFIER), Need::Flag(n::O_FILE)]),
    (n::A_ZIKARON_DIR, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_DIR)]),
    (n::A_KITS_KEEP, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS])]),
    (n::A_KEYBINDING_CURRENT, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS])]),
    (n::V_GUILD_DUES, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_GUILD), Need::Flag(n::O_REGISTRY)]),
    (n::R_DUES_VERB, &[Need::Flag(n::O_DATA), Need::Flag(n::O_GUILD), Need::Flag(n::O_REGISTRY), Need::Flag(n::O_LOGS)]),
    (n::A_SILENCE_OPTIONS, &[Need::Flag(n::O_DATA), Need::Flag(n::O_GUILD)]),
    (n::A_AUDIT_OPTIONS, &[Need::Flag(n::O_DATA), Need::Flag(n::O_GUILD)]),
    (n::A_SEAT_REPORT_SAVE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_FILE), Need::Flag(n::O_GUILD)]),
    (n::A_PANEL_IMPORT, &[Need::Flag(n::O_DATA), Need::Flag(n::O_KIND), Need::Flag(n::O_GUILD), Need::Flag(n::O_FILE)]),
    (n::A_PANEL_CLAIM, &[Need::Flag(n::O_DATA), Need::Flag(n::O_GUILD), Need::Flag(n::O_VERIFIER), Need::Flag(n::O_NOTE)]),
    (n::A_PANEL_RELEASE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_VERIFIER)]),
    (n::A_PANEL_INVITE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_SEAT), Need::Flag(n::O_VERIFIER), Need::Flag(n::O_DIR)]),
    (n::A_ROSTER_READ_MEMBERS, &[Need::Flag(n::O_DATA)]),
    (n::A_NAME_CARD, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS])]),
    (n::A_GUILD_CARD, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS])]),
    (n::A_OPEN_SEALED, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_CASE), Need::Flag(n::O_MANIFEST)]),
    (n::A_ROSTER_KEEP, &[Need::Flag(n::O_DATA), Need::Flag(n::O_GUILD), Need::Flag(n::O_LISTED)]),
    (n::A_PAYOUT_SET, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_ADDRESS)]),
    (n::A_PAYOUT_READ, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT)]),
    (n::A_TOKEN_ADD, &[Need::Flag(n::O_DATA), Need::Flag(n::O_TOKEN), Need::Flag(n::O_DECIMALS)]),
    (n::A_TOKEN_DECIMALS, &[Need::Flag(n::O_DATA), Need::Flag(n::O_TOKEN), Need::Flag(n::O_DECIMALS)]),
    (n::A_TOKEN_REMOVE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_TOKEN)]),
    (n::A_TOKEN_LIST, &[Need::Flag(n::O_DATA)]),
    (n::A_ACCOUNT_RECEIVE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_DIR)]),
    (n::A_ACCOUNT_TAKE_OVER, &[Need::Flag(n::O_DATA), Need::Flag(n::O_HANDOFF)]),
    (n::A_ACCOUNT_HAND_OVER, &[Need::Flag(n::O_DATA), Need::Flag(n::O_OUT)]),
    (n::A_VERDICT_DRAFT, &[Need::Flag(n::O_DATA), Need::Flag(n::O_FILE), Need::Flag(n::O_ROOT), Need::Flag(n::O_CASE)]),
    (n::A_ADOPT, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_DIR)]),
    (n::A_CASE_PACK, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_CASE), Need::Flag(n::O_MANIFEST), Need::Flag(n::O_FILE)]),
    (n::A_PRECEDENT_INDEX, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT)]),
    (n::A_DOSSIER_DESTROY, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT)]),
    (n::A_CLAUSE_TEMPLATE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_CATEGORY), Need::Flag(n::O_NAME), Need::Flag(n::O_FILE)]),
    (n::A_WALLET_REMIND, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::AnyOf(&[n::O_EVERY, n::O_DAYS, n::O_AUTO_REGISTER])]),
    (n::A_ROSTER_REMOVE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_GUILD), Need::Flag(n::O_LISTED)]),
    (n::A_ROSTER_ADOPT, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS])]),
    (n::A_AMANAH_STATUS, &[Need::Flag(n::O_DATA)]),
    (n::A_EXIT_NOTE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_FILE)]),
    (n::A_COMPLAINT_ANCHOR, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ID)]),
    (n::A_SEAT_REPORT_SEND, &[Need::Flag(n::O_DATA), Need::Flag(n::O_FILE)]),
    (n::A_PAPERS_ABANDON, &[Need::Flag(n::O_DATA), Need::Flag(n::O_NOTE), Need::Flag(n::O_REASON)]),
    (n::A_PAPERS_NOTE_EXPORT, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_NOTE)]),
    (n::A_PAPERS_ABANDON_EXPORT, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_NOTE)]),
    (n::A_PAPERS_REPORT_PACK, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_NOTE), Need::OneOf(&[n::O_BODY, n::O_FILE])]),
    (n::A_PAPERS_REPORT_COMMIT, &[Need::Flag(n::O_DATA), Need::Flag(n::O_NOTE)]),
    (n::A_PAPERS_SERVICE_MIGRATE, &[Need::OneOf(&[n::O_TO, n::O_TO_KEY_FILE, n::O_REQUEST]), Need::Flag(n::O_DATA)]),
    (n::A_SUCCESSION_ACCEDE, &[Need::OneOf(&[n::O_HOLDER, n::O_DECLARATION]), Need::Flag(n::O_DATA)]),
    (n::A_SUCCESSION_REQUEST, &[Need::Flag(n::O_DATA), Need::Flag(n::O_OUT), Need::Flag(n::O_HOLDER)]),
    (n::A_SUCCESSION_SWEEP, &[Need::Flag(n::O_DATA)]),
    (n::V_VENUE_ACCEPT, &[Need::Flag(n::O_DATA), Need::Flag(n::O_CONTRACT), Need::Flag(n::O_CASE), Need::Flag(n::O_SEAT)]),
    (n::V_VENUE_PAYOUT, &[Need::Flag(n::O_DATA), Need::Flag(n::O_PAYOUT)]),
    (n::V_VENUE_WITHDRAW, &[Need::Flag(n::O_DATA), Need::Flag(n::O_TOKEN)]),
    (n::V_SPLIT_RELEASE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_SPLIT), Need::Flag(n::O_TOKEN)]),
    (n::V_VENUE_RESIGN, &[Need::Flag(n::O_DATA), Need::Flag(n::O_CATEGORY), Need::Flag(n::O_STATEMENT), Need::Flag(n::O_CONTRACT), Need::Flag(n::O_CASE), Need::Flag(n::O_SEAT)]),
    (n::V_VENUE_RULE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_RUNG), Need::Flag(n::O_VERDICT), Need::Flag(n::O_CONTRACT), Need::Flag(n::O_CASE), Need::Flag(n::O_SEAT)]),
    (n::V_JUDGE_SUCCEED, &[Need::OneOf(&[n::O_TO, n::O_TO_KEY_FILE, n::O_REQUEST]), Need::Flag(n::O_DATA), Need::Flag(n::O_REASON), Need::Flag(n::O_STATEMENT)]),
    (n::V_RESEND, &[Need::Flag(n::O_DATA), Need::Flag(n::O_TX), Need::Flag(n::O_CAP)]),
    (n::V_GUILD_JOIN, &[Need::Flag(n::O_DATA), Need::Flag(n::O_GUILD)]),
    (n::V_GUILD_LEAVE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_GUILD)]),
    (n::V_REFERRAL_DECLARE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_BROKER), Need::Flag(n::O_SEGMENT), Need::OneOf(&[n::O_SPLIT, n::O_PAYOUT]), Need::Flag(n::O_FROM), Need::Flag(n::O_UNTIL)]),
    (n::V_REFERRAL_PUBLISH, &[Need::Flag(n::O_DATA), Need::Flag(n::O_BROKER), Need::Flag(n::O_SEGMENT), Need::OneOf(&[n::O_SPLIT, n::O_PAYOUT]), Need::Flag(n::O_FROM), Need::Flag(n::O_UNTIL)]),
    (n::V_REFERRAL_CLIENT_ADD, &[Need::Flag(n::O_DATA), Need::Flag(n::O_DECLARATION), Need::Flag(n::O_CLIENT)]),
    (n::V_REFERRAL_LIST, &[Need::AnyOf(&[n::O_DATA, n::O_ISSUER])]),
    (n::V_PAYOUT_CASES, &[Need::Flag(n::O_DATA)]),
    (n::V_DUES_DECLARE, &[Need::Flag(n::O_DATA)]),
    (n::V_DUES_LIST, &[Need::AnyOf(&[n::O_DATA, n::O_ISSUER])]),
    (n::V_PAYOUT_VERIFY, &[Need::Flag(n::O_ISSUER), Need::Flag(n::O_CONTRACT), Need::AnyOf(&[n::O_DATA, n::O_RPC])]),
    (n::V_AMANAH_PUBLISH, &[Need::Flag(n::O_DATA)]),
    (n::R_PUBLISH_VERB, &[Need::Flag(n::O_DATA), Need::Flag(n::O_RECEIPT)]),
    (n::R_RETIRE_VERB, &[Need::Flag(n::O_DATA)]),
    (n::R_RESUME_VERB, &[Need::Flag(n::O_DATA)]),
    (n::R_SUCCEED_VERB, &[Need::OneOf(&[n::O_TO, n::O_TO_KEY_FILE, n::O_REQUEST]), Need::Flag(n::O_DATA)]),
    (n::P_ENGAGE_VERB, &[Need::AnyOf(&[n::O_VENUE, n::O_PANEL_BOOK]), Need::Flag(n::O_DATA)]),
    (n::P_ENGAGE_LANDED_VERB, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_TX)]),
    (n::R_PROPOSAL_EXECUTE_VERB, &[Need::Flag(n::O_DATA), Need::Flag(n::O_HASH)]),
    (n::P_SERVICE_PUBLISH, &[Need::Flag(n::O_DATA)]),
    (n::V_VENUE_ADVANCE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_CONTRACT), Need::Flag(n::O_CASE), Need::Flag(n::O_SEAT)]),
    (n::A_LEDGER_RETRIEVE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_FILE)]),
    (n::A_REGISTRY_SAVE, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT), Need::Flag(n::O_REGISTRY)]),
    (n::A_ENDPOINTS_SET, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT)]),
    (n::A_AUDIT_FORGET, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT)]),
    (n::A_NOTICES, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT)]),
    (n::A_ADMISSION, &[Need::Flag(n::O_DATA), Need::Flag(n::O_GUILD), Need::Flag(n::O_CANDIDATE)]),
    (n::A_DUTY, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS])]),
    (n::A_CASES, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS])]),
    (n::A_DISPATCH_POINTER, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_POINTER)]),
    (n::A_SUCCESSIONS, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS])]),
    (n::A_SUBSCRIPTIONS, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS])]),
    (n::A_PAPERS_TRACKS, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS])]),
    (n::A_PAPERS_SUBSCRIPTIONS, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS])]),
    (n::A_ROSTER_HISTORY, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS])]),
    (n::TRACK_GUILD, &[Need::Flag(n::O_DATA), Need::Flag(n::O_AS), Need::Flag(n::O_POINTER)]),
    (n::A_COMPLAINT_COMPARE, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS]), Need::Flag(n::O_ID)]),
    (n::A_QUALITY, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS])]),
    (n::A_SILENCE_DELIVER, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS])]),
    (n::A_NETWORK_CHECK, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT)]),
    (n::A_TOKEN_FILL, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT)]),
    (n::A_SUBMISSIONS, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS])]),
    (n::A_WALLET, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS])]),
    (n::A_STUCK, &[Need::Flag(n::O_DATA), Need::Flag(n::O_ROOT)]),
    (n::K_COMPANY, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS])]),
    (n::A_COMPANY_SAVE, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS])]),
    (n::A_ROSTER_ESTIMATE, &[Need::Flag(n::O_DATA), Need::OneOf(&[n::O_KEY, n::O_AS])]),
    (n::A_SEAT_SWITCH, &[Need::Flag(n::O_SEAT)]),
    (n::A_SEAT_OPEN, &[Need::Flag(n::O_SEAT)]),
    (n::A_IDENTITY_SWITCH, &[Need::Flag(n::O_ID)]),
    (n::A_KEY_LABEL, &[Need::Flag(n::O_ID)]),
    (n::A_VAULT_BACKUP_PEEK, &[Need::Flag(n::O_BACKUP_PASSWORD_FILE), Need::Flag(n::O_FILE)]),
    (n::A_NETWORK_CHOOSE, &[Need::Flag(n::O_NAME)]),
    (n::A_HOME_CHANGE, &[Need::Flag(n::O_DIR)]),
    (n::A_HOME_MOVE, &[Need::Flag(n::O_DIR)]),
    (n::A_HOME_CAP, &[Need::Flag(n::O_BYTES)]),
    (n::A_AUDIT_BASIS, &[Need::Flag(n::O_CHAIN), Need::Flag(n::O_REGISTRY), Need::Flag(n::O_START_BLOCK)]),
    (n::A_AUDIT_EVERY, &[Need::Flag(n::O_SECS)]),
    (n::A_ANCHOR_BUMP, &[Need::Flag(n::O_TX), Need::Flag(n::O_CAP)]),
    (n::A_QUEUE_ENTRY, &[Need::Flag(n::O_ENTRY)]),
    (n::A_ZONE_SET, &[Need::Flag(n::O_ZONE)]),
    (n::A_PROXY_SET, &[Need::Flag(n::O_WAY)]),
];


const OWN_ACCEPTS: [(&str, &[&str], &[&str]); 71] = [
    (n::V_INIT, crate::v1::INIT.single, crate::v1::INIT.multi),
    (n::V_AMANAH, crate::v1::AMANAH.single, crate::v1::AMANAH.multi),
    (n::V_JUDGMENT, crate::v1::JUDGMENT.single, crate::v1::JUDGMENT.multi),
    (n::V_RESIGNATION, crate::v1::RESIGNATION.single, crate::v1::RESIGNATION.multi),
    (n::V_ANNOTATION, crate::v1::ANNOTATION.single, crate::v1::ANNOTATION.multi),
    (n::V_SUCCESSION, crate::v1::SUCCESSION.single, crate::v1::SUCCESSION.multi),
    (n::V_CLEAR_DELEGATION, crate::v1::CLEAR_DELEGATION.single, crate::v1::CLEAR_DELEGATION.multi),
    (n::V_KEYBINDING, crate::v1::KEYBINDING.single, crate::v1::KEYBINDING.multi),
    (n::V_DISPATCH, crate::v1::DISPATCH.single, crate::v1::DISPATCH.multi),
    (n::V_ANCHOR, crate::v1::ANCHOR.single, crate::v1::ANCHOR.multi),
    (n::V_ANCHOR_PENDING, crate::v3::PENDING.single, crate::v3::PENDING.multi),
    (n::V_AUDIT, crate::v1::AUDIT.single, crate::v1::AUDIT.multi),
    (n::V_PROOFKIT, crate::v1::PROOFKIT.single, crate::v1::PROOFKIT.multi),
    (n::V_SHOW, crate::v1::SHOW.single, crate::v1::SHOW.multi),
    (n::V_VERIFY, crate::v1::VERIFY.single, crate::v1::VERIFY.multi),
    (n::V_EXPORT, crate::v1::EXPORT.single, crate::v1::EXPORT.multi),
    (n::V_IMPORT, crate::v1::IMPORT.single, crate::v1::IMPORT.multi),
    (n::V_KIT_FETCH, crate::v1::KIT_FETCH.single, crate::v1::KIT_FETCH.multi),
    (n::KEY_NEW, crate::v1::KEY_NEW_SPEC.single, crate::v1::KEY_NEW_SPEC.multi),
    (n::KEY_IMPORT, crate::v1::KEY_IMPORT_SPEC.single, crate::v1::KEY_IMPORT_SPEC.multi),
    (n::KEY_EXPORT, crate::v1::KEY_EXPORT_SPEC.single, crate::v1::KEY_EXPORT_SPEC.multi),
    (n::KEY_LIST, crate::v1::KEY_LIST_SPEC.single, crate::v1::KEY_LIST_SPEC.multi),
    (n::KEY_DELETE, crate::v1::KEY_DELETE_SPEC.single, crate::v1::KEY_DELETE_SPEC.multi),
    (n::VAULT_STATUS, crate::v6::STATUS.single, crate::v6::STATUS.multi),
    (n::VAULT_BACKUP, crate::v6::BACKUP.single, crate::v6::BACKUP.multi),
    (n::VAULT_INIT, crate::v6::BUILD.single, crate::v6::BUILD.multi),
    (n::P_NOTE_SIGN, crate::papers::NOTE_SIGN.single, crate::papers::NOTE_SIGN.multi),
    (n::P_NOTE_CHECK, crate::papers::NOTE_ONLY.single, crate::papers::NOTE_ONLY.multi),
    (n::P_NOTE_ENTRY, crate::papers::NOTE_ONLY.single, crate::papers::NOTE_ONLY.multi),
    (n::P_PASS_SIGN, crate::papers::PASS_SIGN.single, crate::papers::PASS_SIGN.multi),
    (n::P_PASS_CHECK, crate::papers::PASS_ONLY.single, crate::papers::PASS_ONLY.multi),
    (n::P_REPORT_SIGN, crate::papers::REPORT_SIGN.single, crate::papers::REPORT_SIGN.multi),
    (n::P_REPORT_CHECK, crate::papers::REPORT_ONLY.single, crate::papers::REPORT_ONLY.multi),
    (n::P_PAIR, crate::papers::PAIR.single, crate::papers::PAIR.multi),
    (n::P_REFUSAL_SIGN, crate::papers::REFUSAL_SIGN.single, crate::papers::REFUSAL_SIGN.multi),
    (n::P_REFUSAL_CHECK, crate::papers::REFUSAL_ONLY.single, crate::papers::REFUSAL_ONLY.multi),
    (n::P_PAIR_REFUSAL, crate::papers::PAIR_REFUSAL.single, crate::papers::PAIR_REFUSAL.multi),
    (n::P_QR_ENCODE, crate::papers::QR_ENCODE.single, crate::papers::QR_ENCODE.multi),
    (n::P_QR_DECODE, crate::papers::QR_DECODE.single, crate::papers::QR_DECODE.multi),
    (n::P_DOOR, crate::papers::DOOR.single, crate::papers::DOOR.multi),
    (n::P_RESOLVE_BENCH, crate::papers::RESOLVE_BENCH.single, crate::papers::RESOLVE_BENCH.multi),
    (n::P_SERVICE_CHECK, crate::service::SERVICE_CHECK.single, crate::service::SERVICE_CHECK.multi),
    (n::P_SERVICE_OF, crate::service::SERVICE_OF.single, crate::service::SERVICE_OF.multi),
    (n::P_SERVING, crate::service::SERVING.single, crate::service::SERVING.multi),
    (n::V_AMANAH_RESOLVE, crate::v3::RESOLVE.single, crate::v3::RESOLVE.multi),
    (n::V_REGISTRY_DOC, crate::v3::REGISTRY_DOC.single, crate::v3::REGISTRY_DOC.multi),
    (n::V_JUDGE_DOC_PUBLISH, crate::v3::JUDGE_DOC_PUBLISH.single, crate::v3::JUDGE_DOC_PUBLISH.multi),
    (n::V_TERMS_VERIFY, crate::v3::TERMS.single, crate::v3::TERMS.multi),
    (n::V_VENUE_CHECK, crate::v3::CHECK.single, crate::v3::CHECK.multi),
    (n::V_VENUE_OUTCOME, crate::v3::OUTCOME.single, crate::v3::OUTCOME.multi),
    (n::V_VENUE_DISCOVER, crate::v3::DISCOVER.single, crate::v3::DISCOVER.multi),
    (n::V_VENUE_ACCEPT_AUTO, crate::v3::AUTO.single, crate::v3::AUTO.multi),
    (n::V_VENUE_COMMIT, crate::v3::COMMIT.single, crate::v3::COMMIT.multi),
    (n::V_QUOTE_ENCODE, crate::v3::QUOTE.single, crate::v3::QUOTE.multi),
    (n::V_JUDGMENT_EXPORT, crate::v3::EXPORT.single, crate::v3::EXPORT.multi),
    (n::V_DISCLAIM, crate::v3::DISCLAIM.single, crate::v3::DISCLAIM.multi),
    (n::R_BUILD_VERB, crate::v4::BUILD.single, crate::v4::BUILD.multi),
    (n::V_COVENANT_PUBLISH, crate::v4::COVENANT_PUBLISH.single, crate::v4::COVENANT_PUBLISH.multi),
    (n::V_GUILD_CARD_PUBLISH, crate::v4::GUILD_CARD_PUBLISH.single, crate::v4::GUILD_CARD_PUBLISH.multi),
    (n::R_DIFF_VERB, crate::v4::DIFF.single, crate::v4::DIFF.multi),
    (n::R_FETCH_VERB, crate::v4::FETCH.single, crate::v4::FETCH.multi),
    (n::V_ROUTER_DEPLOY, crate::v4::ROUTER_DEPLOY.single, crate::v4::ROUTER_DEPLOY.multi),
    (n::R_VERIFY_VERB, crate::v4::VERIFY.single, crate::v4::VERIFY.multi),
    (n::R_PROPOSAL_STATUS_VERB, crate::v4::PROPOSAL_STATUS.single, crate::v4::PROPOSAL_STATUS.multi),
    (n::V_BENCH_REPORT, crate::v4::BENCH_REPORT.single, crate::v4::BENCH_REPORT.multi),
    (n::ZK_FIND_VERB, crate::v5::SPEC.single, crate::v5::SPEC.multi),
    (n::ZK_KITS_VERB, crate::v5::SPEC.single, crate::v5::SPEC.multi),
    (n::V_CONTRACT, &[], &[]),
    (n::V_HAND_OVER, &[n::O_LEDGER, n::O_OUT], &[]),
    (n::V_TAKE_OVER, &[n::O_LEDGER, n::O_HANDOFF], &[]),
    (n::V_MCP, &[n::O_KEY, n::O_PROXY, n::O_PASSCODE_FILE], &[n::O_RPC]),
];

const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

const fn needs_of(verb: &str) -> &'static [Need] {
    let mut i = 0;
    while i < NEEDS.len() {
        if same(NEEDS[i].0, verb) {
            return NEEDS[i].1;
        }
        i += 1;
    }
    &[]
}

pub(crate) const ACCEPTS: [(&str, &[&str], &[&str], &[Need]); OWN_ACCEPTS.len() + crate::app_own::ROWS.len()] = {
    let mut all: [(&str, &[&str], &[&str], &[Need]); OWN_ACCEPTS.len() + crate::app_own::ROWS.len()] = [("", &[], &[], &[]); OWN_ACCEPTS.len() + crate::app_own::ROWS.len()];
    let mut i = 0;
    while i < OWN_ACCEPTS.len() {
        let (name, single, multi) = OWN_ACCEPTS[i];
        all[i] = (name, single, multi, needs_of(name));
        i += 1;
    }
    let mut j = 0;
    while j < crate::app_own::ROWS.len() {
        let (name, spec, _) = crate::app_own::ROWS[j];
        all[i + j] = (name, spec.single, spec.multi, needs_of(name));
        j += 1;
    }
    all
};

pub static REPEATED: std::sync::LazyLock<Vec<(&'static str, &'static str)>> =
    std::sync::LazyLock::new(|| ACCEPTS.iter().flat_map(|(verb, _, own, _)| own.iter().map(move |f| (*verb, *f))).collect());

pub const BY_HAND: [&str; 1] = [n::V_SUCCESSION];

pub static KEYED_TOO: std::sync::LazyLock<Vec<&'static str>> = std::sync::LazyLock::new(|| {
    ACCEPTS
        .iter()
        .map(|(verb, _, _, _)| *verb)
        .filter(|verb| !crate::desk_own::READS.contains(verb))
        .filter(|verb| crate::verbs::accepts(verb, false).is_some_and(|f| f.contains(&n::O_KEY) && !WRITE.iter().all(|w| f.contains(w))))
        .collect()
});

pub const DATA: &str = n::O_DATA;

pub const PASSCODE_FILE: &str = n::O_PASSCODE_FILE;

pub const LOG_INDEX: &str = n::O_LOG_INDEX;

pub(crate) fn reads_through(flags: &[&str]) -> bool {
    flags.contains(&n::O_RPC)
}

pub const BUILD: &str = n::VAULT_INIT;

const NO_VAULT: [&str; 2] = [n::V_INIT, n::A_VAULT_BACKUP_PEEK];

pub(crate) fn opens_vault(verb: &str, flags: &[&str]) -> bool {
    !NO_VAULT.contains(&verb) && verb != BUILD && flags.iter().any(|f| *f == n::O_LEDGER || *f == DATA || *f == n::O_VAULT) && !flags.contains(&PASSCODE_FILE)
}

pub static HOMED_NEEDS: std::sync::LazyLock<Vec<(&'static str, Vec<Need>)>> =
    std::sync::LazyLock::new(|| crate::verbs::HOME.iter().map(|(v, _)| (*v, crate::verbs::required(v, true).to_vec())).collect());

pub const AT_DESK: [&str; 3] = [n::A_VAULT_RESEAL, n::A_KEY_WORDS, n::A_KEY_PRIMARY];

pub const ASKED: &[(&str, &[Need])] = &[
    (n::A_FACE_CONSENT, &[Need::Flag(n::O_IDENTITY), Need::Flag(n::O_ROLE)]),
    (n::P_SERVICE_PUBLISH, &[Need::OneOf(&[n::O_ACCEPT, n::O_REMOVE, n::O_CLEAR, n::O_AGAIN])]),
    (n::A_ENDPOINTS_SET, &[Need::OneOf(&[n::O_RPC, n::O_CLEAR])]),
];

pub fn at_desk(verb: &str) -> bool {
    AT_DESK.contains(&verb)
}

pub(crate) const ALL_FLAGS: [&str; 198] = [
    n::O_QUERY,
    n::O_AMOUNT,
    n::O_TO_CHAIN,
    n::O_TO_AGAIN,
    n::O_SCAN,
    n::O_PRESET,
    n::O_ENDPOINT,
    n::O_BOOK_ADDRESS,
    n::O_FIX,
    n::O_HOME_RULINGS,
    n::O_STATE,
    n::O_LINE,
    n::O_MESSAGE,
    n::O_AFTER,
    n::O_COUNT,
    n::O_UNREAD,
    n::O_THROUGH,
    n::O_REST_KEY_FILE,
    n::O_ASKS,
    n::O_CARRY,
    n::O_ESTIMATE,
    n::O_CHECK_ONLY,
    n::O_IDENTITY,
    n::O_ROLE,
    n::O_DUES_BPS,
    n::O_SPLIT,
    n::O_STOP,
    n::O_AUTO_REGISTER,
    n::O_BROKER,
    n::O_SEGMENT,
    n::O_GUILD_BPS,
    n::O_GUILD_PAYEE,
    n::O_UNTIL,
    n::O_CLIENT,
    n::O_REPLACES,
    n::O_ISSUER,
    n::O_CAP,
    n::O_RULES,
    n::O_MNEMONIC_OUT,
    n::O_MNEMONIC_FILE,
    n::O_PASSCODE_FILE,
    n::O_KEYSTORE,
    n::O_ADDRESS,
    n::O_BACKUP_PASSWORD_FILE,
    n::O_VAULT,
    n::O_AS,
    n::O_KEYSTORE_PASSPHRASE_FILE,
    n::O_LABEL,
    n::O_DATA,
    n::O_LEDGER,
    n::O_ROOT,
    n::O_KEY_RETIRED,
    n::O_NOW,
    n::O_STATEMENT,
    n::O_VERSION,
    n::O_TEXT,
    n::O_VENUE,
    n::O_BENCH,
    n::O_TRACK,
    n::O_QUOTES,
    n::O_BENCH_UNRESOLVED,
    n::O_AMANAH,
    n::O_SUBJECT_CHAIN,
    n::O_SUBJECT_CONTRACT,
    n::O_SUBJECT_CODE_HASH,
    n::O_SUBJECT_ID,
    n::O_SEAT,
    n::O_VERDICT,
    n::O_RUNG,
    n::O_EXTRA_HASH,
    n::O_EVIDENCE,
    n::O_TX_REF,
    n::O_TX,
    n::O_TERMS,
    n::O_CATEGORY,
    n::O_CLAUSE,
    n::O_SUBJECT,
    n::O_NOTE_MD,
    n::O_HOME_PAGE,
    n::O_TO,
    n::O_KIND,
    n::O_EFFECTIVE,
    n::O_RECIPIENT,
    n::O_RECIPIENT_FILE,
    n::O_BODY,
    n::O_CHAIN,
    n::O_RPC,
    n::O_PROXY,
    n::O_REPLAY,
    n::O_RECORD,
    n::O_START_BLOCK,
    n::O_ENTRY,
    n::O_REGISTRY,
    n::O_CODE_HASH,
    n::O_KIT_DIR,
    n::O_KITS,
    n::O_KIT,
    n::O_BASIS,
    n::O_INPUT_OUT,
    n::O_OUT,
    n::O_BUNDLE,
    n::O_CASE,
    n::O_VERIFIER,
    n::O_SUBSCRIBER,
    n::O_PROTOCOL,
    n::O_SCOPE,
    n::O_ISSUED,
    n::O_DEADLINE,
    n::O_NOTE,
    n::O_PASS,
    n::O_REPORT,
    n::O_REFUSAL,
    n::O_FROM,
    n::O_ORDER,
    n::O_MANIFEST,
    n::O_AT,
    n::O_PLACE,
    n::O_PHOTO,
    n::O_PAYLOAD,
    n::O_PASS_OUT,
    n::O_NOTE_OUT,
    n::O_AUDIT,
    n::O_LOGS,
    n::O_NO_POINTER,
    n::O_ALL,
    n::O_NAME,
    n::O_DOC_OUT,
    n::O_DRAFT,
    n::O_ASK,
    n::O_ACCEPT,
    n::O_REMOVE,
    n::O_CLEAR,
    n::O_AGAIN,
    n::O_DOC,
    n::O_CHECK,
    n::O_HASH,
    n::O_FILE,
    n::O_CONTRACT,
    n::O_REFERENCE,
    n::O_WHO,
    n::O_TOKEN,
    n::O_FROM_BLOCK,
    n::O_JUDGE,
    n::O_PAYOUT,
    n::O_EXTRA,
    n::O_MANIFEST_HASH,
    n::O_VALUES,
    n::O_RESIGNATION,
    n::O_UNITS_TEXT,
    n::O_BUILD,
    n::O_BASE,
    n::O_URL,
    n::O_LOG_INDEX,
    n::O_RECEIPT,
    n::O_RECEIPT_OUT,
    n::O_GUILD,
    n::O_EXPIRES,
    n::O_VENUE_CODE_HASH,
    n::O_ENGAGEMENTS,
    n::O_STANDARD_CODE_HASH,
    n::O_STANDARD_FROM_BLOCK,
    n::O_VENUE_ADDRESS,
    n::O_TOKEN_ADDRESS,
    n::O_PANEL_BOOK,
    n::O_ROUTER,
    n::O_CURRENT,
    n::O_REASON,
    n::O_DIR,
    n::O_SENDS_OUT,
    n::O_TIME_CHECK,
    n::O_COMPANY,
    n::O_FROM_BLOCK_COMPANY,
    n::O_ID,
    n::O_DISPOSITION,
    n::O_WAY,
    n::O_DAYS,
    n::O_NEAR_DAYS,
    n::O_MEMO,
    n::O_CLOSE,
    n::O_DECIMALS,
    n::O_LISTED,
    n::O_FIN,
    n::O_HOLDER,
    n::O_REQUEST,
    n::O_DECLARATION,
    n::O_TO_KEY_FILE,
    n::O_OPEN,
    n::O_REPLACE,
    n::O_AUTO,
    n::O_CANDIDATE,
    n::O_POINTER,
    n::O_CONCLUSION,
    n::O_BYTES,
    n::O_SECS,
    n::O_ZONE,
    n::O_HANDOFF,
    n::O_LEAVE,
    n::O_EVERY,
];

pub(crate) const MORE_FLAGS: [&str; 2] = [n::O_KEY, n::O_HOME];


pub fn said_chain(chain: Option<&str>, issuer: Option<&str>) -> Result<Option<u64>, ()> {
    let named = chain.and_then(|c| c.trim().parse::<u64>().ok());
    let pointed = issuer.and_then(|i| galeed_roster::pointer(i.trim()).map(|(c, _)| c));
    match (named, pointed) {
        (Some(a), Some(b)) if a != b => Err(()),
        (Some(a), _) => Ok(Some(a)),
        (None, b) => Ok(b),
    }
}

pub const ROOTING: [&str; 2] = [n::KEY_NEW, n::KEY_IMPORT];

pub(crate) fn network_gate(a: &Args) -> Option<Answer> {
    crate::keysource::forget_held();
    if a.homed() || ROOTING.contains(&a.verb()) {
        return None;
    }
    let takes = crate::verbs::accepts(a.verb(), false).unwrap_or_default();
    let flag = |f: &'static str| a.one(f).filter(|_| takes.contains(&f));
    let (registry, start) = (flag(n::O_REGISTRY), flag(n::O_START_BLOCK));
    let named = said_chain(a.one(n::O_CHAIN).as_deref(), flag(n::O_ISSUER).or_else(|| flag(n::O_GUILD)).as_deref()).ok().flatten();
    let kept = match (a.one(n::O_DATA), a.one(n::O_AS).or_else(|| a.one(n::O_ROOT))) {
        (Some(d), Some(who)) => {
            if let Some(v) = a.one(n::O_VAULT).and_then(|v| crate::cmd::path(std::ffi::OsStr::new(&v)).ok()).filter(|v| !crate::keysource::opened(v)) {
                crate::keysource::unlock_held(&v);
            }
            match crate::cmd::path(std::ffi::OsStr::new(&d)) {
                Ok(d) if !crate::keysource::local_open_held(&d) => {
                    if let Err(m) = crate::chain::other_network(named.unwrap_or(crate::chain::first().id), registry.as_deref(), start.as_deref()) {
                        out::misuse(m.reason, m.subject, m.said);
                    }
                    return None;
                }
                Ok(d) => crate::net::home_kept_at(&d, &who.trim().to_ascii_lowercase()),
                Err(_) => Vec::new(),
            }
        }
        _ => Vec::new(),
    };
    if let Some(root) = kept.first().filter(|_| named.is_none_or(|c| kept.iter().any(|k| k.chain_id == c))) {
        return match crate::chain::other_network_kept(named.unwrap_or(root.chain_id), registry.as_deref(), start.as_deref(), &kept) {
            Ok(true) => Some(out::denied(Reason::DeskRule, vec![(Key::Token, s(crate::chain::R_NETWORK_FIXED))])),
            Ok(false) => None,
            Err(m) => out::misuse(m.reason, m.subject, m.said),
        };
    }
    let workdir = match (a.one(n::O_DATA), a.one(n::O_ROOT)) {
        (Some(d), Some(r)) => crate::cmd::path(std::ffi::OsStr::new(&d)).ok().filter(|d| galeed_store::identity::read_settings(d, &r.trim().to_ascii_lowercase()).is_ok()).map(|d| crate::chain::workdir_chain(&d, &r)),
        _ => None,
    };
    let said = workdir.flatten();
    let desk_verb = crate::app_own::ROWS.iter().any(|(v, _, _)| *v == a.verb());
    if desk_verb && said.is_none() && named.is_some_and(|c| crate::chain::row(c).is_none()) {
        return None;
    }
    if (matches!(workdir, Some(None)) || (workdir.is_none() && desk_verb)) && named.is_none() {
        return match crate::chain::other_on_every_row(registry.as_deref(), start.as_deref()) {
            Ok(true) => Some(out::denied(Reason::DeskRule, vec![(Key::Token, s(crate::chain::R_NETWORK_FIXED))])),
            Ok(false) => None,
            Err(m) => out::misuse(m.reason, m.subject, m.said),
        };
    }
    if let (Some(was), Some(c)) = (said, named) {
        if was != c {
            return Some(out::denied(Reason::DeskRule, vec![(Key::Token, s(crate::chain::R_NETWORK_FIXED))]));
        }
    }
    let chain = said.or(named).unwrap_or(crate::chain::first().id);
    match crate::chain::other_network(chain, registry.as_deref(), start.as_deref()) {
        Ok(true) => Some(out::denied(Reason::DeskRule, vec![(Key::Token, s(crate::chain::R_NETWORK_FIXED))])),
        Ok(false) => None,
        Err(m) => out::misuse(m.reason, m.subject, m.said),
    }
}

pub(crate) fn dispatch(a: &Args) -> Answer {
    if a.verb() == n::V_ANCHOR && !a.homed() {
        let home = a.one(n::O_LEDGER).and_then(|l| crate::cmd::path(std::ffi::OsStr::new(&l)).ok()).filter(|p| crate::sealed::is_home(&p.display().to_string()));
        if let Some(ledger) = home {
            for f in crate::verbs::accepts(n::V_ANCHOR, false).unwrap_or_default().into_iter().filter(|f| *f != n::O_LEDGER && *f != PASSCODE_FILE) {
                if a.one(f).is_some() || !a.many(f).is_empty() {
                    out::misuse(Reason::Args, out::Subject::flag(f), out::Said::HomeSettingsSay);
                }
            }
            return crate::sealedsend::anchor(&ledger.display().to_string(), std::time::Duration::from_secs(90));
        }
    }
    crate::verbs::proxy_from(a);
    match a.verb() {
        n::V_CONTRACT => crate::verbs::contract(a),
        n::V_HAND_OVER => crate::handoff::hand_over(a),
        n::V_TAKE_OVER => crate::handoff::take_over(a),
        n::V_MCP => crate::mcp::serve(a, &crate::mcptools::TABLE),
        other => match crate::rows_own::row(other) {
            Some((spec, run)) => crate::cmd::verb(a, spec, run),
            None => out::misuse(Reason::Args, out::Subject::Placed { at: 1, bytes: other.len() }, out::Said::NotAVerb),
        },
    }
}

#[cfg(test)]
mod needs_tests {
    use super::*;

    #[test]
    fn every_needed_flag_is_one_the_verb_takes() {
        let mut seen: Vec<&str> = Vec::new();
        for (verb, needs) in NEEDS.iter() {
            assert!(crate::verbs::VERBS.contains(verb), "{verb}: not a verb");
            assert!(!seen.contains(verb), "{verb}: twice");
            seen.push(verb);
            let takes = crate::verbs::accepts(verb, false).unwrap_or_default();
            for need in needs.iter() {
                for f in need.flags() {
                    assert!(takes.contains(&f) || crate::args::STANDS_FOR.iter().any(|(by, of)| *of == f && takes.contains(by)), "{verb}: --{f} is not its flag");
                }
            }
        }
    }
}
