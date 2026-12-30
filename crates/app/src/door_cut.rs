use galeed_cli::names as n;

pub const READS: [&str; 53] = [
    n::V_SHOW, n::V_AUDIT, n::KEY_LIST, n::V_AMANAH_RESOLVE, n::ZK_FIND_VERB, n::ZK_KITS_VERB, n::A_PAYOUT_READ, n::R_DUES_VERB, n::V_GUILD_DUES, n::V_REFERRAL_LIST,
    n::V_PAYOUT_CASES, n::V_PAYOUT_VERIFY, n::V_DUES_LIST, n::A_KEYBINDING_CURRENT, n::A_CASES, n::A_WALLET, n::A_STUCK, n::A_DUTY, n::A_SUCCESSIONS, n::A_SUBSCRIPTIONS,
    n::A_PAPERS_TRACKS, n::A_PAPERS_SUBSCRIPTIONS, n::A_ROSTER_HISTORY, n::TRACK_GUILD, n::A_COMPLAINT_COMPARE, n::A_QUALITY, n::A_NETWORK_CHECK, n::A_SUBMISSIONS,
    n::A_DISPATCH_POINTER, n::A_COMPANY, n::A_TOKEN_LIST, n::A_SELF_CHECK, n::A_HOME_MEASURE, n::A_VAULT_BACKUP_PEEK, n::A_RECONCILE, n::A_CHAIN_READ,
    n::A_ANCHOR_ESTIMATE, n::A_TAIL_CHECK, n::A_ROSTER_ESTIMATE, n::A_MSG_LINES, n::A_MSG_LIST, n::A_MSG_INBOX, n::A_MSG_STATUS, n::A_EV_LIST, n::A_CHAIN_LIST,
    n::A_CHAIN_TEST, n::A_CHAIN_BRIDGE_LIST, n::A_ADDRBOOK_LIST, n::A_DRAFT_READ, n::A_CARD_READ, n::A_ROSTER_DRAFT_READ, n::A_COVENANT_DRAFT_READ,
    n::A_GUILD_CARD_DRAFT_READ,
];

pub const LOOK: [(&str, &str); 98] = [
    (n::V_ANCHOR, n::A_ANCHOR_RESUME),
    (n::V_ANCHOR_PENDING, n::A_ANCHOR_RESUME),
    (n::A_ANCHOR_RESUME, n::A_ANCHOR_RESUME),
    (n::A_ANCHOR_BUMP, n::A_ANCHOR_RESUME),
    (n::V_INIT, n::V_SHOW),
    (n::V_ANNOTATION, n::V_SHOW),
    (n::V_AMANAH, n::V_SHOW),
    (n::V_JUDGMENT, n::V_SHOW),
    (n::V_RESIGNATION, n::V_SHOW),
    (n::V_KEYBINDING, n::V_SHOW),
    (n::V_DISPATCH, n::V_SHOW),
    (n::V_DISCLAIM, n::V_SHOW),
    (n::V_AMANAH_PUBLISH, n::V_SHOW),
    (n::V_GUILD_JOIN, n::V_SHOW),
    (n::V_GUILD_LEAVE, n::V_SHOW),
    (n::V_REFERRAL_DECLARE, n::V_SHOW),
    (n::V_JUDGE_SUCCEED, n::V_SHOW),
    (n::V_IMPORT, n::V_SHOW),
    (n::A_ADOPT, n::V_SHOW),
    (n::A_LEDGER_RETRIEVE, n::V_SHOW),
    (n::V_JUDGE_DOC_PUBLISH, n::A_CHAIN_ALIGN),
    (n::V_COVENANT_PUBLISH, n::A_CHAIN_ALIGN),
    (n::V_GUILD_CARD_PUBLISH, n::A_CHAIN_ALIGN),
    (n::R_RETIRE_VERB, n::A_CHAIN_ALIGN),
    (n::R_RESUME_VERB, n::A_CHAIN_ALIGN),
    (n::R_SUCCEED_VERB, n::A_CHAIN_ALIGN),
    (n::A_AMANAH_STATUS, n::A_CHAIN_ALIGN),
    (n::P_SERVICE_PUBLISH, n::A_CHAIN_ALIGN),
    (n::A_PAPERS_SERVICE_MIGRATE, n::A_CHAIN_ALIGN),
    (n::A_SUCCESSION_ACCEDE, n::A_CHAIN_ALIGN),
    (n::A_CHAIN_ALIGN, n::A_CHAIN_ALIGN),
    (n::R_PUBLISH_VERB, n::A_ROSTER_HISTORY),
    (n::V_REFERRAL_PUBLISH, n::V_REFERRAL_LIST),
    (n::V_REFERRAL_CLIENT_ADD, n::V_REFERRAL_LIST),
    (n::V_DUES_DECLARE, n::V_DUES_LIST),
    (n::V_VENUE_ACCEPT, n::A_CASES),
    (n::V_VENUE_ACCEPT_AUTO, n::A_CASES),
    (n::V_VENUE_COMMIT, n::A_CASES),
    (n::V_VENUE_RESIGN, n::A_CASES),
    (n::V_VENUE_RULE, n::A_CASES),
    (n::V_VENUE_ADVANCE, n::A_CASES),
    (n::V_VENUE_WITHDRAW, n::A_WALLET),
    (n::V_VENUE_PAYOUT, n::A_WALLET),
    (n::V_SPLIT_RELEASE, n::A_WALLET),
    (n::A_PAPERS_REPORT_COMMIT, n::A_SUBMISSIONS),
    (n::V_RESEND, n::A_STUCK),
    (n::A_CHAIN_BRIDGE, n::A_CHAIN_BRIDGE_LIST),
    (n::A_CHAIN_BRIDGE_NEXT, n::A_CHAIN_BRIDGE_LIST),
    (n::A_WALLET_SEND, n::A_STUCK),
    (n::A_CHAIN_ADD, n::A_CHAIN_LIST),
    (n::A_CHAIN_REMOVE, n::A_CHAIN_LIST),
    (n::A_ENDPOINTS_SET, n::A_CHAIN_LIST),
    (n::A_REST_ADD, n::A_CHAIN_LIST),
    (n::A_REST_REMOVE, n::A_CHAIN_LIST),
    (n::A_LOG_INDEX_ADD, n::A_CHAIN_LIST),
    (n::A_LOG_INDEX_REMOVE, n::A_CHAIN_LIST),
    (n::A_REGISTRY_SAVE, n::A_CHAIN_LIST),
    (n::A_NETWORK_CHOOSE, n::A_CHAIN_LIST),
    (n::A_MSG_SEND, n::A_MSG_LIST),
    (n::A_MSG_SEND_FILE, n::A_MSG_LIST),
    (n::A_MSG_RESEND, n::A_MSG_LIST),
    (n::A_MSG_READ, n::A_MSG_INBOX),
    (n::A_MSG_MUTE, n::A_MSG_INBOX),
    (n::A_MSG_SETTINGS, n::A_MSG_STATUS),
    (n::A_MSG_INBOX_ADD, n::A_MSG_STATUS),
    (n::A_MSG_INBOX_REMOVE, n::A_MSG_STATUS),
    (n::A_MSG_FILES_ADD, n::A_MSG_STATUS),
    (n::A_MSG_FILES_REMOVE, n::A_MSG_STATUS),
    (n::A_MSG_RECEIVING, n::A_MSG_STATUS),
    (n::A_EV_ADD, n::A_EV_LIST),
    (n::A_EV_DROP, n::A_EV_LIST),
    (n::KEY_NEW, n::KEY_LIST),
    (n::KEY_IMPORT, n::KEY_LIST),
    (n::A_KEY_LABEL, n::KEY_LIST),
    (n::A_IDENTITY_SWITCH, n::KEY_LIST),
    (n::A_SEAT_SWITCH, n::KEY_LIST),
    (n::A_SEAT_OPEN, n::KEY_LIST),
    (n::A_DRAFT_SAVE, n::A_DRAFT_READ),
    (n::A_DRAFT_CARRY, n::A_DRAFT_READ),
    (n::A_CARD_SAVE, n::A_CARD_READ),
    (n::A_ROSTER_DRAFT_SAVE, n::A_ROSTER_DRAFT_READ),
    (n::A_ROSTER_JUDGE_ADD, n::A_ROSTER_DRAFT_READ),
    (n::A_ROSTER_REMOVE, n::A_ROSTER_DRAFT_READ),
    (n::A_COVENANT_DRAFT_SAVE, n::A_COVENANT_DRAFT_READ),
    (n::A_GUILD_CARD_DRAFT_SAVE, n::A_GUILD_CARD_DRAFT_READ),
    (n::A_ADDRBOOK_ADD, n::A_ADDRBOOK_LIST),
    (n::A_ADDRBOOK_RENAME, n::A_ADDRBOOK_LIST),
    (n::A_ADDRBOOK_READDRESS, n::A_ADDRBOOK_LIST),
    (n::A_ADDRBOOK_REMOVE, n::A_ADDRBOOK_LIST),
    (n::A_TOKEN_ADD, n::A_TOKEN_LIST),
    (n::A_TOKEN_DECIMALS, n::A_TOKEN_LIST),
    (n::A_TOKEN_REMOVE, n::A_TOKEN_LIST),
    (n::A_TOKEN_FILL, n::A_TOKEN_LIST),
    (n::A_COMPANY_SAVE, n::A_COMPANY),
    (n::A_PAYOUT_SET, n::A_PAYOUT_READ),
    (n::A_PANEL_CLAIM, n::A_SUBSCRIPTIONS),
    (n::A_PANEL_RELEASE, n::A_SUBSCRIPTIONS),
    (n::A_PANEL_INVITE, n::A_SUBSCRIPTIONS),
];

pub fn door_cut(verb: &str, args: &[(String, String)]) -> crate::door::Cut {
    let writes = args.iter().any(|(f, v)| !v.is_empty() && matches!(galeed_cli::desk_own::kind(verb, f), Some(galeed_glue::doorverbs::Flag::Out)));
    let look = LOOK.iter().find(|(v, _)| *v == verb).map(|(_, l)| crate::lang::both_of(|| crate::lang::fill1(crate::lang::Key::DoorLookWith, l)));
    crate::door::Cut { reads: READS.contains(&verb) && !writes, look }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMED: [&str; 78] = [
        n::V_CLEAR_DELEGATION, n::V_EXPORT, n::V_KIT_FETCH, n::P_NOTE_SIGN, n::P_PASS_SIGN, n::P_REPORT_SIGN, n::P_REFUSAL_SIGN, n::P_DOOR, n::V_REGISTRY_DOC,
        n::V_JUDGMENT_EXPORT, n::V_ROUTER_DEPLOY, n::A_PARTY_LABEL, n::A_MEMBER_LABEL, n::A_COMPLAINT_RECEIVE, n::A_COMPLAINT_DISPOSE, n::A_COMPLAINT_CARRY,
        n::A_PANEL_DRAW, n::A_PAPERS_IMPORT, n::A_PROTOCOL_EXPORT, n::A_PROTOCOL_SAVE, n::A_INVITATION_SHELVE, n::A_INVITATION_RECEIVE, n::A_ZIKARON_DIR, n::A_KITS_KEEP,
        n::A_SILENCE_OPTIONS, n::A_AUDIT_OPTIONS, n::A_SEAT_REPORT_SAVE, n::A_PANEL_IMPORT, n::A_ROSTER_READ_MEMBERS, n::A_NAME_CARD, n::A_GUILD_CARD, n::A_OPEN_SEALED,
        n::A_ROSTER_KEEP, n::A_ACCOUNT_RECEIVE, n::A_ACCOUNT_TAKE_OVER, n::A_ACCOUNT_HAND_OVER, n::A_VERDICT_DRAFT, n::A_CASE_PACK, n::A_PRECEDENT_INDEX,
        n::A_DOSSIER_DESTROY, n::A_CLAUSE_TEMPLATE, n::A_WALLET_REMIND, n::A_ROSTER_ADOPT, n::A_EXIT_NOTE, n::A_COMPLAINT_ANCHOR, n::A_SEAT_REPORT_SEND,
        n::A_PAPERS_ABANDON, n::A_PAPERS_NOTE_EXPORT, n::A_PAPERS_ABANDON_EXPORT, n::A_PAPERS_REPORT_PACK, n::A_SUCCESSION_REQUEST, n::A_SUCCESSION_SWEEP,
        n::P_ENGAGE_VERB, n::P_ENGAGE_LANDED_VERB, n::R_PROPOSAL_EXECUTE_VERB, n::A_AUDIT_FORGET, n::A_NOTICES, n::A_ADMISSION, n::A_SILENCE_DELIVER, n::A_HOME_CHANGE,
        n::A_HOME_MOVE, n::A_HOME_CAP, n::A_AUDIT_BASIS, n::A_AUDIT_EVERY, n::A_AUTO_ANCHOR, n::A_QUEUE_ENTRY, n::A_ZONE_SET, n::A_TAKE_WRITER, n::A_CLI_PATH,
        n::A_PROXY_SET, n::A_BENCH_WRITE, n::A_ROUTER_SET, n::A_DRAW_KEY_SET, n::A_REST_MODE, n::A_MSG_FETCH, n::A_EV_SAVE, n::A_LOG_ASKS, n::A_FACE_CONSENT,
    ];

    fn served() -> Vec<&'static str> {
        galeed_cli::desk_own::home_verbs().into_iter().map(|(v, _)| v).filter(|v| crate::desk_door::way(v) != Some(crate::desk_door::Way::OnDesktop)).collect()
    }

    #[test]
    fn every_verb_the_door_serves_reads_or_says_where_to_look_or_is_named_here() {
        let homes = |v: &str| [READS.contains(&v), LOOK.iter().any(|(x, _)| *x == v), NAMED.contains(&v)].iter().filter(|x| **x).count();
        let astray: Vec<&str> = served().into_iter().filter(|v| homes(v) != 1).collect();
        assert!(astray.is_empty(), "a verb added to the door: is it a reading, and if not which verb shows whether it was done? {astray:?}");
        let all: Vec<&str> = READS.iter().chain(NAMED.iter()).copied().chain(LOOK.iter().flat_map(|(v, l)| [*v, *l])).collect();
        assert!(all.iter().all(|v| served().contains(v)), "a row for no verb of the door");
        assert!(LOOK.iter().all(|(v, l)| READS.contains(l) || v == l || *l == n::A_ANCHOR_RESUME || *l == n::A_CHAIN_ALIGN), "one is sent to look by a verb that reads");
        for v in READS {
            assert!(crate::desk_door::way(v) == Some(crate::desk_door::Way::Run), "{v} sends");
        }
    }

    #[test]
    fn a_reading_that_writes_a_folder_is_no_reading() {
        let given = |f: &str| vec![(f.to_string(), "/tmp/x".to_string())];
        assert!(door_cut(n::V_AUDIT, &[]).reads && !door_cut(n::V_AUDIT, &given(n::O_INPUT_OUT)).reads);
        assert!(!door_cut("a-verb-added-later", &[]).reads, "not known, so not said to be undone");
        let bridge = crate::door::cut_reply(n::A_CHAIN_BRIDGE, door_cut(n::A_CHAIN_BRIDGE, &[]));
        assert!(matches!(&bridge, galeed_glue::door::Reply::Refused { code, next: Some((zh, en)), .. } if code == crate::fault::Known::OutcomeLost.as_str() && zh.contains(n::A_CHAIN_BRIDGE_LIST) && en.contains(n::A_CHAIN_BRIDGE_LIST)), "victim: one who bridges home the same sum again, locked for a week: {bridge:?}");
        assert_eq!(crate::door::cut_reply(n::A_CASES, door_cut(n::A_CASES, &[])), galeed_glue::door::Reply::Closed);
    }
}
