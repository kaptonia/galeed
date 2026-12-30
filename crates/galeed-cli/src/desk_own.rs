use crate::cmd::{self, Opts};
use crate::codes::Reason;
use crate::names as n;
use galeed::json::Value;
use std::ffi::OsString;

pub const STRIPPED: [&str; 7] = [n::O_DATA, n::O_LEDGER, n::O_ROOT, n::O_KEY, n::O_VAULT, n::O_AS, n::O_HOME];

pub const ON_DESKTOP: [&str; 8] = [n::VAULT_BACKUP, n::KEY_EXPORT, n::KEY_DELETE, n::A_VAULT_RESEAL, n::A_VAULT_RESET, n::A_KEY_WORDS, n::A_KEY_PRIMARY, n::VAULT_STATUS];

pub const HELD: [&str; 2] = [n::O_DATA, n::O_LEDGER];

pub fn takes_held(single: &[&str]) -> bool {
    single.iter().any(|f| HELD.contains(f)) || (single.contains(&n::O_KEY) && single.contains(&n::O_VAULT) && single.contains(&n::O_AS))
}

pub fn home_flags(verb: &str) -> Option<Vec<&'static str>> {
    if crate::verbs_own::BY_HAND.contains(&verb) {
        return None;
    }
    let (spec, _) = crate::rows_own::row(verb)?;
    if let Some(flags) = crate::app_own::family_row(verb) {
        return Some(flags);
    }
    let (single, multi) = spec.accepts();
    if !takes_held(&single) {
        return None;
    }
    Some(single.into_iter().chain(multi).filter(|f| !STRIPPED.contains(f)).collect())
}


pub const READS: [&str; 11] = [n::A_MSG_STATUS, n::A_ADDRBOOK_LIST, n::V_AMANAH_RESOLVE, n::ZK_FIND_VERB, n::ZK_KITS_VERB, n::A_PAYOUT_READ, n::R_DUES_VERB, n::V_REFERRAL_LIST, n::V_PAYOUT_CASES, n::V_PAYOUT_VERIFY, n::V_DUES_LIST];

pub fn writes_home(verb: &str) -> bool {
    home_flags(verb).is_some() && !READS.contains(&verb)
}


pub fn home_verbs() -> Vec<(&'static str, Vec<&'static str>)> {
    crate::rows_own::ROWS.iter().chain(crate::app_own::ROWS).filter_map(|(v, _, _)| home_flags(v).map(|f| (*v, f))).collect()
}

pub fn run_in(verb: &str, args: &[(String, String)], filled: &[(&'static str, String)]) -> Value {
    let Some((spec, run)) = crate::rows_own::row(verb) else { return cmd::refused(Reason::Args, vec![]) };
    let (single, multi) = spec.accepts();
    let takes = |f: &str| single.contains(&f) || multi.contains(&f);
    let mut argv: Vec<OsString> = Vec::new();
    for (f, v) in filled.iter().filter(|(f, _)| takes(f)).map(|(f, v)| (f.to_string(), v.clone())).chain(args.iter().cloned()) {
        argv.push(OsString::from(format!("{}{f}", n::OPTION_PREFIX)));
        argv.push(OsString::from(v));
    }
    let got = Opts::parse(&argv, spec).and_then(|o| {
        if let Some(refusal) = crate::keysource::open_data(&o)? {
            return Ok(refusal);
        }
        if !(n::KEY_VERBS.contains(&verb) || n::VAULT_VERBS.contains(&verb)) {
            if let Some(refusal) = crate::keysource::gate_local(&o)? {
                return Ok(refusal);
            }
        }
        run(&o)
    });
    match got.and_then(|v| galeed::answer::stamp_reason(v).map_err(|_| cmd::Misuse::new(Reason::Args, crate::out::Subject::Program, crate::out::Said::Answer))) {
        Ok(v) => v,
        Err(m) => {
            let (first, said) = m.lines();
            cmd::refused(m.reason, vec![(n::K_DETAIL, cmd::s(&format!("{first} {said}")))])
        }
    }
}

pub fn held_by_the_desk(o: &Opts, keep: bool) -> Option<Value> {
    let given = o.get(n::O_DATA).or_else(|| o.get(n::O_LEDGER))?;
    let at = std::fs::canonicalize(cmd::path(given).ok()?).ok()?;
    crate::vault_own::port().hold_writer(&at, keep).err()
}


#[cfg(test)]
mod tests {
    #[test]
    fn every_door_row_of_the_family_is_a_verb_and_flags_of_this_desk() {
        for (verb, flags) in galeed_glue::doorverbs::HOME {
            let row = crate::verbs::accepts(verb, false).unwrap_or_else(|| panic!("{verb} is no verb of this command line"));
            for (f, _) in flags.iter() {
                assert!(row.contains(f), "{verb} takes no --{f}");
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    File,
    Folder,
    Either,
    Out,
}

fn place_of(verb: &str, flag: &str) -> Option<Place> {
    use Place::*;
    if n::A_MSG_VERBS.contains(&verb) && matches!(flag, n::O_CHECK | n::O_TEXT) {
        return None;
    }
    let by_verb = match (flag, verb) {
        (n::O_AMANAH, n::V_AUDIT | n::V_VENUE_ACCEPT_AUTO | n::V_VENUE_COMMIT) => Some(File),
        (n::O_CASE, n::P_NOTE_SIGN) => Some(File),
        (n::O_CONTRACT, n::P_DOOR) => Some(File),
        (n::O_DECLARATION, n::A_SUCCESSION_ACCEDE) => Some(File),
        (n::O_ENTRY, n::V_REGISTRY_DOC | n::V_JUDGMENT_EXPORT) => Some(File),
        (n::O_NOTE, n::P_PASS_SIGN | n::P_REFUSAL_SIGN | n::P_REPORT_SIGN | n::P_DOOR) => Some(File),
        (n::O_STATEMENT, n::V_RESIGNATION | n::V_VENUE_RESIGN | n::V_JUDGE_SUCCEED) => Some(File),
        (n::O_VENUE, n::V_AMANAH | n::V_COVENANT_PUBLISH) => Some(File),
        (n::O_FROM, n::A_OPEN_SEALED) => Some(Either),
        (n::O_FROM, n::A_EV_ADD) => Some(Folder),
        (n::O_FILE, n::A_CASE_PACK) => Some(Folder),
        (n::O_FILE, n::A_LEDGER_RETRIEVE) => Some(Either),
        (n::O_FILE, n::A_SEAT_REPORT_SEND) => return None,
        (n::O_FILE, _) => Some(File),
        (n::O_KIT_DIR, n::A_PAPERS_REPORT_PACK) => Some(Folder),
        (n::O_DIR, n::A_ACCOUNT_RECEIVE | n::A_ADOPT) => Some(Folder),
        (n::O_DIR, n::A_ZIKARON_DIR) => Some(Out),
        (n::O_AMANAH | n::O_CASE | n::O_DECLARATION | n::O_ENTRY | n::O_NOTE | n::O_STATEMENT | n::O_VENUE | n::O_FROM, _) => return None,
        _ => None,
    };
    if by_verb.is_some() {
        return by_verb;
    }
    let claimed = crate::rows_own::row(verb).is_some_and(|(spec, _)| spec.dirs.contains(&flag));
    if crate::names::OUTPUT_OPTIONS.contains(&flag) || flag == n::O_DIR || claimed {
        return Some(Out);
    }
    match flag {
        n::O_BUNDLE | n::O_KITS => Some(Folder),
        n::O_AUDIT | n::O_BACKUP_PASSWORD_FILE | n::O_BASIS | n::O_BENCH | n::O_BODY | n::O_BUILD | n::O_CHECK | n::O_DOC | n::O_DRAFT | n::O_EVIDENCE | n::O_EXTRA | n::O_HANDOFF | n::O_KEYSTORE
        | n::O_KEYSTORE_PASSPHRASE_FILE | n::O_LOGS | n::O_MNEMONIC_FILE | n::O_NOTE_MD | n::O_PASS | n::O_PLACE | n::O_QUOTES | n::O_RECEIPT | n::O_RECIPIENT_FILE | n::O_REPLAY | n::O_REQUEST | n::O_REST_KEY_FILE | n::O_RULES | n::O_SCOPE
        | n::O_TEXT | n::O_TO_KEY_FILE | n::O_TRACK | n::O_VERDICT => Some(File),
        _ => None,
    }
}

pub fn as_written(verb: &str, flag: &str, given: &str) -> bool {
    (verb, flag) == (n::V_JUDGMENT_EXPORT, n::O_ENTRY) && crate::v3::named_by_id(given).is_some()
}

pub fn wants(verb: &str, flag: &str) -> Option<crate::out::Said> {
    ((verb, flag) == (n::V_JUDGMENT_EXPORT, n::O_ENTRY)).then_some(crate::out::Said::EntryOrFile)
}

pub fn kind(verb: &str, flag: &str) -> Option<galeed_glue::doorverbs::Flag> {
    use galeed_glue::doorverbs::Flag;
    if let Some(k) = galeed_glue::doorverbs::kind(verb, flag) {
        return Some(k);
    }
    home_flags(verb).filter(|f| f.contains(&flag))?;
    Some(match place_of(verb, flag) {
        Some(Place::File) => Flag::File,
        Some(Place::Folder | Place::Either) => Flag::Place,
        Some(Place::Out) => Flag::Out,
        None => Flag::Value,
    })
}
