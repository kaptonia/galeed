use crate::args::Args;
use crate::codes::{Door, Key, Reason};
use crate::names as n;
use crate::out::{self, s, Answer, Said};
use crate::verbs;
use galeed_glue::door::{Reply, Request};

pub fn ask(a: &Args) -> Answer {
    let home = whole_dir(&a.need(verbs::HOME_FLAG));
    a.meets(&verbs::homed_needs(a.verb()));
    if let Some(refused) = crate::deskport::through_desk(a) {
        return refused;
    }
    if a.verb() == n::V_ANNOTATION {
        if let Some(x) = a.one(n::O_SUBJECT).filter(|x| x.trim().is_empty()) {
            crate::v1::annotation_told(crate::v1::AnnotationRefused::SubjectShape);
            let token = crate::v1::AnnotationRefused::SubjectShape.code();
            return out::denied(Reason::Entry, vec![(Key::Token, s(token)), (Key::Detail, s(x.trim()))]);
        }
    }
    let req = Request { verb: a.verb().to_string(), home: home.display().to_string(), args: read_args(a) };
    let machine = match machine_of(&home) {
        Ok(m) => m,
        Err(_) => return absent(Door::NoMachine, Said::NoMachine),
    };
    let place = galeed_glue::door::place(&machine, &home);
    let mut door = match galeed_os::door::connect(&place) {
        Ok(d) => d,
        Err(e) => {
            return match e.kind() {
                std::io::ErrorKind::NotFound if writes_alone(&machine) => absent(Door::Alone, Said::DoorAlone),
                std::io::ErrorKind::NotFound => match crate::sealed::this_machines(&home, &machine) {
                    Err(t) if t.code == galeed_seal::Code::HomeOtherMachine => crate::sealed::refused(&t).telling(Said::DesktopReadOnly.text().to_string()),
                    Err(t) => crate::sealed::refused(&t),
                    Ok(()) => absent(Door::NotOpen, Said::DesktopLocked),
                },
                std::io::ErrorKind::InvalidInput => absent(Door::PathTooLong, Said::DoorPathLong),
                std::io::ErrorKind::PermissionDenied => absent(Door::NotYou, Said::DoorNotYou),
                _ => absent(Door::Broken, Said::DoorBroken),
            };
        }
    };
    let Ok(bytes) = req.to_bytes() else { out::misuse(Reason::Args, out::Subject::Program, Said::PastIntCeiling) };
    if galeed_glue::door::put(&mut door, &bytes).is_err() {
        return absent(Door::Broken, Said::DoorBroken);
    }
    match galeed_glue::door::take(&mut door).ok().and_then(|b| Reply::of_bytes(&b)) {
        Some(r) => answer_of(r, a.verb(), &home.display().to_string()),
        None => absent(Door::Broken, Said::DoorBroken),
    }
}

pub fn machine_of(home: &std::path::Path) -> Result<std::path::PathBuf, galeed_os::machine::Unread> {
    let at = std::fs::canonicalize(home).unwrap_or_else(|_| home.to_path_buf());
    match at.ancestors().find(|a| a.join(galeed_seal::writer::MACHINE_FILE).is_file()) {
        Some(m) => Ok(m.to_path_buf()),
        None => galeed_os::machine::here().map(|(m, _)| m),
    }
}

pub(crate) fn writes_alone(machine: &std::path::Path) -> bool {
    !matches!(galeed_seal::credential::find(machine), Err(t) if t.code == galeed_seal::Code::CredentialMissing)
}

pub fn on_desktop() -> Answer {
    out::denied(Reason::OnDesktop, vec![]).telling(Said::OnDesktop.text().to_string())
}

pub(crate) fn read_args(a: &Args) -> Vec<(String, String)> {
    use galeed_glue::doorverbs::Flag;
    let own = verbs::accepts(a.verb(), true).unwrap_or_default();
    let mut out = Vec::new();
    for flag in own.into_iter().filter(|f| *f != verbs::HOME_FLAG) {
        let kind = crate::desk_own::kind(a.verb(), flag).unwrap_or(Flag::Value);
        let family = galeed_glue::doorverbs::kind(a.verb(), flag).is_some();
        let values: Vec<String> = match (kind, family) {
            (Flag::File, true) if matches!((a.verb(), flag), (n::V_ANNOTATION, n::O_NOTE_MD) | (n::V_INIT, n::O_STATEMENT)) => vec![note_text(&a.need(flag))],
            (Flag::File, true) => vec![whole_file(&a.need(flag))],
            (Flag::Out, true) => vec![whole_place(&a.need(flag))],
            (Flag::Place, true) => a.one(flag).map(|p| whole_place(&p)).into_iter().collect(),
            (Flag::File, false) => a.many(flag).into_iter().map(|v| if crate::desk_own::as_written(a.verb(), flag, &v) { v } else { file_for(a.verb(), flag, &v) }).collect(),
            (Flag::Out | Flag::Place, false) => a.many(flag).into_iter().map(|v| whole_place(&v)).collect(),
            (Flag::Value, _) => a.many(flag),
        };
        out.extend(values.into_iter().map(|v| (flag.to_string(), v)));
    }
    out
}

fn whole_place(path: &str) -> String {
    match crate::cmd::path(std::ffi::OsStr::new(path)) {
        Ok(p) => std::path::absolute(&p).map_or_else(|_| path.to_string(), |w| w.display().to_string()),
        Err(m) => out::misuse(m.reason, m.subject, m.said),
    }
}

fn note_text(path: &str) -> String {
    match std::fs::read_to_string(whole_file(path)) {
        Ok(t) => t,
        Err(_) => out::misuse(Reason::Unreadable, out::typed(path), Said::Unreadable),
    }
}

fn whole_file(path: &str) -> String {
    match readable(path) {
        Some(p) => p,
        None => out::misuse(Reason::Unreadable, out::typed(path), Said::Unreadable),
    }
}

fn file_for(verb: &str, flag: &'static str, path: &str) -> String {
    match (readable(path), crate::desk_own::wants(verb, flag)) {
        (Some(p), _) => p,
        (None, Some(said)) => out::misuse(Reason::Unreadable, out::Subject::flag(flag), said),
        (None, None) => out::misuse(Reason::Unreadable, out::typed(path), Said::Unreadable),
    }
}

fn readable(path: &str) -> Option<String> {
    let given = crate::cmd::path(std::ffi::OsStr::new(path)).unwrap_or_else(|_| std::path::PathBuf::from(path));
    std::fs::canonicalize(given).ok().filter(|p| p.is_file() && std::fs::File::open(p).is_ok()).map(|p| p.display().to_string())
}

fn whole_dir(path: &str) -> std::path::PathBuf {
    let given = match crate::cmd::path(std::ffi::OsStr::new(path)) {
        Ok(p) => p,
        Err(m) => out::misuse(m.reason, m.subject, m.said),
    };
    match std::fs::canonicalize(given) {
        Ok(p) if p.is_dir() => p,
        _ => out::misuse(Reason::Unreadable, out::typed(path), Said::Unreadable),
    }
}

pub(crate) fn absent(why: Door, said: Said) -> Answer {
    out::unanswered(Reason::Desktop, vec![(Key::Detail, s(why.as_str()))]).telling(said.text().to_string())
}

pub fn answer_of(r: Reply, verb: &str, home: &str) -> Answer {
    let next = match &r {
        Reply::Refused { next: Some((zh, en)), .. } => Some(out::pick(zh.clone(), en.clone())),
        _ => None,
    };
    let a = reply_answer(r, verb, home);
    match next {
        Some(line) => a.told_after(line),
        None => a,
    }
}

fn reply_answer(r: Reply, verb: &str, home: &str) -> Answer {
    match r {
        Reply::Answer { body } => crate::cmd::answer(Ok(body)),
        Reply::Done { .. } | Reply::Unchecked { .. } | Reply::Judged { .. } => absent(Door::Broken, Said::DoorBroken),
        Reply::Wrote { entry_id, ledger, seq } => facts(vec![(crate::names::K_ENTRY_ID, s(&entry_id)), (crate::names::K_LEDGER, s(&ledger)), (crate::names::K_SEQ, galeed::json::Value::Int(seq))]),
        Reply::Anchored { tx, block } => verbs::anchored(&tx, Some(block)),
        Reply::Reverted { tx, status } => verbs::tx_failed(&tx, status),
        Reply::NotYet { tx, waited } => verbs::tx_not_yet(&tx, waited),
        Reply::Unheard { tx, detail } => verbs::tx_unheard(&tx, &detail),
        Reply::Voided { tx } => verbs::tx_void(&tx),
        Reply::Beside { reply, held, owed } => crate::sealedsend::beside(answer_of(*reply, verb, home), &held, &owed),
        Reply::OnChain { names, tx, block } => verbs::on_chain(&names, &tx, block),
        Reply::Kit { .. } => absent(Door::Broken, Said::DoorBroken),
        Reply::Queued { count } => verbs::queued(count),
        Reply::OnDesktop => on_desktop(),
        Reply::Refused { code, tail, network, zh, en, .. } if verb == "anchor" && !door_own(&code) => crate::sealedsend::send_refused(&code, &tail, network, out::pick(zh, en)),
        Reply::Refused { code, tail, network, own: Some(own), .. } => crate::named::of(own, &code, &tail, network, home),
        Reply::Refused { tail, zh, en, landing: Some(landing), .. } => out::denied(crate::codes_own::landing_reason(&landing), vec![(Key::Detail, s(&tail))]).telling(out::pick(zh, en)),
        Reply::Refused { code, tail, network, zh, en, .. } => refused_through(&code, &tail, network, out::pick(zh, en)),
        Reply::RuleRefused { rule, token, entry_id, names, zh, en } => verbs::rule_refused(rule, token.as_deref(), entry_id.as_deref(), names.as_deref()).telling(out::pick(zh, en)),
        Reply::Closed => absent(Door::Closed, Said::DesktopClosed),
    }
}

fn door_own(code: &str) -> bool {
    crate::codes_own::desk_reason(code).is_some_and(|(r, _)| matches!(r, Reason::DoorUnread | Reason::InFlight | Reason::OutcomeLost | Reason::Rekeying | Reason::NoHome | Reason::DeskLocked | Reason::Desktop))
}

fn refused_through(code: &str, tail: &str, network: bool, line: String) -> Answer {
    match crate::codes_own::desk_reason(code) {
        None | Some((Reason::Desktop, _)) => absent(Door::Broken, Said::DoorBroken),
        Some((r, token)) => {
            let token = token.unwrap_or(code);
            let mut members = Vec::new();
            if r.as_str() != token {
                members.push((Key::Token, s(token)));
            }
            members.push((Key::Detail, s(tail)));
            let a = if network || r.exit() == crate::codes::Exit::Unanswered { out::unanswered(r, members) } else { out::denied(r, members) };
            a.telling(line)
        }
    }
}

fn facts(members: Vec<(&str, galeed::json::Value)>) -> Answer {
    let mut m = members;
    m.push((crate::names::K_OK, galeed::json::Value::Bool(true)));
    crate::cmd::answer(Ok(crate::cmd::obj(m)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_carries_the_machines_mark_is_its_own_machine_folder() {
        let at = std::env::temp_dir().join(format!("gl-cli-machine-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&at);
        let own = at.join("own");
        std::fs::create_dir_all(own.join("ledger")).expect("folders");
        let mark = |d: &std::path::Path| galeed_glue::landing::land_bytes(&d.join(galeed_seal::writer::MACHINE_FILE), "0".repeat(32).as_bytes()).expect("a mark");
        mark(&at);
        let of = |p: &std::path::Path| machine_of(p).expect("a machine folder");
        let real = |p: &std::path::Path| std::fs::canonicalize(p).expect("there");
        assert_eq!(of(&own), real(&at), "the one above, as before");
        mark(&own);
        assert_eq!((of(&own), of(&own.join("ledger"))), (real(&own), real(&own)), "victim: one who opened the window on a folder of their own and whose command line looked elsewhere for the credential");
        let _ = std::fs::remove_dir_all(&at);
    }
}
