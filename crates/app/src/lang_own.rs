use crate::lang::{Key, Lang, TABLE};

impl Lang {
    pub fn of(code: &str) -> Lang {
        match code {
            "en" => Lang::En,
            _ => Lang::Zh,
        }
    }
}

impl Default for Lang {
    fn default() -> Lang {
        Lang::Zh
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trouble {
    pub rows: Vec<String>,
    pub empty: Vec<String>,
    pub slots: Vec<String>,
    pub twins: Vec<String>,
}

impl Trouble {
    pub fn is_clear(&self) -> bool {
        self.rows.is_empty() && self.empty.is_empty() && self.slots.is_empty() && self.twins.is_empty()
    }

    pub fn all(&self) -> Vec<String> {
        [&self.rows, &self.empty, &self.slots, &self.twins].into_iter().flatten().cloned().collect()
    }
}

pub fn slots_of(text: &str) -> Result<Vec<usize>, String> {
    let mut out: Vec<usize> = Vec::new();
    let mut i = 0usize;
    while let Some(open) = text[i..].find('{').map(|o| i + o) {
        let Some(end) = text[open..].find('}').map(|e| open + e) else {
            return Err(format!("{open} 处花括号没有合上"));
        };
        let inner = &text[open + 1..end];
        match inner.parse::<usize>() {
            Ok(n) if !inner.starts_with('+') => out.push(n),
            _ => return Err(format!("`{{{inner}}}` 不是 `{{n}}` 那一形")),
        }
        i = end + 1;
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

pub fn trouble_by_leg() -> Trouble {
    trouble_in(&table_rows())
}

pub fn table_rows() -> Vec<(Key, &'static str, &'static str)> {
    let rows = TABLE.to_vec();
    rows
}

fn trouble_in(rows: &[(Key, &str, &str)]) -> Trouble {
    let mut bad = Trouble::default();
    if rows.len() != Key::ALL.len() {
        bad.rows.push(format!("表 {} 行,键 {} 枚", rows.len(), Key::ALL.len()));
    }
    for k in Key::ALL.iter() {
        let n = rows.iter().filter(|(key, _, _)| key == k).count();
        if n != 1 {
            bad.rows.push(format!("{k:?} 在表里 {n} 行"));
        }
    }
    for &(k, zh, en) in rows {
        if zh.trim().is_empty() {
            bad.empty.push(format!("{k:?} 的中文是空的"));
        }
        if en.trim().is_empty() {
            bad.empty.push(format!("{k:?} 的英文是空的"));
        }
        match (slots_of(zh), slots_of(en)) {
            (Err(why), _) => bad.slots.push(format!("{k:?} 的中文填格写坏了:{why}")),
            (_, Err(why)) => bad.slots.push(format!("{k:?} 的英文填格写坏了:{why}")),
            (Ok(a), Ok(b)) if a != b => bad.slots.push(format!("{k:?} 两语的填格不一样:中 {a:?} 英 {b:?}")),
            _ => {}
        }
    }
    let mut seen_zh: std::collections::HashMap<&str, Key> = std::collections::HashMap::new();
    let mut seen_en: std::collections::HashMap<&str, Key> = std::collections::HashMap::new();
    for &(k, zh, en) in rows {
        if let Some(first) = seen_zh.insert(zh, k) {
            bad.twins.push(format!("{first:?} 与 {k:?} 的中文撞了:{zh}"));
        }
        if let Some(first) = seen_en.insert(en, k) {
            bad.twins.push(format!("{first:?} 与 {k:?} 的英文撞了:{en}"));
        }
    }
    bad
}

pub fn sourcing_said(sourcing: &str, single: Key) -> Option<Key> {
    if sourcing == galeed_chain::consensus::SOURCING_SINGLE {
        Some(single)
    } else if sourcing == galeed_chain::logs::SOURCING_INDEXED {
        Some(Key::DoorLogIndexed)
    } else {
        None
    }
}

pub fn with_detail(head: &str, tail: impl std::fmt::Display) -> String {
    format!("{head}{DETAIL_JOIN}{tail}")
}

pub const DETAIL_JOIN: &str = ":";

pub fn who_detail(who: &[(String, String)]) -> String {
    let plain = |s: &str| s.chars().map(|c| if [WHO_SAID, WHO_JOIN, DETAIL_JOIN].iter().any(|j| j.starts_with(c)) { ' ' } else { c }).collect::<String>();
    let message = |s: &str| galeed_chain::wire::parse(s.as_bytes()).and_then(|v| v.member("message").and_then(galeed_chain::wire::W::as_str).map(str::to_string));
    who.iter().map(|(e, s)| format!("{e}{WHO_SAID}{}", plain(&message(s).unwrap_or_else(|| s.clone())))).collect::<Vec<_>>().join(WHO_JOIN)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Who {
    Nth(usize),
    Named(String),
}

pub fn who_named(name: &str) -> String {
    format!("{WHO_NAMED}{}", WHO_HELD.iter().fold(name.to_string(), |n, (mark, held)| n.replace(mark, held)))
}

pub fn at_chain(chain: u64, host: impl std::fmt::Display) -> String {
    format!("{chain}{AT_CHAIN}{host}")
}

pub fn chain_of_place(place: &str) -> Option<(u64, &str)> {
    let (chain, host) = place.split_once(AT_CHAIN)?;
    Some((chain.parse().ok()?, host))
}

const AT_CHAIN: &str = " \u{b7} ";

pub fn who_of_detail(detail: &str) -> Option<Vec<(Who, String)>> {
    let who = |e: &str| match e.strip_prefix(WHO_NAMED) {
        Some(name) => Some(Who::Named(WHO_HELD.iter().fold(name.to_string(), |n, (mark, held)| n.replace(held, mark)))),
        None => galeed_cli::names::endpoint_index(e).map(Who::Nth),
    };
    detail.split(WHO_JOIN).map(|piece| piece.split_once(WHO_SAID).and_then(|(e, s)| Some((who(e)?, s.to_string())))).collect()
}

const WHO_NAMED: &str = "@";
const WHO_HELD: [(&str, &str); 3] = [(DETAIL_JOIN, "\u{1}"), (WHO_SAID, "\u{2}"), (WHO_JOIN, "\u{3}")];

const WHO_SAID: &str = "=";
const WHO_JOIN: &str = ",";

pub fn two_lines(first: impl std::fmt::Display, second: impl std::fmt::Display) -> String {
    format!("{first}\n{second}")
}


impl Key {
    pub fn name(self) -> &'static str {
        names()[self as usize].as_str()
    }

    pub fn of_name(name: &str) -> Option<Key> {
        names().iter().position(|n| n == name).map(|i| Key::ALL[i])
    }

    pub fn of_refusal(name: &str) -> Option<Key> {
        REFUSAL.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_chain_name(name: &str) -> Option<Key> {
        CHAIN_NAME.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_duty_item(name: &str) -> Option<Key> {
        DUTY_ITEM.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_duty_act(name: &str) -> Option<Key> {
        DUTY_ACT.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_duty_src(name: &str) -> Option<Key> {
        DUTY_SRC.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_duty_not_here(name: &str) -> Option<Key> {
        DUTY_NOT_HERE.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_dispatch_go(name: &str) -> Option<Key> {
        DISPATCH_GO.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_dispatch_step(name: &str) -> Option<Key> {
        DISPATCH_STEP.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_tenure_state(name: &str) -> Option<Key> {
        TENURE_STATE.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_ledger_kind(name: &str) -> Option<Key> {
        LEDGER_KIND.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_panel_sub(name: &str) -> Option<Key> {
        PANEL_SUB.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_panel_kind(name: &str) -> Option<Key> {
        PANEL_KIND.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_door_why(name: &str) -> Option<Key> {
        DOOR_WHY.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_door_judge_from(name: &str) -> Option<Key> {
        DOOR_JUDGE_FROM.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_door_check(name: &str) -> Option<Key> {
        DOOR_CHECK.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_door_missing(name: &str) -> Option<Key> {
        DOOR_MISSING.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_door_clock(name: &str) -> Option<Key> {
        DOOR_CLOCK.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_studio_quote_key(name: &str) -> Option<Key> {
        STUDIO_QUOTE_KEY.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_studio_step(name: &str) -> Option<Key> {
        STUDIO_STEP.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_studio_mode(name: &str) -> Option<Key> {
        STUDIO_MODE.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_studio_target(name: &str) -> Option<Key> {
        STUDIO_TARGET.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_studio_role(name: &str) -> Option<Key> {
        STUDIO_ROLE.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_company_state(name: &str) -> Option<Key> {
        COMPANY_STATE.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_company_item(name: &str) -> Option<Key> {
        COMPANY_ITEM.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }







    pub fn of_desk_check(name: &str) -> Option<Key> {
        DESK_CHECK.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_desk_zikaron(name: &str) -> Option<Key> {
        DESK_ZIKARON.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_desk_subs_counter(name: &str) -> Option<Key> {
        DESK_SUBS_COUNTER.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_desk_subs_said(name: &str) -> Option<Key> {
        DESK_SUBS_SAID.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_seat(name: &str) -> Option<Key> {
        SEAT.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_roster_check(name: &str) -> Option<Key> {
        ROSTER_CHECK.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_roster_diff(name: &str) -> Option<Key> {
        ROSTER_DIFF.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_roster_verify(name: &str) -> Option<Key> {
        ROSTER_VERIFY.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_roster_route(name: &str) -> Option<Key> {
        ROSTER_ROUTE.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_page_title(name: &str) -> Option<Key> {
        PAGE_TITLE.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_stuck_offer(name: &str) -> Option<Key> {
        STUCK_OFFER.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_exit_unread(name: &str) -> Option<Key> {
        EXIT_UNREAD.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_token_decimals(name: &str) -> Option<Key> {
        TOKEN_DECIMALS.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_token_used(name: &str) -> Option<Key> {
        TOKEN_USED.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_quality_carried(name: &str) -> Option<Key> {
        QUALITY_CARRIED.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_quality_col(name: &str) -> Option<Key> {
        QUALITY_COL.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_rotate_says(name: &str) -> Option<Key> {
        ROTATE_SAYS.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_seat_state(name: &str) -> Option<Key> {
        SEAT_STATE.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_complaints_state(name: &str) -> Option<Key> {
        COMPLAINTS_STATE.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_pair(name: &str) -> Option<Key> {
        PAIR.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_check_token(name: &str) -> Option<Key> {
        CHECK_TOKEN.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_check_state(name: &str) -> Option<Key> {
        CHECK_STATE.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_board_label(name: &str) -> Option<Key> {
        BOARD_LABEL.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_toast_next(name: &str) -> Option<Key> {
        TOAST_NEXT.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_store_code(name: &str) -> Option<Key> {
        STORE_CODE.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_proxy_refused(name: &str) -> Option<Key> {
        PROXY_REFUSED.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_local_seal(name: &str) -> Option<Key> {
        LOCAL_SEAL.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_settings_home(name: &str) -> Option<Key> {
        SETTINGS_HOME.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }

    pub fn of_said(name: &str) -> Option<Key> {
        SAID.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
    }
}

const REFUSAL: [(&str, Key); 595] = [
    ("BACKUP_NOT_LANDED", Key::RefusalBACKUPNOTLANDED),
    ("E_NUMBER", Key::RefusalENUMBER),
    ("NO_LABEL", Key::RefusalNOLABEL),
    ("PASSWORD_LONG", Key::RefusalPASSWORDLONG),
    ("abandon-reason-empty", Key::RefusalAbandonReasonEmpty),
    ("admission-doc-unread", Key::RefusalAdmissionDocUnread),
    ("admission-ledger-foreign", Key::RefusalAdmissionLedgerForeign),
    ("admission-not-audited", Key::RefusalAdmissionNotAudited),
    ("admission-stale", Key::RefusalAdmissionStale),
    ("all-same", Key::RefusalAllSame),
    ("already-here", Key::RefusalAlreadyHere),
    ("already-registered", Key::RefusalAlreadyRegistered),
    ("already-rooted", Key::RefusalAlreadyRooted),
    ("already-succeeded", Key::RefusalAlreadySucceeded),
    ("amount-empty", Key::RefusalAmountEmpty),
    ("amount-form", Key::RefusalAmountForm),
    ("amount-too-large", Key::RefusalAmountTooLarge),
    ("amount-too-precise", Key::RefusalAmountTooPrecise),
    ("amount-unsaved", Key::RefusalAmountUnsaved),
    ("anchor-uncaptured", Key::RefusalAnchorUncaptured),
    ("backup-entry", Key::RefusalBackupEntry),
    ("backup-foreign", Key::RefusalBackupForeign),
    ("backup-malformed", Key::RefusalBackupMalformed),
    ("backup-password", Key::RefusalBackupPassword),
    ("backup-password-short", Key::RefusalBackupPasswordShort),
    ("backup-too-new", Key::RefusalBackupTooNew),
    ("bad-addr", Key::RefusalBadAddr),
    ("bad-version", Key::RefusalBadVersion),
    ("behind-chain", Key::ExitBehind),
    ("one-witness", Key::ExitOneWitness),
    (galeed_cli::door_fast::R_DOOR_UNDECIDED, Key::RefusalDoorUndecided),
    (galeed_cli::chain::R_CHAIN_UNSET, Key::RefusalChainUnset),
    ("build", Key::RefusalBuild),
    ("chain-mismatch", Key::RefusalChainMismatch),
    ("chain-read", Key::RefusalChainRead),
    ("chain-unreadable", Key::RefusalChainUnreadable),
    ("checksum", Key::RefusalChecksum),
    ("cli-anchor-unread", Key::RefusalCliAnchorUnread),
    ("code-hash", Key::RefusalCodeHash),
    ("company-address", Key::RefusalCompanyAddress),
    ("company-after-send", Key::RefusalCompanyAfterSend),
    ("company-book-unwritable", Key::RefusalCompanyBookUnwritable),
    ("company-empty", Key::RefusalCompanyEmpty),
    ("company-file-unreadable", Key::RefusalCompanyFileUnreadable),
    ("company-identity", Key::RefusalCompanyIdentity),
    ("company-no-key", Key::RefusalCompanyNoKey),
    ("company-not-current", Key::RefusalCompanyNotCurrent),
    ("company-not-executable", Key::RefusalCompanyNotExecutable),
    ("company-proposal-unknown", Key::RefusalCompanyProposalUnknown),
    ("company-structural", Key::RefusalCompanyStructural),
    ("company-time-ask", Key::CompanyTimeTitle),
    ("company-time-short", Key::RefusalCompanyTimeShort),
    ("company-unread", Key::RefusalCompanyUnread),
    ("company-unsaved", Key::RefusalCompanyUnsaved),
    ("company-unwritable", Key::RefusalCompanyUnwritable),
    ("complaint-disposition", Key::RefusalComplaintDisposition),
    ("complaint-need-profile", Key::RefusalComplaintNeedProfile),
    ("complaint-none", Key::RefusalComplaintNone),
    ("complaint-not-disposed", Key::RefusalComplaintNotDisposed),
    ("complaint-doc-missing", Key::RefusalComplaintDocMissing),
    ("seat-report-changed", Key::RefusalSeatReportChanged),
    ("complaint-not-presented", Key::RefusalComplaintNotPresented),
    ("complaint-not-removed", Key::RefusalComplaintNotRemoved),
    ("complaint-other-judge", Key::RefusalComplaintOtherJudge),
    ("complaint-period-inverted", Key::RefusalComplaintPeriodInverted),
    ("complaint-period-unread", Key::RefusalComplaintPeriodUnread),
    ("complaint-unknown", Key::RefusalComplaintUnknown),
    ("remove-by-complaint", Key::RefusalRemoveByComplaint),
    ("drawer-not-held", Key::RefusalDrawerNotHeld),
    ("drawer-not-address", Key::RefusalDrawerNotAddress),
    ("handoff-no-ledger", Key::RefusalNothingToHand),
    ("ledger-unread", Key::RefusalLedgerNotRead),
    ("which-account", Key::RefusalWhichAccount),
    ("card-too-long", Key::RefusalPassCardLong),
    (crate::publish::CHAIN_UNREAD, Key::CasesChainUnread),
    (crate::publish::SINGLE_SOURCE, Key::CasesSingleSource),
    ("context-moved", Key::RefusalContextMoved),
    ("create-seal-failed", Key::RefusalCreateSealFailed),
    ("date-like", Key::RefusalDateLike),
    ("derive", Key::RefusalDerive),
    ("desk-report-incomplete", Key::RefusalDeskReportIncomplete),
    ("desk.enter-refused", Key::RefusalDeskEnterRefused),
    ("desk.quit-waits", Key::RefusalDeskQuitWaits),
    ("destination-not-absolute", Key::RefusalDestinationNotAbsolute),
    ("destination-not-writable", Key::RefusalDestinationNotWritable),
    ("detail.join", Key::RefusalDetailJoin),
    ("diff-not-seen", Key::RefusalDiffNotSeen),
    ("dir", Key::RefusalDir),
    ("dispatch-unpicked", Key::RefusalDispatchUnpicked),
    ("door-shut", Key::FaultWhatDoorShut),
    ("door.not-queued", Key::RefusalDoorNotQueued),
    ("endpoints-none", Key::RefusalEndpointsNone),
    ("engagement-none", Key::RefusalEngagementNone),
    ("entries-foreign", Key::RefusalEntriesForeign),
    ("export-occupied", Key::RefusalExportOccupied),
    ("export-unwritable", Key::RefusalExportUnwritable),
    ("final", Key::RefusalSeatFinal),
    ("not-disputed", Key::RefusalSeatNotDisputed),
    ("past-window", Key::RefusalSeatPastWindow),
    ("lands-past-window", Key::RefusalSeatLandsLate),
    ("finish-pending", Key::RefusalFinishPending),
    ("foreign", Key::RefusalForeign),
    ("estimate-revert", Key::RefusalEstimateRevert),
    ("gas-over-cap", Key::RefusalGasOverCap),
    ("grey.broken-chain", Key::RefusalGreyBrokenChain),
    (crate::state::GREY_PENDING, Key::GreyPending),
    (crate::state::GREY_HANDED, Key::GreyHanded),
    (crate::state::GREY_PEN_LOOKING, Key::GreyPenLooking),
    (crate::state::GREY_PEN_UNREAD, Key::GreyPenUnread),
    (crate::state::GREY_OTHER_WINDOW, Key::BannerPenOtherWindow),
    (crate::state::GREY_NO_PEN, Key::BannerPenElsewhere),
    ("gstudio-no-accept-cell", Key::RefusalGstudioNoAcceptCell),
    ("handover", Key::RefusalHandover),
    ("head-mismatch", Key::RefusalHeadMismatch),
    ("key-bound", Key::RefusalKeyBound),
    ("inbox-list-unread", Key::DeskRelationUnreadSays),
    ("inbox-not-a-dispatch", Key::RefusalInboxNotADispatch),
    ("inbox-not-for-me", Key::RefusalInboxNotForMe),
    ("inbox-outside", Key::RefusalInboxOutside),
    ("inbox-track-unchecked", Key::RefusalInboxTrackUnchecked),
    ("inbox-unknown", Key::RefusalInboxUnknown),
    ("insufficient-funds", Key::RefusalInsufficientFunds),
    ("interrupted", Key::RefusalInterrupted),
    ("io", Key::RefusalIo),
    ("job-broke", Key::RefusalJobBroke),
    ("kept-unreadable", Key::RefusalKeptUnreadable),
    ("key-material", Key::RefusalKeyMaterial),
    ("keystore-address", Key::RefusalKeystoreAddress),
    ("keystore-cipher", Key::RefusalKeystoreCipher),
    ("keystore-form", Key::RefusalKeystoreForm),
    ("keystore-kdf", Key::RefusalKeystoreKdf),
    ("keystore-key", Key::RefusalKeystoreKey),
    ("keystore-mac", Key::RefusalKeystoreMac),
    ("keystore-params", Key::RefusalKeystoreParams),
    ("keystore-passphrase", Key::RefusalKeystoreMac),
    ("keystore-version", Key::RefusalKeystoreVersion),
    ("ledger-moved-while-exporting", Key::RefusalLedgerMovedWhileExporting),
    (crate::archive::R_NOT_ONE_LINE, Key::RefusalHandoffNotOneLine),
    (crate::archive::R_HANDOFF_UNREAD, Key::RefusalHandoffUnread),
    (crate::archive::R_NOT_BACK, Key::RefusalHandoffNotBack),
    (crate::archive::R_NO_NOTE, Key::RefusalHandoffNoteUnread),
    ("local-locked", Key::RefusalLocalLocked),
    ("local-seal", Key::RefusalLocalSeal),
    ("locked", Key::RefusalLocked),
    ("lost", Key::RefusalLost),
    ("machine-settings-unread", Key::RefusalMachineSettingsUnread),
    ("machine-unreadable", Key::RefusalMachineUnreadable),
    ("mnemonic", Key::RefusalMnemonic),
    ("network-fixed", Key::RefusalNetworkFixed),
    ("no-audit-this-round", Key::RefusalNoAuditThisRound),
    ("no-panel-book", Key::RefusalNoPanelBook),
    ("no-key", Key::RefusalNoKey),
    ("no-payout-registered", Key::RefusalNoPayoutRegistered),
    ("no-resend", Key::RefusalNoResend),
    ("no-scan-input", Key::WalletUnread),
    ("no-such-identity", Key::RefusalNoSuchIdentity),
    ("not-a-step", Key::RefusalNotAStep),
    ("not-empty", Key::RefusalNotEmpty),
    ("not-listed", Key::RefusalNotListed),
    ("not-serving", Key::RefusalNotServing),
    ("notified-unread", Key::RefusalNotifiedUnread),
    ("other", Key::RefusalOther),
    ("outside-basis", Key::RefusalOutsideBasis),
    ("over-count", Key::RefusalOverCount),
    ("over-entry", Key::RefusalOverEntry),
    ("over-pile", Key::RefusalOverPile),
    ("panel-book-key", Key::RefusalPanelBookKey),
    ("panel-expires", Key::RefusalPanelExpires),
    ("paper", Key::RefusalPaper),
    ("pass-card-leak", Key::RefusalPassCardLeak),
    ("pass-pair-cross-reference", Key::RefusalPassPairCrossReference),
    ("pass-protocol-unknown", Key::RefusalPassProtocolUnknown),
    ("pass-task-abandoned", Key::RefusalPassTaskAbandoned),
    ("passcode", Key::RefusalPasscode),
    ("passcode-alnum", Key::RefusalPasscodeAlnum),
    ("passcode-length", Key::RefusalPasscodeLength),
    ("passcode-mismatch", Key::RefusalPasscodeMismatch),
    ("passphrase-empty", Key::RefusalPassphraseEmpty),
    ("payload-cap", Key::RefusalPayloadCap),
    ("payout-is-signing-key", Key::RefusalPayoutIsSigningKey),
    ("pen-elsewhere", Key::RefusalPenElsewhere),
    ("pen-pending", Key::RefusalPenPending),
    ("pen-handed", Key::RefusalPenHanded),
    ("doc.no-version", Key::RefusalDocNoVersion),
    ("rotate.new-key-elsewhere", Key::RefusalRotateNewKeyElsewhere),
    ("rotate.doc-not-republished", Key::RefusalRotateDocNotRepublished),
    ("rotate.not-bound", Key::RefusalRotateNotBound),
    ("rotate.status-not-carried", Key::RefusalRotateStatusNotCarried),
    ("rotate.list-not-republished", Key::RefusalRotateListNotRepublished),
    ("rotate.guild-not-republished", Key::RefusalRotateGuildNotRepublished),
    ("judge-doc-old-form", Key::RefusalJudgeDocOldForm),
    ("receive-is-handoff", Key::RefusalReceiveIsHandoff),
    ("picked-unreadable", Key::RefusalPickedUnreadable),
    ("picked-folder-unreadable", Key::RefusalPickedFolderUnreadable),
    ("pile", Key::RefusalPile),
    ("pool-empty", Key::RefusalPoolEmpty),
    ("primary-undeletable", Key::RefusalPrimaryUndeletable),
    ("protocol-in-use", Key::RefusalProtocolInUse),
    ("protocol-item-empty", Key::RefusalProtocolItemEmpty),
    ("protocol-name-empty", Key::RefusalProtocolNameEmpty),
    ("protocol-not-a-protocol", Key::RefusalProtocolNotAProtocol),
    ("protocol-unknown", Key::RefusalProtocolUnknown),
    ("qr-self-check", Key::RefusalQrSelfCheck),
    ("qr-too-long", Key::RefusalQrTooLong),
    ("quality-unread", Key::RefusalQualityUnread),
    ("random-unavailable", Key::RefusalRandomUnavailable),
    ("read-broke", Key::RefusalReadBroke),
    ("reading-old-data", Key::RefusalReadingOldData),
    ("receipt", Key::RefusalReceipt),
    ("receipt-unreadable", Key::RefusalReceiptUnreadable),
    ("past-head", Key::RefusalPastHead),
    ("registry-undeployed", Key::RefusalRegistryUndeployed),
    ("recovery", Key::RefusalRecovery),
    ("refusal-no-pass", Key::RefusalRefusalNoPass),
    ("registry-check.differs", Key::RefusalRegistryCheckDiffers),
    ("registry-check.no-code", Key::RefusalRegistryCheckNoCode),
    ("venue-code-mismatch", Key::RefusalVenueCodeMismatch),
    ("venue-no-code", Key::RefusalVenueNoCode),
    ("venue-read", Key::RefusalChainRead),
    ("age-identity-unavailable", Key::RefusalAgeIdentity),
    ("recipient-form", Key::RefusalRecipientForm),
    ("small-order", Key::RefusalSmallOrder),
    (crate::doorcheck::R_BUNDLE, Key::RefusalRefusalBundle),
    (crate::doorcheck::R_UNPAIRED, Key::RefusalRefusalUnpaired),
    (crate::inbox::R_NO_PASS_KEPT, Key::RefusalPassNotKept),
    (crate::inbox::R_PASS_LEFT_KEY, Key::RefusalPassLeftKey),
    (galeed_cli::names::R_NOT_THE_CURRENT_KEY, Key::RefusalNotTheCurrentKey),
    (galeed_cli::names::R_VENUE_BOOK, Key::RefusalVenueBook),
    (galeed_cli::names::R_KEY_OFF_LINEAGE, Key::RefusalKeyOffLineage),
    (crate::publish::R_HOLDER_NOT_HERE, Key::RefusalHolderNotHere),
    (crate::publish::R_NOTE_CONFLICT, Key::RefusalNoteConflict),
    (galeed_venue::read::NOT_A_VENUE, Key::RefusalNotAVenue),
    (galeed_venue::read::NO_SUCH_SEAT, Key::RefusalNoSuchSeat),
    (galeed_venue::read::REVERTED, Key::RefusalCallReverted),
    (galeed_evidence::Unlisted::NameEmpty.name(), Key::RefusalFileNameEmpty),
    (galeed_evidence::Unlisted::NameCharset.name(), Key::RefusalFileNameCharset),
    (galeed_evidence::Unlisted::NamePath.name(), Key::RefusalFileNamePath),
    (galeed_evidence::Unlisted::NameJunk.name(), Key::RefusalFileNameJunk),
    (galeed_evidence::Unlisted::MediaType.name(), Key::RefusalFileMediaType),
    (crate::verdict::SEALED_NOT_UNPACKED, Key::RefusalSealedNotUnpacked),
    (crate::verdict::EXTRA_WANTED, Key::RefusalExtraWanted),
    (crate::verdict::EXTRA_SHAPE, Key::RefusalExtraShape),
    (crate::verdict::EXTRA_UNWANTED, Key::RefusalExtraUnwanted),
    (crate::verdict::SEALED_NONE, Key::RefusalSealedNone),
    (crate::verdict::SEALED_NOT_FOUND, Key::RefusalSealedNotFound),
    (crate::verdict::SEALED_UNDECRYPTABLE, Key::RefusalSealedUndecryptable),
    (crate::verdict::SEALED_DIFFERS, Key::RefusalSealedDiffers),
    (crate::verdict::SEALED_UNWRITTEN, Key::RefusalSealedUnwritten),
    (crate::ledger::LINEAGE_UNREAD, Key::CasesLineageUnread),
    (crate::verdict::SEALED_UNDELIVERED, Key::RefusalSealedUndelivered),
    ("registry-check.unavailable", Key::RefusalRegistryCheckUnavailable),
    ("registry-no-node", Key::RefusalRegistryNoNode),
    ("registry-shape", Key::RefusalRegistryShape),
    ("removal-reason-empty", Key::RefusalRemovalReasonEmpty),
    ("report-body-unreadable", Key::RefusalReportBodyUnreadable),
    ("report-case-not-on-chain", Key::RefusalReportCaseNotOnChain),
    ("report-dir-in-zikaron", Key::RefusalReportDirInZikaron),
    (galeed_cli::zikaron::ADDRESSED, Key::RefusalKitAddressed),
    ("report-gate-not-green", Key::RefusalReportGateNotGreen),
    (crate::reports::R_RECIPIENT_FORM, Key::RefusalReportRecipientForm),
    (crate::reports::R_RECIPIENT_MODULUS, Key::RefusalReportRecipientModulus),
    (crate::reports::R_RECIPIENT_SMALL_ORDER, Key::RefusalReportRecipientSmallOrder),
    ("no-binding", Key::PickNoBinding),
    ("report-not-signed", Key::RefusalReportNotSigned),
    ("report.kit-gone", Key::RefusalReportKitGone),
    ("resend-above-shown", Key::RefusalResendAboveShown),
    ("restore.pending-unmarked", Key::RefusalRestorePendingUnmarked),
    ("retrieve-clashes", Key::RefusalRetrieveClashes),
    ("retrieve-not-in-backup", Key::RefusalRetrieveNotInBackup),
    ("roster-adopt-none", Key::RefusalRosterAdoptNone),
    ("roster-adopt-unreadable", Key::RefusalRosterAdoptUnreadable),
    ("roster-draft", Key::RefusalRosterDraft),
    ("roster-draft-none", Key::RefusalRosterDraftNone),
    ("roster.draft-moved", Key::RefusalRosterDraftMoved),
    (crate::desk_action::drafts::R_JUDGE_LISTED, Key::RefusalRosterJudgeListed),
    (crate::align::R_NO_HOME, Key::RefusalAlignNoHome),
    (crate::align::R_NO_NODE, Key::RefusalAlignNoNode),
    (crate::align::R_NOT_SENT, Key::RefusalAlignNotSent),
    (crate::align::R_NO_CHAIN, Key::RefusalAlignNoChain),
    (crate::align::R_TEST_MODE, Key::RefusalAlignTestMode),
    (crate::align::R_IN_FLIGHT, Key::RefusalAlignInFlight),
    (crate::align::R_CARRY_OTHER, Key::CarryOther),
    (crate::align::R_NO_GAS, Key::RefusalAlignNoGas),
    (crate::align::R_FIRST_CHAIN, Key::RefusalAlignFirstChain),
    (crate::align::R_LISTED, Key::RefusalAlignListed),
    (crate::align::R_CONTRACTS, Key::RefusalAlignContracts),
    (crate::align::R_NOT_ADDED, Key::RefusalAlignNotAdded),
    (crate::align::R_FEW_NODES, Key::RefusalAlignFewNodes),
    (crate::bridge::R_NO_LANE, Key::RefusalBridgeNoLane),
    (crate::bridge::R_NOT_HOME, Key::RefusalBridgeNotHome),
    (crate::bridge::R_NO_BRIDGE, Key::RefusalBridgeNoBridge),
    (crate::bridge::R_IN_FLIGHT, Key::RefusalBridgeInFlight),
    (crate::bridge::R_UNSAVED, Key::RefusalBridgeUnsaved),
    (crate::bridge::R_UNREAD, Key::RefusalBridgeUnread),
    (crate::ethsend::R_ADDRESS, Key::RefusalEthSendAddress),
    (crate::ethsend::R_SELF, Key::RefusalEthSendSelf),
    (crate::ethsend::R_AGAIN, Key::RefusalEthSendAgain),
    (crate::ethsend::R_REVERTED, Key::RefusalEthSendReverted),
    (crate::bridge::R_SHORT, Key::RefusalBridgeShort),
    (crate::bridge::R_ALL_UNSETTLED, Key::RefusalBridgeAllUnsettled),
    (crate::bridge::R_ZERO, Key::RefusalBridgeZero),
    (crate::bridge::R_FIND_OTHER, Key::RefusalBridgeFindOther),
    (crate::bridge::R_FIND_KIND, Key::RefusalBridgeFindKind),
    (crate::bridge::R_FIND_PENDING, Key::RefusalBridgeFindPending),
    (crate::bridge::R_REVERTED, Key::RefusalBridgeReverted),
    (crate::bridge::R_L1_SHORT, Key::RefusalBridgeL1Short),
    (crate::bridge::R_L1_CODE, Key::RefusalBridgeL1Code),
    (crate::bridge::R_CLAIM_FAILS, Key::RefusalBridgeClaimFails),
    (crate::bridge::R_NOT_YET, Key::RefusalBridgeNotYet),
    (crate::bridge::R_PROOF_UNREAD, Key::RefusalBridgeProofUnread),
    (crate::bridge::R_PROOF_BAD, Key::RefusalBridgeProofBad),
    (crate::bridge::R_GAME_TYPE, Key::RefusalBridgeGameType),
    (crate::bridge::R_BACK_REVERTED, Key::RefusalBridgeBackReverted),
    (crate::bridge::R_NO_FLOW, Key::RefusalBridgeNoFlow),
    (crate::bridge::R_NOTHING_NEXT, Key::RefusalBridgeNothingNext),
    (crate::governing::R_BENT, Key::RefusalReaderBent),
    (crate::governing::R_NOT_TEXT, Key::RefusalReaderNotText),
    (crate::governing::R_GONE, Key::RefusalReaderGone),
    (crate::governing::R_NO_SEAT, Key::RefusalReaderNoSeat),
    (crate::governing::R_EXISTS, Key::RefusalReaderExists),
    (crate::governing::R_UNSAVED, Key::RefusalReaderUnsaved),
    (galeed_casepost::post::E_NOT_SET_UP, Key::RefusalMsgNotSetUp),
    (galeed_casepost::post::E_OFF, Key::RefusalMsgOff),
    (galeed_casepost::post::E_NOT_CURRENT, Key::RefusalMsgNotCurrent),
    (galeed_casepost::post::E_CLOSED, Key::RefusalMsgClosed),
    (galeed_casepost::post::E_EMPTY, Key::RefusalMsgEmpty),
    (galeed_casepost::post::E_UNSENT, Key::RefusalMsgUnsent),
    (galeed_casepost::post::E_NO_FILES, Key::RefusalMsgNoFiles),
    (galeed_casepost::post::E_NO_MESSAGE, Key::RefusalMsgNoMessage),
    (galeed_casepost::post::E_NOT_FILE, Key::RefusalMsgNotFile),
    (galeed_casepost::post::E_NOT_MINE, Key::RefusalMsgNotMine),
    (galeed_casepost::post::E_STATION_HAVE, Key::RefusalMsgStationHave),
    (galeed_casepost::post::E_STATION_NOT_IN, Key::RefusalMsgStationNotIn),
    (galeed_casepost::post::E_STATION_LAST, Key::RefusalMsgStationLast),
    (galeed_casepost::post::E_CHAIN_UNREAD, Key::RefusalMsgChainUnread),
    (galeed_casepost::post::E_STORE, Key::RefusalMsgStore),
    (galeed_casepost::refuse::KEY, Key::RefusalMsgKey),
    (galeed_casepost::refuse::TOO_LONG, Key::RefusalMsgTooLong),
    (galeed_casepost::refuse::TOO_LARGE, Key::RefusalMsgTooLarge),
    (galeed_casepost::refuse::FILES_MEDIA, Key::RefusalMsgFilesMedia),
    (galeed_casepost::refuse::FILES_REFUSED, Key::RefusalMsgFilesRefused),
    (galeed_casepost::refuse::FILES_DOWN, Key::RefusalMsgFilesDown),
    (galeed_casepost::refuse::FILE_GONE, Key::RefusalMsgFileGone),
    (galeed_casepost::refuse::FILE_HASH, Key::RefusalMsgFileHash),
    (galeed_casepost::refuse::FILE_NAME, Key::RefusalMsgFileName),
    (galeed_casepost::refuse::PARTIES_SHORT, Key::RefusalMsgPartiesShort),
    (galeed_casepost::refuse::LINE_ALONE, Key::RefusalMsgLineAlone),
    (galeed_casepost::refuse::HIDDEN_LINE, Key::RefusalMsgHiddenLine),
    (galeed_casepost::refuse::HIDDEN_NO_JUDGE, Key::RefusalMsgHiddenNoJudge),
    (galeed_casepost::refuse::NOT_MEMBER, Key::RefusalMsgNotMember),
    (galeed_casepost::refuse::RELAY_DOWN, Key::RefusalMsgRelayDown),
    (galeed_casepost::refuse::RELAY_REFUSED, Key::RefusalMsgRelayRefused),
    (galeed_casepost::refuse::AUTH_REFUSED, Key::RefusalMsgAuthRefused),
    (galeed_casepost::refuse::SHAPE, Key::RefusalMsgShape),
    (galeed_casepost::refuse::URL, Key::RefusalMsgUrl),
    (galeed_casepost::refuse::CONFLICT, Key::RefusalMsgConflict),
    (galeed_casepost::refuse::ENTROPY, Key::RefusalMsgEntropy),
    (crate::casepost::E_NO_CASE, Key::RefusalMsgNoCase),
    (crate::casepost::NOT_STANDARD, Key::RefusalMsgNotStandard),
    (crate::casepost::NOT_BINDING, Key::RefusalMsgNotBinding),
    (crate::casepost::NOT_JUDGE, Key::RefusalMsgNotJudge),
    (crate::exhibits::E_NOT_IN_STORE, Key::RefusalEvNotInStore),
    (crate::exhibits::E_NOT_CHECKED, Key::RefusalEvNotChecked),
    (crate::exhibits::E_SEALED, Key::RefusalEvSealed),
    (crate::exhibits::E_EXISTS, Key::RefusalEvExists),
    (crate::exhibits::E_UNSAVED, Key::RefusalEvUnsaved),
    (crate::received::E_UNMARKED, Key::RefusalReceivedUnmarked),
    (crate::exhibits::E_NO_FILES, Key::RefusalEvNoFiles),
    (crate::exhibits::E_NOT_COMMITTED, Key::RefusalEvNotCommitted),
    (crate::exhibits::E_ON_CHAIN, Key::RefusalEvOnChain),
    (crate::exhibits::E_PACK, Key::RefusalEvPack),
    (crate::exhibits::E_CHAIN, Key::RefusalEvChain),
    (crate::addrbook::R_ADDRESS, Key::BookBadAddress),
    (crate::addrbook::R_LABEL, Key::ErrECANDSLABEL),
    (crate::addrbook::R_NAMED, Key::BookNamed),
    (crate::addrbook::R_NOT_IN, Key::BookNotIn),
    (crate::addrbook::R_VENUE, Key::BookVenue),
    (crate::align::R_LEFT, Key::RefusalAlignLeft),
    (crate::align::R_START_UNFOUND, Key::RefusalAlignStartUnfound),
    (crate::align::R_STANDARD_ABSENT, Key::RefusalAlignStandardAbsent),
    (crate::align::R_STANDARD_UNREAD, Key::RefusalAlignStandardUnread),
    ("covenant.draft-moved", Key::RefusalCovenantDraftMoved),
    ("rules-shape", Key::RefusalRulesShape),
    ("no-deployer", Key::RefusalNoDeployer),
    ("router-init-hash", Key::RefusalRouterInitHash),
    ("router-table", Key::RefusalRouterTable),
    ("router-code-hash", Key::RefusalRouterCodeHash),
    ("router-no-code", Key::RefusalRouterNoCode),
    ("archive-manifest", Key::RefusalArchiveManifest),
    ("archive-no-ledger", Key::RefusalArchiveNoLedger),
    ("roster-same-as-current", Key::RosterSameAsCurrent),
    ("roster-unresolved", Key::RefusalRosterUnresolved),
    ("roster-unread", Key::RefusalRosterUnread),
    (crate::panel::R_NO_ROSTER, Key::GuildNoRoster),
    ("E_NO_DOCUMENT", Key::GuildNoRoster),
    ("E_RETIRED", Key::GuildRetired),
    ("run", Key::RefusalRun),
    ("send", Key::RefusalSend),
    ("service-readback", Key::RefusalServiceReadback),
    ("service-unread-before", Key::RefusalServiceUnreadBefore),
    ("settings-unread", Key::RefusalSettingsUnread),
    ("shape", Key::RefusalShape),
    ("silence-chain-time-unread", Key::RefusalSilenceChainTimeUnread),
    ("start-block-bad", Key::RefusalStartBlockBad),
    ("store", Key::RefusalStore),
    (galeed_cli::names::R_SEND_UNKEPT, Key::RefusalSendUnkept),
    (galeed_cli::names::R_IN_THE_WAY, Key::RefusalInTheWay),
    ("studio.no-draft", Key::RefusalStudioNoDraft),
    ("subdir", Key::RefusalSubdir),
    ("subscription-already-listed", Key::RefusalSubscriptionAlreadyListed),
    ("subscription-chain-unread", Key::RefusalSubscriptionChainUnread),
    ("subscription-inviter-unread", Key::RefusalSubscriptionInviterUnread),
    ("subscription-inviter-unread:unpublished", Key::RefusalSubscriptionInviterUnpublished),
    ("dispatch-note-unkept", Key::RefusalDispatchNoteUnkept),
    ("inbox-not-abandoned", Key::RefusalInboxNotAbandoned),
    ("protocol-table-shape", Key::RefusalProtocolTableShape),
    ("subscription-list-unread", Key::RefusalSubscriptionListUnread),
    ("subscription-no-registry", Key::RefusalSubscriptionNoRegistry),
    ("subscription-not-an-invitation", Key::RefusalSubscriptionNotAnInvitation),
    ("subscription-not-for-me", Key::RefusalSubscriptionNotForMe),
    ("subscription-not-listed", Key::RefusalSubscriptionNotListed),
    ("subscription-not-migrated", Key::RefusalSubscriptionNotMigrated),
    ("subscription-unknown", Key::RefusalSubscriptionUnknown),
    ("succeed-reason", Key::RefusalSucceedReason),
    ("succeed-cycle", Key::RefusalSucceedCycle),
    ("succeed-not-own", Key::RefusalSucceedNotOwn),
    ("succeed-to", Key::RefusalSucceedTo),
    ("succeed-unconfirmed", Key::RefusalSucceedUnconfirmed),
    ("tenure-not-listed", Key::RefusalTenureNotListed),
    ("tip-forked", Key::RefusalTipForked),
    ("tmp", Key::RefusalTmp),
    ("token-bad-address", Key::RefusalTokenBadAddress),
    ("token-decimals-bad", Key::RefusalTokenDecimalsBad),
    ("token-decimals-mismatch", Key::RefusalTokenDecimalsMismatch),
    ("token-in-use", Key::RefusalTokenInUse),
    ("token-label-empty", Key::RefusalTokenLabelEmpty),
    ("token-no-code", Key::RefusalTokenNoCode),
    ("token-repeated", Key::RefusalTokenRepeated),
    ("token-unknown", Key::RefusalTokenUnknown),
    ("track-no-seat", Key::RefusalTrackNoSeat),
    ("track-unanchored", Key::RefusalTrackUnanchored),
    ("track-unresolved", Key::RefusalTrackUnresolved),
    ("transaction-refused", Key::RefusalTransactionRefused),
    ("tx-void", Key::RefusalTxVoid),
    (galeed_cli::names::R_NONCE_GAP, Key::FaultWhatNonceGap),
    (crate::moves::R_REQUEST_GAP, Key::FaultWhatNonceGap),
    ("unknown-file", Key::DoorWhyUnknownFile),
    ("unknown-word", Key::RefusalUnknownWord),
    ("unread", Key::RefusalUnread),
    ("unreadable", Key::RefusalUnreadable),
    ("url-form", Key::RefusalUrlForm),
    ("url-host", Key::RefusalUrlHost),
    ("url-port", Key::RefusalUrlPort),
    ("url-scheme", Key::RefusalUrlScheme),
    ("vault", Key::RefusalVault),
    ("vault-absent", Key::RefusalVaultAbsent),
    ("vault-bad-identities", Key::RefusalVaultBadIdentities),
    ("vault-bad-member", Key::RefusalVaultBadMember),
    ("vault-bad-version", Key::RefusalVaultBadVersion),
    ("vault-present", Key::RefusalVaultPresent),
    ("verdict.draft-case", Key::RefusalVerdictDraftCase),
    ("verdict.draft-unreadable", Key::RefusalVerdictDraftUnreadable),
    ("version-unresolved", Key::RefusalVersionUnresolved),
    ("wallet.nothing-claimable", Key::RefusalWalletNothingClaimable),
    ("who.endpoint", Key::RefusalWhoEndpoint),
    ("who.node", Key::RefusalWhoNode),
    ("who.no-receipt", Key::RefusalWhoNoReceipt),
    ("word-count", Key::RefusalWordCount),
    ("words-check", Key::RefusalWordsCheck),
    ("worker-busy", Key::RefusalWorkerBusy),
    ("owed-anchors", Key::RefusalOwedAnchors),
    ("to-not-held", Key::RefusalToNotHeld),
    ("book-absent", Key::RefusalBookAbsent),
    ("to-zero", Key::RefusalToZero),
    ("to-entered", Key::RefusalToEntered),
    (galeed_cli::names::R_TO_SERVED, Key::RefusalToServed),
    (galeed_cli::names::R_TO_OPENED_HERE, Key::RefusalToOpenedHere),
    (galeed_cli::names::R_TO_OPENED_ON_CHAIN, Key::RefusalToOpenedOnChain),
    (galeed_cli::names::R_ON_CHAIN, Key::RefusalOnChain),
    (crate::amanah::R_VENUE_EXISTS, Key::RefusalVenueExists),
    (crate::panel::R_NO_TARGET, Key::RefusalPanelTargetAbsent),
    (crate::panel::R_LATE_ROSTER, Key::RefusalEngageLateRoster),
    (crate::panel::R_LATE_CHECK, Key::RefusalEngageLateCheck),
    (crate::moves::R_HOUSE_UNCOPIED, Key::RefusalHouseUncopied),
    (crate::moves::R_SWEEP_UNKEPT, Key::RefusalSweepUnkept),
    (crate::moves::R_SWEEP_UNSETTLED, Key::RefusalSweepUnsettled),
    (crate::moves::R_SWEEP_NOT_MOVED, Key::RefusalSweepNotMoved),
    (crate::moves::R_SWEEP_IN_FLIGHT, Key::RefusalSweepInFlight),
    (galeed_cli::succession::SWEEP_FEE_UNREAD, Key::RefusalSweepFeeUnread),
    (crate::archive::R_PAPER_NOT_OURS, Key::RefusalPaperNotOurs),
    (crate::archive::R_PAPER_OTHER, Key::RefusalPaperOther),
    (crate::archive::R_PAPER_NAMELESS, Key::RefusalPaperNameless),
    ("not-pending", Key::RefusalNotPending),
    ("request-form", Key::RefusalRequestForm),
    ("request-unestimated", Key::RefusalRequestUnestimated),
    ("stranger-card", Key::RefusalStrangerCard),
    ("succession.pending", Key::RefusalSuccessionPending),
    ("certificate-unwritten", Key::RefusalCertificateUnwritten),
    ("key-retired", Key::GreyRetired),
    (galeed_cli::names::R_ENGAGE_TX_PENDING, Key::RefusalEngageTxPending),
    (galeed_cli::names::R_ENGAGE_TX_ELSEWHERE, Key::RefusalEngageTxElsewhere),
    (galeed_cli::names::R_ENGAGE_TX_CARRIES_NONE, Key::RefusalEngageTxCarriesNone),
    ("passcode-empty", Key::RefusalPasscodeEmpty),
    ("seat-mismatch", Key::RefusalSeatMismatch),
    ("kdf", Key::RefusalKdf),
    ("keystore", Key::RefusalKeystore),
    ("key-store", Key::RefusalKeyStore),
    ("ledger-findings", Key::RefusalLedgerFindings),
    ("identity", Key::RefusalIdentity),
    ("domain-unregistered", Key::RefusalDomainUnregistered),
    ("manifest", Key::RefusalManifest),
    ("scan", Key::RefusalScan),
    (galeed_cli::names::PANEL_MEMBER_UNREAD, Key::RefusalPanelMemberUnread),
    ("ledger-undecided", Key::RefusalLedgerUndecided),
    ("audit-aborted", Key::AuditBroke),
    ("no-basis", Key::RefusalNoBasis),
    ("not-amanah", Key::RefusalNotAmanah),
    (galeed_cli::names::R_NO_DOC_VERSION, Key::RefusalNoDocVersion),
    (galeed_cli::names::R_DOC_ENTRY_CHOICE, Key::RefusalDocEntryChoice),
    (galeed_cli::names::R_GUILD_COPY, Key::RefusalGuildCopyNotOffered),
    ("other-chain", Key::RefusalOtherChain),
    ("basis-pending", Key::RefusalBasisPending),
    ("state-unnamed", Key::RefusalStateUnnamed),
    ("settings", Key::RefusalSettingsUnread),
    ("from-not-key", Key::RefusalFromNotKey),
    ("venue-not-declared", Key::RefusalVenueNotDeclared),
    ("covenant-behind", Key::RefusalCovenantBehind),
    ("case-ended", Key::RefusalCaseEnded),
    ("quote-type-unencodable", Key::RefusalQuoteTypeUnencodable),
    ("conflict", Key::RefusalConflict),
    ("panel-refused", Key::RefusalPanelRefused),
    ("no-covenant", Key::RefusalNoCovenant),
    ("build-refused", Key::RefusalBuildRefused),
    ("token-decimals-unread", Key::RefusalTokenDecimalsUnread),
    ("succeed-statement", Key::RefusalSucceedStatement),
    ("engagements-unreadable", Key::RefusalEngagementsUnreadable),
    ("engage-tx-not-on-book", Key::RefusalEngageTxNotOnBook),
    ("target-not-quoted", Key::RefusalTargetNotQuoted),
    ("panel-book-code", Key::RefusalPanelBookCode),
    ("roundtrip", Key::RefusalRoundtrip),
    ("listed", Key::RefusalListedForm),
    ("pending-queue", Key::RefusalPendingQueue),
    ("key-delegated", Key::RefusalKeyDelegated),
    ("key-has-code", Key::RefusalKeyHasCode),
    ("key-code-unread", Key::RefusalKeyCodeUnread),
    ("E_CHAIN_ID", Key::RefusalChainIdMismatch),
    ("E_NO_ENDPOINT", Key::RefusalNoEndpointForChain),
    ("E_UNANSWERED", Key::RefusalUnanswered),
    ("E_TX_NOT_ITSELF", Key::RefusalTxNotItself),
    ("E_MALFORMED", Key::RefusalMalformedAnswer),
    ("round-in-flight", Key::RefusalRoundInFlight),
    ("draw-case-ended", Key::RefusalDrawCaseEnded),
    ("draw-other-root", Key::RefusalDrawOtherRoot),
    ("draw-not-armed", Key::RefusalDrawNotArmed),
    ("draw-arming-block", Key::RefusalDrawArmingBlock),
    ("draw-past-deadline", Key::RefusalDrawPastDeadline),
    ("draw-panel-unknown", Key::RefusalDrawPanelUnknown),
    ("draw-no-funds", Key::RefusalDrawNoFunds),
    ("pool-no-registry", Key::RefusalPoolNoRegistry),
    ("succession-refused", Key::RefusalSuccessionRefused),
    ("complaint-file-unread", Key::RefusalComplaintFileUnread),
    ("complaint-file-not-canonical", Key::RefusalComplaintFileNotCanonical),
    ("complaint-file-signature", Key::RefusalComplaintFileSignature),
    ("complaint-file-no-seat", Key::RefusalComplaintFileNoSeat),
    ("complaint-file-roles-unread", Key::RefusalComplaintFileRolesUnread),
    ("complaint-file-not-party", Key::RefusalComplaintFileNotParty),
    ("complaint-file-other-guild", Key::RefusalComplaintFileOtherGuild),
    ("complaint-file-other-chain", Key::RefusalComplaintFileOtherChain),
    ("complaint-file-attachment", Key::RefusalComplaintFileAttachment),
    ("complaint-file-pass", Key::RefusalComplaintFilePass),
    ("payout-declared", Key::RefusalPayoutDeclared),
    ("payout-mixed", Key::RefusalPayoutMixed),
    ("payout-undetermined", Key::RefusalPayoutUndetermined),
    ("payout-unread", Key::RefWhyUnread),
    ("covenant-not-on-chain", Key::RefusalCovenantNotHere),
    ("covenant-names-no-venue", Key::RefusalCovenantNoVenue),
    ("covenant-not-in-ledger", Key::RefusalCovenantUnknown),
    ("no-seat-found", Key::RefusalNoSeatFound),
    ("split-absent", Key::RefusalSplitAbsent),
    ("split-other-code", Key::RefusalSplitCode),
    ("split-other-terms", Key::RefusalSplitTerms),
    ("split-not-opened", Key::RefusalSplitUnopened),
    ("not-a-split", Key::RefusalNotASplit),
    ("nothing-to-split", Key::RefusalNothingToSplit),
    ("key-published-of-its-own", Key::RefusalKeyPublished),
    ("referral-company", Key::RefusalReferralCompany),
    ("payout-no-contract", Key::RefusalPayoutNoContract),
    ("referral-expired", Key::RefusalReferralExpired),
    ("referral-not-standing", Key::RefusalReferralVoid),
    ("referral-awaiting-consent", Key::RefusalReferralAwaiting),
    ("referral-not-started", Key::RefusalReferralEarly),
    ("referral-incomplete", Key::RefusalReferralIncomplete),
    ("referral-replaced", Key::RefusalReferralReplaced),
    ("referral-unknown", Key::RefusalReferralUnknown),
    ("referral-unread", Key::RefusalReferralUnread),
];

const PAYOUT_ITEM: [(&str, Key); 13] = [
    ("head", Key::RefItemHead),
    ("book", Key::RefItemBook),
    ("documents", Key::RefItemDocuments),
    ("consents", Key::RefItemConsents),
    ("block-times", Key::RefItemTimes),
    ("anchors", Key::RefItemAnchors),
    ("anchor-proofs", Key::RefItemProofs),
    ("ledger-root", Key::RefItemRoot),
    ("venue-code", Key::RefItemVenue),
    ("seated-logs", Key::RefItemSeats),
    ("seat", Key::RefItemSeat),
    ("seat-judge", Key::RefItemJudge),
    ("split", Key::RefItemSplit),
];

pub fn payout_item(w: &str) -> Option<Key> {
    PAYOUT_ITEM.iter().find(|(n, _)| *n == w).map(|(_, k)| *k)
}

const CHAIN_NAME: [(&str, Key); 7] = [
    ("1", Key::DeployMainnet),
    ("10", Key::ChainOpMainnet),
    ("11155111", Key::ChainName11155111),
    ("11155420", Key::ChainName11155420),
    ("42161", Key::ChainArbitrumOne),
    ("8453", Key::ChainName8453),
    ("84532", Key::ChainName84532),
];

const DUTY_ITEM: [(&str, Key); 28] = [
    ("advance-due", Key::DutyItemAdvanceDue),
    ("audit", Key::DutyItemAudit),
    ("claimable", Key::DutyItemClaimable),
    ("committed", Key::DutyItemCommitted),
    ("disagreement", Key::DutyItemDisagreement),
    ("engaged", Key::DutyItemEngaged),
    ("dispatch-deadline", Key::DutyItemDispatchDeadline),
    ("guild-venue", Key::DutyItemGuildVenue),
    ("moved", Key::DutyItemKeyrotation),
    ("lapse", Key::DutyItemLapse),
    ("note-deadline", Key::DutyItemDispatchDeadline),
    ("offer", Key::WatchGroupOffers),
    ("over-cap", Key::DutyItemOverCap),
    ("pass-window", Key::DutyItemPassWindow),
    ("pool-check", Key::DutyItemPoolCheck),
    ("proposal", Key::DutyItemProposal),
    ("publish", Key::DutyItemPublish),
    ("report-gate", Key::DutyItemReportGate),
    ("report-missing", Key::DutyItemReportMissing),
    ("report-uncommitted", Key::DutyItemReportUncommitted),
    ("served-owed", Key::DutyItemServedOwed),
    ("served-pending", Key::DutyItemServedPending),
    ("served-unlisted", Key::DutyItemServedUnlisted),
    ("silence", Key::GhomeSilence),
    ("sub-pending", Key::DutyItemSubPending),
    ("unanchored", Key::WatchGroupUnanchored),
    ("window", Key::DutyItemWindow),
    ("withdraw-stale", Key::DutyItemWithdrawStale),
];

const DUTY_ACT: [(&str, Key); 28] = [
    ("advance-due", Key::DutyActAdvanceDue),
    ("audit", Key::DutyActAudit),
    ("claimable", Key::DutyActClaimable),
    ("committed", Key::DutyActCommitted),
    ("disagreement", Key::DutyActDisagreement),
    ("engaged", Key::PanelReengage),
    ("dispatch-deadline", Key::DutyActDispatchDeadline),
    ("guild-venue", Key::DutyActGuildVenue),
    ("moved", Key::DutyActKeyrotation),
    ("lapse", Key::DutyActLapse),
    ("note-deadline", Key::DutyActNoteDeadline),
    ("offer", Key::DutyActOffer),
    ("over-cap", Key::DutyActOverCap),
    ("pass-window", Key::DutyActPassWindow),
    ("pool-check", Key::DutyActPoolCheck),
    ("proposal", Key::DutyActProposal),
    ("publish", Key::DutyActPublish),
    ("report-gate", Key::DutyActReportGate),
    ("report-missing", Key::DutyActReportMissing),
    ("report-uncommitted", Key::DutyActReportUncommitted),
    ("served-owed", Key::DutyActServedOwed),
    ("served-pending", Key::DutyActServedPending),
    ("served-unlisted", Key::DutyActServedUnlisted),
    ("silence", Key::DutyActSilence),
    ("sub-pending", Key::DutyActSubPending),
    ("unanchored", Key::LedgerQueueTitle),
    ("window", Key::DutyActWindow),
    ("withdraw-stale", Key::DutyActWithdrawStale),
];

const DUTY_SRC: [(&str, Key); 12] = [
    ("chain", Key::DutySrcChain),
    ("guild-book", Key::DutySrcGuildBook),
    ("ledger", Key::NavLogView),
    ("note-field", Key::DutySrcNoteField),
    ("pass-field", Key::DutySrcPassField),
    ("registry", Key::TenureSourceRegistry),
    ("reports", Key::DutySrcReports),
    ("roster", Key::GuildRoster),
    ("seat-window", Key::DutySrcSeatWindow),
    ("self-audit", Key::AuditTitle),
    ("served", Key::DutySrcServed),
    ("wallet", Key::DutySrcWallet),
];

const DUTY_NOT_HERE: [(&str, Key); 1] = [
    ("claims", Key::DutyNotHereClaims),
];

const DISPATCH_GO: [(&str, Key); 3] = [
    ("anchor", Key::DispatchGoAnchor),
    ("entry", Key::DispatchGoEntry),
    ("note", Key::DispatchGoNote),
];

const DISPATCH_STEP: [(&str, Key); 3] = [
    ("anchor", Key::DispatchStepAnchor),
    ("entry", Key::DispatchStepEntry),
    ("note", Key::DispatchStepNote),
];

const TENURE_STATE: [(&str, Key); 3] = [
    ("kept", Key::ArchiveConfirmLeft),
    ("open", Key::TenureStateOpen),
    ("removed", Key::TenureStateRemoved),
];

const LEDGER_KIND: [(&str, Key); 10] = [
    ("amanah", Key::GuildTabTerms),
    ("annotation", Key::KindAnnotation),
    ("galeed.dispatch/1", Key::LedgerKindGaleedDispatch1),
    ("galeed.payout/1", Key::LedgerKindGaleedPayout1),
    ("genesis", Key::LedgerKindGenesis),
    ("judgment", Key::VerdictPaper),
    ("keybinding", Key::LedgerKindKeybinding),
    ("migration", Key::KindMigration),
    ("resignation", Key::LedgerKindResignation),
    ("succession", Key::LedgerKindSuccession),
];

const PANEL_SUB: [(&str, Key); 6] = [
    ("invited", Key::PanelSubInvited),
    ("listed", Key::PanelSubListed),
    ("mismatch", Key::PanelSubMismatch),
    ("released", Key::PanelSubReleased),
    ("unread", Key::VerdictRefundUnread),
    ("withdrawn", Key::PanelSubWithdrawn),
];

const PANEL_KIND: [(&str, Key); 2] = [
    ("book", Key::StudioItemStandard),
    ("venue", Key::StudioItemAddress),
];

const DOOR_WHY: [(&str, Key); 8] = [
    ("damaged", Key::DoorWhyDamaged),
    ("format", Key::DoorWhyFormat),
    ("level", Key::DoorWhyLevel),
    ("mode", Key::DoorWhyMode),
    ("no-code", Key::DoorWhyNoCode),
    ("size", Key::DoorWhySize),
    ("unknown-file", Key::DoorWhyUnknownFile),
    ("version", Key::DoorWhyVersion),
];

const DOOR_JUDGE_FROM: [(&str, Key); 2] = [
    ("contract", Key::DoorJudgeFromContract),
    ("typed", Key::DoorJudgeFromTyped),
];

const DOOR_CHECK: [(&str, Key); 6] = [
    ("anchor", Key::DeskCheckAnchor),
    ("bench", Key::RosterVerifyBench),
    ("clock", Key::DoorCheckClock),
    ("ledger", Key::NavLogView),
    ("note", Key::VerdictNote),
    ("pass", Key::RailPass),
];

const DOOR_MISSING: [(&str, Key); 7] = [
    ("basis", Key::DoorMissingBasis),
    ("chain", Key::DoorMissingChain),
    ("ledger-bytes", Key::DoorMissingLedgerBytes),
    ("ledger-foreign", Key::DoorMissingLedgerForeign),
    ("registry", Key::DoorMissingRegistry),
    ("root", Key::DoorMissingRoot),
    ("scan", Key::DoorMissingScan),
];

const DOOR_CLOCK: [(&str, Key); 4] = [
    ("chain", Key::DoorClockChain),
    ("device", Key::DoorClockDevice),
    ("none", Key::DoorClockNone),
    ("refusal-record", Key::DoorClockRecord),
];

const STUDIO_QUOTE_KEY: [(&str, Key); 2] = [
    ("any", Key::StudioItemQuoteKeysAny),
    ("token", Key::StudioItemQuoteKeysToken),
];

const STUDIO_STEP: [(&str, Key); 4] = [
    ("anchor", Key::StudioStepAnchor),
    ("doc", Key::StudioStepDoc),
    ("mint", Key::StudioStepMint),
    ("publish", Key::StudioStepRegister),
];

const STUDIO_MODE: [(&str, Key); 3] = [
    ("desk", Key::StudioModeDesk),
    ("manual", Key::GuildPayManual),
    ("venue", Key::StudioModeVenue),
];

const STUDIO_TARGET: [(&str, Key); 2] = [
    ("book", Key::StudioTargetBook),
    ("venue", Key::PrecedentVenue),
];

const STUDIO_ROLE: [(&str, Key); 4] = [
    ("amountCap", Key::StudioFieldAmountCap),
    ("none", Key::StudioRoleNone),
    ("price", Key::StudioRolePrice),
    ("rateAt", Key::StudioRoleRateAt),
];

const COMPANY_STATE: [(&str, Key); 6] = [
    ("differs", Key::CompanyStateDiffers),
    ("executed", Key::CompanyStateExecuted),
    ("expired", Key::BoardExpiresPast),
    ("objected", Key::CompanyStateObjected),
    ("pending", Key::CompanyStatePending),
    ("unsent", Key::CompanyStateUnsent),
];

const COMPANY_ITEM: [(&str, Key); 1] = [
    ("engage-expires", Key::CompanyItemEngageExpires),
];

const DESK_CHECK: [(&str, Key); 6] = [
    ("anchor", Key::DeskCheckAnchor),
    ("bench", Key::RosterVerifyBench),
    ("clock", Key::RosterExpires),
    ("ledger", Key::TenureSourceLedger),
    ("note", Key::VerdictNote),
    ("pass", Key::RailPass),
];

const DESK_ZIKARON: [(&str, Key); 3] = [
    ("no-kits", Key::DeskZikaronNoKits),
    ("not-connected", Key::DeskZikaronNotConnected),
    ("pointer-stale", Key::ZikaronStale),
];

const DESK_SUBS_COUNTER: [(&str, Key); 4] = [
    ("mismatch", Key::DeskSubsCounterMismatch),
    ("mutual", Key::DeskSubsCounterMutual),
    ("one-sided", Key::DeskSubsCounterOneSided),
    ("unread", Key::DeskSubsCounterUnread),
];

const DESK_SUBS_SAID: [(&str, Key); 4] = [
    ("SERVICE", Key::DeskSubsSaidSERVICE),
    ("SERVICE_MISMATCH", Key::PanelSubMismatch),
    ("SERVICE_NONE", Key::DeskSubsSaidSERVICENONE),
    ("SERVICE_UNREAD", Key::DeskSubsSaidSERVICEUNREAD),
];

const SEAT: [(&str, Key); 4] = [
    ("guild", Key::IdSeatGrantee),
    ("judge", Key::IdSeatAuthor),
    ("not-ready-tip", Key::RailSeatNotReadyTip),
    ("verifier", Key::IdSeatVerifier),
];

const ROSTER_CHECK: [(&str, Key); 5] = [
    ("bench", Key::RosterCheckBench),
    ("chainId", Key::RosterCheckChainId),
    ("guild", Key::RosterCheckGuild),
    ("judges", Key::RosterCheckJudges),
    ("roundtrip", Key::RosterCheckRoundtrip),
];

const ROSTER_DIFF: [(&str, Key); 3] = [
    ("added", Key::RosterDiffAdded),
    ("changed", Key::RosterDiffChangedColon),
    ("removed", Key::RosterDiffRemoved),
];

const ROSTER_VERIFY: [(&str, Key); 9] = [
    ("bench", Key::RosterVerifyBench),
    ("card", Key::GuildCardTitle),
    ("covenant", Key::GuildTabTerms),
    ("error", Key::RosterVerifyError),
    ("guild", Key::RosterVerifyGuild),
    ("issued", Key::RosterVerifyIssued),
    ("judges", Key::IdSeatAuthor),
    ("ok", Key::RosterVerifyOk),
    ("trail", Key::RosterVerifyTrail),
];

const ROSTER_ROUTE: [(&str, Key); 2] = [
    ("calldata", Key::RosterRouteCalldata),
    ("eoa", Key::RosterRouteEoa),
];

const PAGE_TITLE: [(&str, Key); 2] = [
    ("guild", Key::IdSeatGrantee),
    ("review", Key::RailReview),
];

const STUCK_OFFER: [(&str, Key); 6] = [
    ("again", Key::StuckOfferAgain),
    ("not-above", Key::StuckOfferNotAbove),
    ("price-unread", Key::StuckOfferPriceUnread),
    ("resend", Key::StuckOfferResend),
    ("spent", Key::StuckOfferSpent),
    ("void", Key::StuckOfferVoid),
];

const EXIT_UNREAD: [(&str, Key); 7] = [
    ("disagreed", Key::ExitUnreadDisagreed),
    ("limited", Key::ExitUnreadLimited),
    ("scan-refused", Key::ExitUnreadRefused),
    ("unreachable", Key::ExitUnreadUnreachable),
    ("unset", Key::ExitUnreadUnset),
    ("no-label", Key::ExitUnreadNoLabel),
    ("no-basis", Key::ExitUnreadNoBasis),
];

const TOKEN_DECIMALS: [(&str, Key); 10] = [
    ("chain", Key::SettingsTokensDecimalsChain),
    ("factory", Key::SettingsTokensDecimalsFactory),
    ("manual", Key::SettingsTokensDecimalsManual),
    ("pending", Key::SettingsTokensDecimalsPending),
    ("pending.said", Key::SettingsTokensDecimalsPendingSaid),
    ("save", Key::ReadNetSave),
    ("single", Key::ChainAtSingle),
    ("typed", Key::SettingsTokensDecimalsTyped),
    ("typed.ask", Key::SettingsTokensDecimalsTypedAsk),
    ("typed.hint", Key::SettingsTokensDecimalsTypedHint),
];

const TOKEN_USED: [(&str, Key); 1] = [
    ("quotes", Key::StudioVenuesQuotes),
];

const QUALITY_CARRIED: [(&str, Key); 4] = [
    ("carried-case", Key::QualityCarriedCarriedCase),
    ("carried-seat", Key::QualityCarriedCarriedSeat),
    ("carried-type", Key::QualityCarriedCarriedType),
    ("carried-unread", Key::QualityCarriedCarriedUnread),
];

const QUALITY_COL: [(&str, Key); 10] = [
    ("anchor-age", Key::QualityColAnchorAge),
    ("audit-label", Key::NavLogView),
    ("lapses", Key::QualityColLapses),
    ("overdue", Key::QualityColOverdue),
    ("resign-before-dispute", Key::QualityColResignBeforeDispute),
    ("resign-in-dispute", Key::QualityColResignInDispute),
    ("resign-refused-draw", Key::ResignVenueFormRefuseDraw),
    ("resign-refused-order", Key::QualityColResignRefusedOrder),
    ("resign-unread", Key::QualityColResignUnread),
    ("seats", Key::QualityColSeats),
];

const ROTATE_SAYS: [(&str, Key); 3] = [
    ("guild", Key::SettingsRotateSaysGuild),
    ("judge", Key::SettingsRotateSaysJudge),
    ("verifier", Key::SettingsRotateSaysVerifier),
];

const SEAT_STATE: [(&str, Key); 6] = [
    ("closed", Key::GuildColSettled),
    ("disputed", Key::ResignVenueFormInDispute),
    ("lapsed", Key::BoardExpiresPast),
    ("resigned", Key::ResignSent),
    ("ruled", Key::VerdictRuled),
    ("seated", Key::SeatStateSeated),
];

const COMPLAINTS_STATE: [(&str, Key); 3] = [
    ("dismiss", Key::ComplaintsStateDismiss),
    ("remove", Key::RosterDiffRemoved),
    ("warn", Key::ComplaintsStateWarn),
];

const PAIR: [(&str, Key); 16] = [
    ("PAIRED", Key::PairPAIRED),
    ("REFUSAL_PAIRED", Key::PairREFUSALPAIRED),
    ("NOTE_INVALID", Key::PairNOTEINVALID),
    ("PASS_INVALID", Key::PairPASSINVALID),
    ("REPORT_INVALID", Key::PairREPORTINVALID),
    ("REFUSAL_INVALID", Key::PairREFUSALINVALID),
    ("REPORT_NOTE_MISMATCH", Key::PairREPORTNOTEMISMATCH),
    ("REPORT_VERIFIER_UNRESOLVED", Key::PairREPORTVERIFIERUNRESOLVED),
    ("REPORT_VERIFIER_MISMATCH", Key::PairREPORTVERIFIERMISMATCH),
    ("REPORT_PROTOCOL_MISMATCH", Key::PairREPORTPROTOCOLMISMATCH),
    ("REFUSAL_NOTE_MISMATCH", Key::PairREFUSALNOTEMISMATCH),
    ("REFUSAL_PASS_MISMATCH", Key::PairREFUSALPASSMISMATCH),
    ("REFUSAL_VERIFIER_UNRESOLVED", Key::PairREFUSALVERIFIERUNRESOLVED),
    ("REFUSAL_VERIFIER_MISMATCH", Key::PairREFUSALVERIFIERMISMATCH),
    (crate::dispatching::NOTE_NOT_HERE, Key::PairNoteNotHere),
    (crate::dispatching::PASS_NOT_HERE, Key::PairPassNotHere),
];

const CHECK_TOKEN: [(&str, Key); 21] = [
    ("BAD_NOTE", Key::CheckTokenBADNOTE),
    ("BAD_PASS", Key::CheckTokenBADPASS),
    ("BENCH_UNRESOLVED", Key::CheckTokenBENCHUNRESOLVED),
    ("BROKEN_LEDGER", Key::CheckTokenBROKENLEDGER),
    ("DISPATCH_DISPUTED", Key::CheckTokenDISPATCHDISPUTED),
    ("LEDGER_INVALID", Key::CheckTokenLEDGERINVALID),
    ("LEDGER_UNREAD", Key::CheckTokenLEDGERUNREAD),
    ("NOTE_EXPIRED", Key::CheckTokenNOTEEXPIRED),
    ("NOT_DISPATCHED", Key::CheckTokenNOTDISPATCHED),
    ("NOT_IN_LINEAGE", Key::CheckTokenNOTINLINEAGE),
    ("NOT_ON_BENCH", Key::CheckTokenNOTONBENCH),
    ("NOT_YET", Key::CheckTokenNOTYET),
    ("NO_BENCH", Key::CheckTokenNOBENCH),
    ("NO_CLOCK", Key::CheckTokenNOCLOCK),
    ("NO_LEDGER", Key::CheckTokenNOLEDGER),
    ("NO_NOTE", Key::CheckTokenNONOTE),
    ("NO_PASS", Key::CheckTokenNOPASS),
    ("PASS_EXPIRED", Key::CheckTokenPASSEXPIRED),
    ("PASS_NOTE_MISMATCH", Key::CheckTokenPASSNOTEMISMATCH),
    ("PASS_VERIFIER_MISMATCH", Key::CheckTokenPASSVERIFIERMISMATCH),
    ("VERIFIER_UNRESOLVED", Key::CheckTokenVERIFIERUNRESOLVED),
];

const CHECK_STATE: [(&str, Key); 4] = [
    ("FAIL", Key::U3CheckFail),
    ("PASS", Key::AuditPass),
    ("SKIPPED", Key::CheckStateSKIPPED),
    ("UNKNOWN", Key::BadgeUnknown),
];

const BOARD_LABEL: [(&str, Key); 6] = [
    ("BROKEN_CHAIN", Key::BoardLabelBROKENCHAIN),
    ("COMPLETE", Key::AuditStateComplete),
    ("GAPS", Key::U3CheckSomeMissing),
    ("UNPROVEN", Key::AuditStateUnavailable),
    ("unaudited", Key::BoardLabelUnaudited),
    ("auditing", Key::AuditRunning),
];

const TOAST_NEXT: [(&str, Key); 4] = [
    ("behind-chain", Key::ToastNextBehindChain),
    ("cases.chain-unread", Key::FaultNextNetwork),
    (crate::publish::SINGLE_SOURCE, Key::FaultNextSingleSource),
    ("chain-unreadable", Key::FaultNextNetwork),
];

const STORE_CODE: [(&str, Key); 9] = [
    ("E_ABSENT", Key::StoreCodeEABSENT),
    ("E_BAD_NAME", Key::StoreCodeEBADNAME),
    ("E_CONFLICT", Key::StoreCodeECONFLICT),
    ("E_IO", Key::StoreCodeEIO),
    ("E_NOT_A_DIRECTORY", Key::StoreCodeENOTADIRECTORY),
    ("E_NOT_A_FILE", Key::StoreCodeENOTAFILE),
    ("E_TOO_LARGE", Key::StoreCodeETOOLARGE),
    ("E_UNACCOUNTED", Key::StoreCodeEUNACCOUNTED),
    ("E_UNREADABLE", Key::StoreCodeEUNREADABLE),
];

const PROXY_REFUSED: [(&str, Key); 2] = [
    ("credentials", Key::SettingsProxyRefusedCredentials),
    ("shape", Key::SettingsProxyRefusedShape),
];

const LOCAL_SEAL: [(&str, Key); 6] = [
    ("newer-version", Key::LocalSealNewerVersion),
    ("not-sealed", Key::LocalSealNotSealed),
    ("other-kind", Key::LocalSealOtherKind),
    ("swapped", Key::LocalSealSwapped),
    ("truncated", Key::LocalSealTruncated),
    ("unopenable", Key::LocalSealUnopenable),
];

const SETTINGS_HOME: [(&str, Key); 9] = [
    ("about", Key::PageAbout),
    ("appearance", Key::SetAppearance),
    ("company", Key::SettingsHomeCompany),
    ("data", Key::SetData),
    ("keys", Key::SetKeys),
    ("language", Key::SetLangTime),
    ("network", Key::SetChain),
    ("tokens", Key::SettingsHomeTokens),
    ("zikaron", Key::SettingsHomeZikaron),
];

const SAID: [(&str, Key); 152] = [
    (crate::deskcore::tools::SECTIONS[1], Key::ArchiveTitle),
    (crate::audit::BROKE, Key::AuditBroke),
    (crate::deskcore::BROKEN_BAR, Key::AuditBrokenBar),
    (crate::audit::ENTRY_FIX_BASIS, Key::AuditEntryFixBasis),
    (crate::audit::ENTRY_RESCAN, Key::AuditEntryRescan),
    (crate::audit::SAYS_CARRIED, Key::AuditMissingCarried),
    (crate::audit::SAYS_EXCLUDED, Key::AuditMissingExcluded),
    (crate::audit::SAYS_MALFORMED, Key::AuditMissingMalformed),
    (crate::publish::CAP_UNREAD, Key::CasesCapUnread),
    (crate::publish::CHAIN_UNREAD, Key::CasesChainUnread),
    (crate::publish::SINGLE_SOURCE, Key::CasesSingleSource),
    (crate::publish::CODE_MISMATCH, Key::CasesCodeMismatch),
    (crate::deskcore::cases::NO_LEDGER_HERE, Key::CasesNoLedger),
    (crate::deskcore::cases::NO_LEDGER_HERE_BODY, Key::CasesNoLedgerBody),
    (crate::deskcore::cases::NO_VENUES, Key::CasesNoVenues),
    (crate::deskcore::cases::NOT_PUBLISHED, Key::CasesNotPublished),
    (crate::publish::NOT_OURS_ROW, Key::CasesNotOurs),
    (crate::watch::R_NO_JUDGE_DOC, Key::CasesRebuildNoJudgeDoc),
    (crate::watch::R_NO_REGISTRY, Key::CasesRebuildNoRegistry),
    (crate::watch::R_UNREAD, Key::CasesRebuildUnread),
    (crate::deskcore::settings::WHERE_ROWS[0], Key::CommonDirPath),
    (crate::dispatching::SAYS_NONE, Key::DispatchBenchNone),
    (crate::dispatching::SAYS_NO_CASE, Key::DispatchBenchNoCase),
    (crate::dispatching::SAYS_VERSIONS_UNREAD, Key::DispatchBenchVersionsUnread),
    (crate::dispatching::SAYS_NOT_HIT, Key::DispatchBenchNotHit),
    (crate::dispatching::SAYS_OWN, Key::DispatchBenchOwn),
    (crate::dispatching::SAYS_POINTER, Key::DispatchBenchPointer),
    (crate::endpoints::NO_CHAIN, Key::EndpointsNoChain),
    (crate::endpoints::OTHER_CHAIN, Key::EndpointsOtherChain),
    (crate::endpoints::NO_SECTION, Key::EndpointsNone),
    (crate::endpoints::BAD_SHAPE, Key::EndpointsShape),
    (crate::deskcore::seats::NOTE, Key::ExitNote),
    (crate::deskcore::RECHECK_FAILED, Key::ExitRecheckFailed),
    (crate::state::GREY_BEHIND_CHAIN, Key::GreyBehindChain),
    (crate::state::GREY_BROKEN_CHAIN, Key::GreyBrokenChain),
    (crate::state::GREY_NO_KEY, Key::GreyNoKey),
    (crate::state::GREY_NO_PEN, Key::BannerPenElsewhere),
    (crate::state::GREY_OTHER_WINDOW, Key::BannerPenOtherWindow),
    (crate::state::GREY_PENDING, Key::GreyPending),
    (crate::state::GREY_HANDED, Key::GreyHanded),
    (crate::state::GREY_PEN_LOOKING, Key::GreyPenLooking),
    (crate::state::GREY_PEN_UNREAD, Key::GreyPenUnread),
    (crate::state::GREY_RETIRED, Key::GreyRetired),
    (crate::ledger::REFUSED_KEY, Key::LedgerRefused),
    (crate::offers::SAYS_BY_HAND, Key::OffersByHand),
    (crate::offers::SAYS_CAP, Key::OffersCap),
    (crate::offers::SAYS_QUOTE_APART, Key::OffersQuoteApart),
    (crate::offers::SAYS_QUOTE_UNPROVEN, Key::OffersQuoteUnproven),
    (crate::offers::LITIGATION_READ, Key::OffersLitigationRead),
    (crate::offers::LITIGATION_UNREAD, Key::OffersLitigationUnread),
    (crate::offers::SAYS_NO_QUOTE, Key::OffersNoQuote),
    (crate::offers::SAYS_UNREAD, Key::OffersCovenantUnread),
    (crate::offers::SAYS_NOT_OFFER, Key::OffersNotOffer),
    (crate::offers::SAYS_SEND_NOW, Key::OffersSendNow),
    (crate::offers::SAYS_VENUE_SIDE, Key::OffersVenueSide),
    (crate::deskcore::ABSENT_BODY, Key::PageNotThisSeat),
    (crate::actions::READY_DIR, Key::ReadyDir),
    (crate::actions::READY_KEY, Key::ReadyKey),
    (crate::actions::READY_PAYOUT, Key::ReadyPayout),
    (crate::seat_desk::MISS_AMANAH, Key::ResignMissAmanah),
    (crate::seat_desk::MISS_CATEGORY, Key::ResignMissCategory),
    (crate::seat_desk::MISS_CLAUSE, Key::ResignMissClause),
    (crate::seat_desk::MISS_CLAUSE_CHARSET, Key::SkeletonCellCharset),
    (crate::seat_desk::MISS_STATEMENT, Key::ResignMissStatement),
    (crate::seat_desk::MISS_SUBJECT, Key::ResignMissSubject),
    (crate::seat_desk::MISS_VENUE_FORM, Key::ResignMissVenueForm),
    (crate::resolve::SAYS_ACCEPT, Key::ResolveAccept),
    (crate::resolve::SAYS_NO_CHAIN, Key::ResolveNoChain),
    (crate::resolve::SAYS_NO_HIT, Key::ResolveNoHit),
    (crate::resolve::SAYS_GUILD_COPY, Key::RefusalGuildCopyNotOffered),
    (crate::resolve::SAYS_NOT_OFFERED, Key::ResolveNotOffered),
    (crate::resolve::SAYS_COPY_BEHIND, Key::VersionCopyBehind),
    (crate::resolve::SAYS_NO_SHARE, Key::ResolveNoShare),
    (crate::resolve::SAYS_QUOTE, Key::ResolveQuote),
    (crate::deskcore::tools::GUILD_SECTIONS[1], Key::SeatreportTitle),
    (crate::deskcore::settings::ADD_PATHS[3], Key::SettingsAddDerive),
    (crate::deskcore::settings::ADD_PATHS[1], Key::FirstImport),
    (crate::deskcore::settings::ADD_PATHS[0], Key::FirstNew),
    (crate::deskcore::settings::ADD_PATHS[2], Key::GateRecoverFromFile),
    (crate::deskcore::settings::ROTATE_KEY, Key::SettingsRotate),
    (crate::deskcore::seats::BATCH, Key::StampBatch),
    (crate::amanah::BLOCK_ACTIONS, Key::StudioActions),
    (crate::amanah::CROSS_ENTRY, Key::StudioCrossEntry),
    (crate::amanah::CROSS_ACCEPT, Key::StudioCrossAccept),
    (crate::amanah::CROSS_NO_DOC, Key::StudioCrossNoDoc),
    (crate::amanah::CROSS_NO_VERSION, Key::StudioCrossNoVersion),
    (crate::amanah::CROSS_GUILD_TRACK, Key::StudioCrossGuildTrack),
    (crate::amanah::CROSS_DOC_UNREAD, Key::StudioCrossDocUnread),
    (crate::amanah::STALE_CARD, Key::StudioDocStaleCard),
    (crate::amanah::STALE_KEYS, Key::StudioDocStaleKeys),
    (crate::ledger::LINEAGE_UNREAD, Key::CasesLineageUnread),
    (crate::amanah::DRAFT_UNREADABLE, Key::StudioDraftUnreadable),
    (crate::amanah::DRAFT_UNREAD, Key::StudioDraftUnread),
    (crate::amanah::ERR_AT, Key::StudioErrAt),
    (crate::amanah::ERR_CHARSET, Key::StudioErrCharset),
    (crate::amanah::ERR_FUNCTION, Key::StudioErrFunction),
    (crate::amanah::ERR_INPUTS, Key::StudioErrInputs),
    (crate::amanah::ERR_ROLE, Key::StudioErrRole),
    (crate::amanah::ERR_ROLE_TWICE, Key::StudioErrRoleTwice),
    (crate::amanah::ERR_ROLE_TYPE, Key::StudioErrRoleType),
    (crate::amanah::ERR_TARGET, Key::StudioErrTarget),
    (crate::amanah::BLOCK_SUBMITTERS, Key::StudioSubmitters),
    (crate::amanah::ERR_SUBMITTER, Key::StudioSubmittersShape),
    (crate::amanah::BLOCK_VIEWS, Key::StudioViews),
    (crate::amanah::BLOCK_LEDGER, Key::NavLogView),
    (crate::amanah::ERR_NOT_ROOTED, Key::StudioNotRooted),
    (crate::clock::UNITS[0].0, Key::SpanDays),
    (crate::clock::UNITS[1].0, Key::TimeUnitHour),
    (crate::clock::UNITS[2].0, Key::MinutesN),
    (crate::clock::UNITS[3].0, Key::TimeUnitSecond),
    (crate::deskcore::tools::SECTIONS[0], Key::IdSeatVerifier),
    (crate::deskcore::tools::SECTIONS[crate::deskcore::tools::REFERRAL_AT], Key::ToolsReferral),
    (crate::deskcore::tools::GUILD_SECTIONS[crate::deskcore::tools::DUES_AT], Key::ToolsDues),
    (crate::deskcore::tools::SECTIONS[crate::deskcore::tools::BOOK_AT], Key::NavAddrbook),
    (crate::verdict::CHECKS[3], Key::VerdictCheckAmanah),
    (crate::verdict::CHECKS[0], Key::VerdictCheckCited),
    (crate::verdict::CHECKS[1], Key::VerdictCheckResolved),
    (crate::verdict::CHECKS[2], Key::VerdictCheckRung),
    (crate::verdict::CHECKS[7], Key::VerdictCheckSentences),
    (crate::verdict::CHECKS[4], Key::VerdictCheckSigners),
    (crate::verdict::CHECKS[5], Key::VerdictCheckSubject),
    (crate::verdict::CHECKS[6], Key::VerdictCheckTable),
    (crate::verdict::CHECKS[8], Key::VerdictCheckGoverning),
    (crate::publish::COMMITTED_DISAGREED, Key::VerdictCommittedDisagreed),
    (crate::publish::COMMITTED_FROM_PAST_HEAD, Key::VerdictCommittedFromPastHead),
    (crate::publish::COMMITTED_HEAD, Key::VerdictCommittedHead),
    (crate::publish::COMMITTED_NO_SEAT, Key::VerdictCommittedNoSeat),
    (crate::publish::COMMITTED_NOT_OURS, Key::VerdictCommittedNotOurs),
    (crate::publish::COMMITTED_SHAPE, Key::VerdictCommittedShape),
    (crate::publish::COMMITTED_UNAVAILABLE, Key::VerdictCommittedUnavailable),
    (crate::verdict::PACK_FILE_DIFFERS, Key::VerdictPackFileDiffers),
    (crate::verdict::PACK_HASH_DIFFERS, Key::VerdictPackHashDiffers),
    (crate::verdict::PACK_NAME_MALFORMED, Key::VerdictPackNameMalformed),
    (crate::verdict::PACK_NOT_CANONICAL, Key::VerdictPackNotCanonical),
    (crate::verdict::PACK_OK, Key::VerdictPackOk),
    (crate::verdict::PACK_STAGES[0], Key::VerdictPackStageDigest),
    (crate::verdict::PACK_STAGES[2], Key::VerdictPackStageFiles),
    (crate::verdict::PACK_STAGES[1], Key::VerdictPackStageOnchain),
    (crate::verdict::PACK_STAGES[3], Key::VerdictPackStageUnpack),
    (crate::verdict::PACK_UNREADABLE, Key::VerdictPackUnreadable),
    (crate::verdict::PACK_UNREGISTERED, Key::VerdictPackUnregistered),
    (crate::verdict::SAYS_FINAL, Key::VerdictRefusedFinal),
    (crate::verdict::SAYS_NOT_LANDED, Key::VerdictRefusedNotLanded),
    (crate::verdict::SAYS_VALUE_RULE, Key::VerdictRefusedValueRule),
    (crate::wallet::SEEN_UNWRITTEN, Key::WalletSeenUnwritten),
    (crate::zikaron::SAYS_AT, Key::ZikaronAt),
    (crate::zikaron::SAYS_NO_KITS, Key::ZikaronNoKits),
    (crate::zikaron::SAYS_NONE, Key::ZikaronNone),
    (crate::zikaron::SAYS_STALE, Key::ZikaronStale),
    (crate::amanah::BLOCK_QUOTES, Key::StudioVenuesQuotes),
    (crate::amanah::ERR_QUOTE_BYTES, Key::StudioQuoteBytesBad),
    (crate::amanah::ERR_QUOTE_CLOCK, Key::StudioQuoteClockUnset),
];

pub const FAMILIES: [(&str, &[(&str, Key)], fn(&str) -> Option<Key>); 52] = [
    ("refusal.", &REFUSAL, Key::of_refusal),
    ("chain.name.", &CHAIN_NAME, Key::of_chain_name),
    ("duty.item:", &DUTY_ITEM, Key::of_duty_item),
    ("duty.act:", &DUTY_ACT, Key::of_duty_act),
    ("duty.src:", &DUTY_SRC, Key::of_duty_src),
    ("duty.not-here:", &DUTY_NOT_HERE, Key::of_duty_not_here),
    ("dispatch.go:", &DISPATCH_GO, Key::of_dispatch_go),
    ("dispatch.step:", &DISPATCH_STEP, Key::of_dispatch_step),
    ("tenure.state:", &TENURE_STATE, Key::of_tenure_state),
    ("ledger.kind:", &LEDGER_KIND, Key::of_ledger_kind),
    ("panel.sub:", &PANEL_SUB, Key::of_panel_sub),
    ("panel.kind:", &PANEL_KIND, Key::of_panel_kind),
    ("door.why:", &DOOR_WHY, Key::of_door_why),
    ("door.judge.from:", &DOOR_JUDGE_FROM, Key::of_door_judge_from),
    ("door.check:", &DOOR_CHECK, Key::of_door_check),
    ("door.missing:", &DOOR_MISSING, Key::of_door_missing),
    ("door.clock:", &DOOR_CLOCK, Key::of_door_clock),
    ("studio.item.quote-keys:", &STUDIO_QUOTE_KEY, Key::of_studio_quote_key),
    ("studio.step:", &STUDIO_STEP, Key::of_studio_step),
    ("studio.mode:", &STUDIO_MODE, Key::of_studio_mode),
    ("studio.target:", &STUDIO_TARGET, Key::of_studio_target),
    ("studio.role:", &STUDIO_ROLE, Key::of_studio_role),
    ("company.state.", &COMPANY_STATE, Key::of_company_state),
    ("company.item.", &COMPANY_ITEM, Key::of_company_item),
    ("desk.check:", &DESK_CHECK, Key::of_desk_check),
    ("desk.zikaron:", &DESK_ZIKARON, Key::of_desk_zikaron),
    ("desk.subs.counter:", &DESK_SUBS_COUNTER, Key::of_desk_subs_counter),
    ("desk.subs.said:", &DESK_SUBS_SAID, Key::of_desk_subs_said),
    ("rail.seat.", &SEAT, Key::of_seat),
    ("roster.check:", &ROSTER_CHECK, Key::of_roster_check),
    ("roster.diff:", &ROSTER_DIFF, Key::of_roster_diff),
    ("roster.verify:", &ROSTER_VERIFY, Key::of_roster_verify),
    ("roster.route:", &ROSTER_ROUTE, Key::of_roster_route),
    ("page.title:", &PAGE_TITLE, Key::of_page_title),
    ("stuck.offer:", &STUCK_OFFER, Key::of_stuck_offer),
    ("exit.unread.", &EXIT_UNREAD, Key::of_exit_unread),
    ("settings.tokens.decimals.", &TOKEN_DECIMALS, Key::of_token_decimals),
    ("settings.tokens.used.", &TOKEN_USED, Key::of_token_used),
    ("quality.carried:", &QUALITY_CARRIED, Key::of_quality_carried),
    ("quality.col:", &QUALITY_COL, Key::of_quality_col),
    ("settings.rotate.says:", &ROTATE_SAYS, Key::of_rotate_says),
    ("seat.state:", &SEAT_STATE, Key::of_seat_state),
    ("complaints.state:", &COMPLAINTS_STATE, Key::of_complaints_state),
    ("check.token:", &CHECK_TOKEN, Key::of_check_token),
    ("check.state:", &CHECK_STATE, Key::of_check_state),
    ("board.label:", &BOARD_LABEL, Key::of_board_label),
    ("toast.next.", &TOAST_NEXT, Key::of_toast_next),
    ("store-code.", &STORE_CODE, Key::of_store_code),
    ("settings.proxy.refused.", &PROXY_REFUSED, Key::of_proxy_refused),
    ("local-seal.", &LOCAL_SEAL, Key::of_local_seal),
    ("settings.home.", &SETTINGS_HOME, Key::of_settings_home),
    ("<said>", &SAID, Key::of_said),
];

fn names() -> &'static [String] {
    static NAMES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| Key::ALL.iter().map(|k| format!("{k:?}")).collect())
}


#[cfg(test)]
mod name_table_tests {
    use super::*;

    #[test]
    fn the_two_language_table_is_whole_and_has_no_twins() {
        let t = trouble_by_leg();
        assert!(t.is_clear(), "{:?}", t.all());
    }

    #[test]
    fn every_name_the_laws_give_has_its_sentence_and_no_retired_one_does() {
        use galeed::audit::{LABEL_BROKEN_CHAIN, LABEL_COMPLETE, LABEL_GAPS, LABEL_UNPROVEN};
        for l in [LABEL_BROKEN_CHAIN, LABEL_UNPROVEN, LABEL_GAPS, LABEL_COMPLETE] {
            assert!(Key::of_board_label(l).is_some(), "{l} 无句");
        }
        assert!(Key::of_board_label("UNAVAILABLE").is_none(), "退役的标签不留");
        use galeed_papers::door::Tok;
        let tokens = [
            "BAD_NOTE", "BAD_PASS", Tok::NoNote.name(), Tok::NoPass.name(), Tok::PassNoteMismatch.name(), Tok::PassVerifierMismatch.name(),
            Tok::NoClock.name(), Tok::NotYet.name(), Tok::PassExpired.name(), Tok::NoteExpired.name(), Tok::NoLedger.name(),
            Tok::LedgerInvalid.name(), Tok::NotInLineage.name(), Tok::BrokenLedger.name(), Tok::LedgerUnread.name(),
            Tok::NotDispatched.name(), Tok::DispatchDisputed.name(), Tok::NoBench.name(), Tok::BenchUnresolved.name(), Tok::NotOnBench.name(), Tok::VerifierUnresolved.name(),
        ];
        for t in tokens {
            assert!(Key::of_check_token(t).is_some(), "{t} 无句");
        }
        assert!(Key::of_check_token("UNANCHORED").is_none(), "退役的门检名不留");
    }

    #[test]
    fn every_kind_the_ledger_knows_has_its_sentence_and_no_other() {
        let mut known: Vec<&str> = crate::ledger::kinds().to_vec();
        let mut listed: Vec<&str> = LEDGER_KIND.iter().map(|(n, _)| *n).collect();
        known.sort_unstable();
        listed.sort_unstable();
        assert_eq!(listed, known);
        assert_eq!(Key::of_ledger_kind(galeed::body::MIGRATION), Some(Key::KindMigration));
    }
}

fn cjk(c: char) -> bool {
    matches!(c, '\u{3000}'..='\u{303f}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}')
}

pub fn fill_named(k: Key, args: &[&str], names: &[usize]) -> String {
    fill_named_in(crate::lang::t(k), args, names)
}

fn fill_named_in(tpl: &str, args: &[&str], names: &[usize]) -> String {
    let mut out = String::with_capacity(tpl.len() + 16);
    let mut rest = tpl;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find('}').and_then(|j| after[..j].parse::<usize>().ok().map(|n| (j, n))) {
            Some((j, n)) if n < args.len() => {
                let arg = args[n];
                let named = names.contains(&n);
                if named && arg.chars().next().is_some_and(cjk) && out.ends_with(' ') && out[..out.len() - 1].chars().last().is_some_and(cjk) {
                    out.pop();
                }
                out.push_str(arg);
                rest = &after[j + 1..];
                if named && arg.chars().last().is_some_and(cjk) && rest.starts_with(' ') && rest[1..].chars().next().is_some_and(cjk) {
                    rest = &rest[1..];
                }
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn fill_chain(k: Key, name: &str) -> String {
    fill_named(k, &[name], &[0])
}

#[cfg(test)]
mod fill_named_tests {
    use super::*;

    #[test]
    fn a_chinese_chain_name_takes_no_space_beside_chinese_words_and_a_western_one_keeps_it() {
        let (zh, en) = crate::lang::both(Key::WdTxs);
        assert_eq!(fill_named_in(zh, &["以太坊主网", "OP Mainnet"], &[0, 1]), "以太坊主网上一笔;OP Mainnet 上还需再发两笔(证明、领取)", "victim: one reading the bridge sheet with a stray space after the chain's Chinese name");
        assert_eq!(fill_named_in(zh, &["OP Mainnet", "以太坊主网"], &[0, 1]), "OP Mainnet 上一笔;以太坊主网上还需再发两笔(证明、领取)");
        assert_eq!(fill_named_in(en, &["以太坊主网", "OP Mainnet"], &[0, 1]), "One on 以太坊主网; two more on OP Mainnet (prove, then claim)", "an English sentence keeps its spaces");
        let (zh, _) = crate::lang::both(Key::BridgeLineHead);
        assert_eq!(fill_named_in(zh, &["0.1 ETH", "以太坊主网"], &[1]), "存入 0.1 ETH 到以太坊主网", "only the name loses its space; the amount keeps its own");
        assert_eq!(fill_named_in("把 {0} 加到 {1}", &["场所甲", "以太坊主网"], &[1]), "把 场所甲 加到以太坊主网", "an argument that is no chain name is filled as given");
    }
}
