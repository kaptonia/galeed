use crate::action::{Action, Applied};
use galeed::json::Value;
use galeed_cli::cmd::{self, Misuse, Opts, Verb};
use galeed_cli::codes::Reason;
use galeed_cli::names as n;

pub const VERBS: [&str; 29] = [
    n::A_SELF_CHECK,
    n::A_HOME_MEASURE,
    n::A_SEAT_SWITCH,
    n::A_SEAT_OPEN,
    n::A_IDENTITY_SWITCH,
    n::A_KEY_LABEL,
    n::A_VAULT_RESEAL,
    n::A_VAULT_RESET,
    n::A_KEY_WORDS,
    n::A_KEY_PRIMARY,
    n::A_VAULT_BACKUP_PEEK,
    n::A_NETWORK_CHOOSE,
    n::A_HOME_CHANGE,
    n::A_HOME_MOVE,
    n::A_HOME_CAP,
    n::A_RECONCILE,
    n::A_CHAIN_READ,
    n::A_AUDIT_BASIS,
    n::A_AUDIT_EVERY,
    n::A_AUTO_ANCHOR,
    n::A_ANCHOR_ESTIMATE,
    n::A_ANCHOR_RESUME,
    n::A_ANCHOR_BUMP,
    n::A_QUEUE_ENTRY,
    n::A_ZONE_SET,
    n::A_TAIL_CHECK,
    n::A_TAKE_WRITER,
    n::A_CLI_PATH,
    n::A_PROXY_SET,
];

pub(crate) fn identity_named(given: &str) -> String {
    let Ok(reg) = crate::register::view() else { return given.to_string() };
    let named = |a: Option<crate::key::Address>| a.is_some_and(|a| a.hex().eq_ignore_ascii_case(given));
    reg.rows
        .iter()
        .find(|r| r.id.eq_ignore_ascii_case(given))
        .or_else(|| reg.rows.iter().find(|r| crate::roles::Role::ALL.into_iter().any(|s| named(r.address(s)) || named(r.current(s)))))
        .map_or_else(|| given.to_string(), |r| r.id.clone())
}

pub fn action_of(verb: &str, o: &Opts) -> Option<Result<Action, Misuse>> {
    VERBS.contains(&verb).then(|| read(verb, o))
}

fn seat_of(o: &Opts) -> Result<crate::roles::Role, Misuse> {
    let seat = cmd::text(o.req(n::O_SEAT)?)?;
    crate::roles::Role::ALL.into_iter().find(|r| r.as_str() == seat).ok_or_else(|| Misuse::flag(n::O_SEAT, galeed_cli::out::Said::NotSeat))
}

pub fn entered_first(verb: &str, o: &Opts) -> Option<Result<Action, Misuse>> {
    (verb == n::A_SEAT_OPEN).then(|| seat_of(o).map(|to| Action::SwitchRole { to }))
}

pub fn opened_unsigned(verb: &str, o: &Opts, shell: &crate::shell::Shell) -> Option<Value> {
    let seat = seat_of(o).ok().filter(|s| verb == n::A_SEAT_OPEN && *s != crate::roles::Role::Judge)?;
    let done = crate::register::now_row_listed().and_then(|now| {
        let addr = now.and_then(|(row, _)| row.address(seat)).ok_or_else(|| crate::fault::Fault::known(crate::fault::Known::NoIdentity, seat.as_str().to_string()))?;
        crate::desk_port::open_unsigned(&addr.hex())
    });
    Some(match done {
        Ok(()) => done_answer(verb, shell, "Opened"),
        Err(f) => answer_of(verb, shell, &Applied::Trouble(f)),
    })
}

fn read(verb: &str, o: &Opts) -> Result<Action, Misuse> {
    let text = |name: &'static str| -> Result<String, Misuse> { Ok(cmd::text(o.req(name)?)?.to_string()) };
    let pin = || -> Result<crate::secret::Secret, Misuse> { Ok(crate::secret::Secret::of("")) };
    let int = |name: &'static str| -> Result<u64, Misuse> { cmd::int(o.req(name)?) };
    Ok(match verb {
        n::A_SELF_CHECK => Action::SelfCheck,
        n::A_HOME_MEASURE => Action::Measure,
        n::A_SEAT_SWITCH => Action::SwitchRole { to: seat_of(o)? },
        n::A_SEAT_OPEN => Action::Genesis { statement: o.get(n::O_STATEMENT).map(|v| cmd::text(v).map(str::to_string)).transpose()?.unwrap_or_default() },
        n::A_IDENTITY_SWITCH => Action::SwitchIdentity { id: identity_named(&text(n::O_ID)?) },
        n::A_KEY_LABEL => Action::NameIdentity { id: text(n::O_ID)?, label: o.get(n::O_LABEL).map(|v| cmd::text(v).map(str::to_string)).transpose()?.unwrap_or_default() },
        n::A_VAULT_RESEAL => Action::Reseal { pin: pin()? },
        n::A_VAULT_RESET => Action::ResetEmptyKeybox,
        n::A_KEY_WORDS => Action::RevealWords { pin: pin()? },
        n::A_KEY_PRIMARY => Action::SetPrimary { id: text(n::O_ID)?, pin: pin()? },
        n::A_VAULT_BACKUP_PEEK => {
            let raw = cmd::secret_file(o.req(n::O_BACKUP_PASSWORD_FILE)?)?;
            Action::PeekBackup { path: text(n::O_FILE)?, password: crate::secret::Secret::of(&String::from_utf8_lossy(galeed::cryptox::file_secret(&raw))) }
        }
        n::A_NETWORK_CHOOSE => Action::ChooseNetwork { name: text(n::O_NAME)? },
        n::A_HOME_CHANGE => Action::ChangeHome { root: cmd::path(o.req(n::O_DIR)?)?.display().to_string() },
        n::A_HOME_MOVE => Action::MigrateHome { to: cmd::path(o.req(n::O_DIR)?)?.display().to_string() },
        n::A_HOME_CAP => Action::SetCap { bytes: int(n::O_BYTES)? },
        n::A_RECONCILE => Action::Reconcile,
        n::A_CHAIN_READ => Action::ReadChain,
        n::A_AUDIT_BASIS => Action::SetBasis { chain: text(n::O_CHAIN)?, registry: text(n::O_REGISTRY)?, from_block: text(n::O_START_BLOCK)? },
        n::A_AUDIT_EVERY => Action::SetAuditEvery { secs: int(n::O_SECS)? },
        n::A_AUTO_ANCHOR => Action::SetAutoAnchor { on: o.on(n::O_AUTO) },
        n::A_ANCHOR_ESTIMATE => Action::EstimateGas { count: 0 },
        n::A_ANCHOR_RESUME => Action::Resume,
        n::A_ANCHOR_BUMP => Action::BumpFee { tx: text(n::O_TX)?, cap: int(n::O_CAP)? },
        n::A_QUEUE_ENTRY => Action::QueueEntry { id: text(n::O_ENTRY)? },
        n::A_ZONE_SET => {
            let z = text(n::O_ZONE)?;
            Action::SetZone { zone: crate::when::Zone::parse(&z).ok_or_else(|| Misuse::flag(n::O_ZONE, galeed_cli::out::Said::OneOf))? }
        }
        n::A_TAIL_CHECK => Action::CheckTail,
        n::A_TAKE_WRITER => Action::TakeWriter,
        n::A_CLI_PATH => match o.get(n::O_OPEN) {
            Some(_) => Action::SetCliPath { on: o.on(n::O_OPEN) },
            None => Action::ReadCliPath,
        },
        n::A_PROXY_SET => Action::SetProxy { choice: text(n::O_WAY)? },
        _ => return Err(Misuse::new(Reason::Args, galeed_cli::out::Subject::Program, galeed_cli::out::Said::NotAVerb)),
    })
}

pub fn fill(shell: &crate::shell::Shell, a: Action) -> Action {
    match a {
        Action::EstimateGas { .. } => Action::EstimateGas { count: crate::onchain::batch_count_here(shell) },
        other => other,
    }
}

pub fn answer_of(verb: &str, shell: &crate::shell::Shell, got: &Applied) -> Value {
    match got {
        Applied::Trouble(f) => {
            let code = f.which().map_or_else(|| f.class().as_str(), |k| k.as_str());
            let (reason, token) = galeed_cli::codes_own::desk_reason(code).map_or((Reason::DeskRule, code), |(r, t)| (r, t.unwrap_or(code)));
            cmd::refused_by(reason, token, vec![(n::K_DETAIL, cmd::s(f.tail()))])
        }
        Applied::Refused(k) => cmd::refused_by(Reason::InFlight, crate::fault::Known::InFlight.as_str(), vec![(n::K_DETAIL, cmd::s(k.as_str()))]),
        other => done_answer(verb, shell, &name_of(other)),
    }
}

fn name_of(x: &impl std::fmt::Debug) -> String {
    let name = format!("{x:?}");
    name.split(|c: char| !c.is_alphanumeric()).next().unwrap_or_default().to_string()
}

fn done_answer(verb: &str, shell: &crate::shell::Shell, name: &str) -> Value {
    let mut m = vec![(n::K_OK, Value::Bool(true)), (n::K_APPLIED, cmd::s(name))];
    match verb {
        n::A_CLI_PATH => {
            use galeed_os::cli_path::State;
            let state = match &shell.cli_path {
                Some(State::On) => "on",
                Some(State::Off) => "off",
                Some(State::Taken(_)) => "taken",
                Some(State::Provided) => "provided",
                Some(State::Unsupported(_)) => "unsupported",
                None => "unread",
            };
            m.push((n::K_STATE, cmd::s(state)));
        }
        _ => {}
    }
    cmd::obj(m)
}

pub fn run(verb: &'static str, o: &Opts) -> Option<Verb> {
    if matches!(verb, n::A_VAULT_RESEAL | n::A_KEY_WORDS | n::A_KEY_PRIMARY) {
        return Some(Ok(galeed_cli::cmd::refused(galeed_cli::codes::Reason::OnDesktop, vec![])));
    }
    let a = match action_of(verb, o)? {
        Ok(a) => a,
        Err(m) => return Some(Err(m)),
    };
    let mut shell = crate::shell::Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
    crate::action::start(&mut shell);
    let faults = shell.faults.len();
    let landed = wait_out(&mut shell, &mut Vec::new());
    let before = shell.settings.role;
    let mut unsigned = None;
    if let Some(first) = entered_first(verb, o) {
        let first = match first {
            Ok(a) => a,
            Err(m) => return Some(Err(m)),
        };
        unsigned = opened_unsigned(verb, o, &shell);
        if unsigned.as_ref().is_some_and(refused) {
            return unsigned.map(|v| Ok(seated(v, &shell)));
        }
        let first = fill(&shell, first);
        let got = apply_waiting(&mut shell, first, Some(Started { landed: &landed, faults }));
        if !matches!(got, Taken::Said(Applied::Seated(_)) | Taken::Done(_)) {
            return Some(Ok(seated(answer_taken(verb, &shell, &got), &shell)));
        }
    }
    if let Some(answer) = unsigned {
        return Some(Ok(seated(answer, &shell)));
    }
    let a = fill(&shell, a);
    let got = apply_waiting(&mut shell, a, Some(Started { landed: &landed, faults }));
    let answer = answer_taken(verb, &shell, &got);
    if verb == n::A_SEAT_OPEN && refused(&answer) && shell.settings.role != before {
        let back = fill(&shell, Action::SwitchRole { to: before });
        let _ = apply_waiting(&mut shell, back, None);
    }
    Some(Ok(if verb == n::A_SEAT_OPEN { seated(answer, &shell) } else { answer }))
}

fn seated(answer: Value, shell: &crate::shell::Shell) -> Value {
    match answer {
        Value::Obj(mut m) => {
            m.push((n::K_SEAT.to_string(), cmd::s(shell.settings.role.as_str())));
            Value::Obj(m)
        }
        other => other,
    }
}

pub fn refused(answer: &Value) -> bool {
    matches!(answer.get(n::K_OK), Some(Value::Bool(false)))
}

#[derive(Debug)]
pub enum Taken {
    Said(Applied),
    Done(String),
    Failed(crate::fault::Fault),
}

pub fn taken(shell: &mut crate::shell::Shell, kind: crate::task::Kind, landed: &[crate::task::Outcome]) -> Option<Taken> {
    let said = if crate::landing::goes_back(kind, crate::landing::Back::Vault) {
        shell.vault_said.take()
    } else if crate::landing::goes_back(kind, crate::landing::Back::Gate) {
        shell.gate_said.take()
    } else {
        shell.said.remove(&kind)
    };
    let own = landed.iter().rev().find(|o| o.kind == kind && !o.stale);
    if let Some(f) = own.and_then(|o| o.result.as_ref().ok()).and_then(failed_within) {
        return Some(Taken::Failed(f));
    }
    if let Some(s) = said {
        return Some(Taken::Said(s));
    }
    Some(match &own?.result {
        Ok(done) => Taken::Done(name_of(done)),
        Err(f) => Taken::Failed(f.clone()),
    })
}

fn failed_within(done: &crate::task::Done) -> Option<crate::fault::Fault> {
    use crate::task::Done;
    match done {
        Done::TailChecked { checked } => checked.iter().find_map(|(_, r)| r.as_ref().err().cloned()),
        Done::Anchored { voided: true, tx, .. } => Some(crate::fault::Fault::known(crate::fault::Known::BatchVoided, tx.clone())),
        Done::Anchored { tx, state, .. } if crate::action::receipt_failed(state) => Some(crate::fault::Fault::known(crate::fault::Known::SendFailed, tx.clone())),
        _ => None,
    }
}

pub fn answer_taken(verb: &str, shell: &crate::shell::Shell, t: &Taken) -> Value {
    match t {
        Taken::Said(a) => answer_of(verb, shell, a),
        Taken::Done(name) => done_answer(verb, shell, name),
        Taken::Failed(f) => answer_of(verb, shell, &Applied::Trouble(f.clone())),
    }
}

pub struct Started<'a> {
    pub landed: &'a [crate::task::Outcome],
    pub faults: usize,
}

fn wait_out(shell: &mut crate::shell::Shell, kinds: &mut Vec<crate::task::Kind>) -> Vec<crate::task::Outcome> {
    let mut landed: Vec<crate::task::Outcome> = Vec::new();
    loop {
        for k in shell.tasks.flying() {
            if !kinds.contains(&k) {
                kinds.push(k);
            }
        }
        if shell.tasks.flying().is_empty() {
            break;
        }
        landed.extend(shell.drain());
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    landed.extend(shell.drain());
    landed
}

fn failed(t: &Taken) -> bool {
    matches!(t, Taken::Failed(_) | Taken::Said(Applied::Trouble(_) | Applied::Refused(_)))
}

fn answer_from(shell: &mut crate::shell::Shell, kinds: &[crate::task::Kind], landed: &[crate::task::Outcome], faults: usize) -> Taken {
    let mut got: Vec<Taken> = kinds.iter().filter_map(|k| taken(shell, *k, landed)).collect();
    if let Some(at) = got.iter().position(failed) {
        return got.swap_remove(at);
    }
    match got.pop() {
        Some(t) => t,
        None => match shell.faults.get(faults..).and_then(|new| new.first()) {
            Some(f) => Taken::Failed(f.clone()),
            None => Taken::Failed(crate::fault::Fault::known(crate::fault::Known::OutcomeLost, kinds.first().map_or("", |k| k.as_str()).to_string())),
        },
    }
}

pub fn apply_waiting(shell: &mut crate::shell::Shell, a: Action, started: Option<Started>) -> Taken {
    use crate::task::Kind;
    let faults = shell.faults.len();
    let first = crate::action::apply(shell, a);
    let kind = match first {
        Applied::Started(kind) => kind,
        Applied::Resumed(true) => Kind::Anchor,
        Applied::Resumed(false) => match started {
            Some(s) if s.landed.iter().any(|o| o.kind == Kind::Anchor) => return answer_from(shell, &[Kind::Anchor], s.landed, s.faults),
            _ => return Taken::Said(first),
        },
        other => return Taken::Said(other),
    };
    let mut kinds = vec![kind];
    let landed = wait_out(shell, &mut kinds);
    answer_from(shell, &kinds, &landed, faults)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fault::{Fault, Known};
    use crate::task::Done;

    #[test]
    fn a_stage_fails_by_its_own_outcome_and_a_side_report_does_not_fail_it() {
        let bad = Fault::known(Known::NoEndpoint, "tail".to_string());
        let mixed = Done::TailChecked { checked: vec![("/a".into(), Ok(crate::restorex::Tail::Pass { anchors: 1 })), ("/b".into(), Err(bad.clone()))] };
        assert_eq!(failed_within(&mixed).map(|f| f.said().to_string()), Some(bad.said().to_string()));
        let clean = Done::TailChecked { checked: vec![("/a".into(), Ok(crate::restorex::Tail::Pass { anchors: 0 }))] };
        assert!(failed_within(&clean).is_none());
        let measured = Done::Archive { bytes: 1, items: 1, skipped: 0, machine_items: Err(Fault::known(Known::Locked, String::new())), backed: None, mark: 0 };
        assert!(failed_within(&measured).is_none(), "a side report stays a report");
        let anchored = |state: &str, voided: bool| Done::Anchored { tx: "0xt".into(), chain: 1, confirmed: true, state: state.into(), sent: 1, dropped: 0, queue: Vec::new(), gas: None, calldata: String::new(), stuck: None, voided, waited: 0, whole: None };
        assert!(failed_within(&anchored("status 1 · block 9", false)).is_none());
        assert_eq!(failed_within(&anchored("status 0 · block 9", false)).and_then(|f| f.which()), Some(Known::SendFailed));
        assert_eq!(failed_within(&anchored("", true)).and_then(|f| f.which()), Some(Known::BatchVoided));
    }
}
