use crate::action::{Action, Applied, ImportForm};
use crate::cli_family::{answer_taken, apply_waiting, fault_answer, Taken};
use crate::fault::{Fault, Known};
use galeed::json::Value;
use galeed_cli::cmd::{self, Misuse, Opts, Verb};
use galeed_cli::names as n;
use galeed_cli::out::Said;

pub const WORDS: [&str; 2] = [n::O_MNEMONIC_FILE, n::O_MNEMONIC_OUT];

pub const CONTINUE_REFUSES: [&str; 4] = [n::O_MNEMONIC_FILE, n::O_MNEMONIC_OUT, n::O_LABEL, n::O_NAME];

pub const ROOTED: &str = "rooted";

pub const AWAITS_TAIL: &str = "awaitsTailCheck";

pub const TAIL_NEWER: &str = "newerElsewhere";

pub fn tail_state(s: Option<&crate::restorex::State>) -> Option<&'static str> {
    s.map(|s| match s {
        crate::restorex::State::Unfetched => AWAITS_TAIL,
        crate::restorex::State::NewerElsewhere { .. } => TAIL_NEWER,
    })
}

fn tell_tail(state: &str) {
    match state {
        ROOTED => {}
        AWAITS_TAIL => galeed_cli::out::tell(Said::TailUnchecked.text()),
        _ => galeed_cli::out::tell(Said::LedgerElsewhere.text()),
    }
}

pub fn taken_over(answer: Value, s: Option<&crate::restorex::State>) -> Value {
    match (answer, tail_state(s)) {
        (Value::Obj(mut m), Some(state)) => {
            m.push((n::K_STATE.to_string(), cmd::s(state)));
            Value::Obj(m)
        }
        (answer, _) => answer,
    }
}

pub fn told_over(answer: Value, s: Option<&crate::restorex::State>) -> Value {
    if let Some(TAIL_NEWER) = tail_state(s) {
        tell_tail(TAIL_NEWER);
    }
    taken_over(answer, s)
}

enum Words {
    Given(crate::secret::Secret),
    Out(std::path::PathBuf),
}

fn words_of(o: &Opts) -> Result<Option<Words>, Misuse> {
    match (o.get(n::O_MNEMONIC_FILE), o.get(n::O_MNEMONIC_OUT)) {
        (Some(_), Some(_)) => Err(Misuse::flags(&WORDS, Said::OneOf)),
        (Some(f), None) => {
            let text = galeed_cli::secretfile::read(std::path::Path::new(f)).map_err(|m| Misuse::new(m.reason, galeed_cli::out::Subject::flag(n::O_MNEMONIC_FILE), m.said))?;
            Ok(Some(Words::Given(crate::secret::Secret::of(text.expose()))))
        }
        (None, Some(out)) => {
            let out = cmd::path(out)?;
            if std::fs::symlink_metadata(&out).is_ok() {
                return Err(Misuse::flag(n::O_MNEMONIC_OUT, Said::Exists));
            }
            Ok(Some(Words::Out(out)))
        }
        (None, None) => Ok(None),
    }
}

fn text_of(o: &Opts, flag: &'static str) -> Result<String, Misuse> {
    Ok(o.get(flag).map(|v| cmd::text(v).map(str::to_string)).transpose()?.unwrap_or_default())
}

fn network_of(o: &Opts) -> Result<String, Misuse> {
    let name = o.get(n::O_NAME).map(|v| cmd::text(v).map(str::to_string)).transpose()?.unwrap_or_else(|| crate::deploy::DEFAULT.to_string());
    if !crate::deploy::is_choice(&name) {
        return Err(Misuse::flag(n::O_NAME, Said::NotWord));
    }
    Ok(name)
}

fn refused(f: Fault) -> Verb {
    Ok(fault_answer(&f))
}

fn seated(shell: &crate::shell::Shell) -> Option<crate::identity::Row> {
    shell.identities.as_ref().and_then(crate::identity::now_row).map(|(r, _)| r)
}

fn first_run_done() -> bool {
    let Some((row, seat)) = crate::register::now_row_listed().ok().flatten() else { return false };
    let Some(home) = row.home(seat).and_then(|d| crate::home::Home::open(&d).ok()) else { return false };
    crate::ledgerx::rooted(&home) && matches!(crate::restorex::read(&home), Ok(None))
}

fn taken_or(shell: &crate::shell::Shell, t: Taken) -> Result<Applied, Value> {
    match t {
        Taken::Said(a) => Ok(a),
        other => Err(answer_taken(n::VAULT_INIT, shell, &other)),
    }
}

fn pin_judged(pin: &str) -> Option<crate::keybox::PinTrouble> {
    crate::keybox::pin_trouble(pin)
}


pub fn built(o: &Opts) -> Verb {
    let Some(pin) = galeed_cli::sealed::passcode().map(crate::secret::Secret::of) else { return Err(Misuse::flag(n::O_PASSCODE_FILE, Said::Missing)) };
    let words = words_of(o)?;
    let network = network_of(o)?;
    let (label, statement) = (text_of(o, n::O_LABEL)?, text_of(o, n::O_STATEMENT)?);
    let data = match galeed_cli::sealed::machine_here() {
        Ok(m) => m,
        Err(a) => return Ok(a.value),
    };
    let fresh = match crate::keybox::state() {
        Ok(crate::keybox::State::Absent) => true,
        Ok(_) => false,
        Err(f) => return refused(f),
    };
    if fresh {
        if words.is_none() {
            return Err(Misuse::flags(&WORDS, Said::OneOf));
        }
        if let Some(t) = pin_judged(pin.expose()) {
            return refused(Fault::known(Known::PinShape, t.as_str().to_string()));
        }
    } else {
        if let Err(f) = crate::keybox::unlock(pin.expose()) {
            return refused(f);
        }
        if first_run_done() {
            return refused(Fault::known(Known::PinSet, data.display().to_string()));
        }
    }
    let given = match &words {
        Some(Words::Given(w)) => Some(crate::secret::Secret::of(w.expose())),
        _ => None,
    };
    if let Some(w) = &given {
        if let Err(f) = crate::identity::from_words(w.expose()) {
            return refused(f);
        }
    }
    let mut shell = crate::shell::Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
    crate::action::start(&mut shell);
    let _ = apply_waiting(&mut shell, Action::ReadIdentities, None);
    if !fresh {
        let given_too: Vec<&'static str> = CONTINUE_REFUSES.iter().copied().filter(|f| o.get(f).is_some()).collect();
        if seated(&shell).is_some() && !given_too.is_empty() {
            return Err(Misuse::flags(&given_too, Said::BuildContinues));
        }
    } else {
        let got = apply_waiting(&mut shell, Action::SetPin { pin: crate::secret::Secret::of(pin.expose()), again: crate::secret::Secret::of(pin.expose()) }, None);
        match taken_or(&shell, got) {
            Ok(Applied::Unlocked) => {}
            Ok(other) => return Ok(answer_taken(n::VAULT_INIT, &shell, &Taken::Said(other))),
            Err(v) => return Ok(v),
        }
    }
    if seated(&shell).is_none() {
        let made = match (&words, given) {
            (Some(Words::Out(out)), _) => {
                let _ = apply_waiting(&mut shell, Action::NewIdentity, None);
                let Some(fresh) = shell.new_words.as_ref() else { return refused(Fault::known(Known::PhraseConfirm, String::new())) };
                let answers = match crate::desk_port::fresh_words_out(fresh, out) {
                    Ok(a) => a,
                    Err(f) => return refused(f),
                };
                apply_waiting(&mut shell, Action::ConfirmIdentity { answers, label, network: network.clone() }, None)
            }
            (_, Some(given)) => apply_waiting(&mut shell, Action::ImportIdentity { form: ImportForm::Words(given), seat: crate::roles::Role::Judge, label, network: network.clone() }, None),
            _ => return Err(Misuse::flags(&WORDS, Said::OneOf)),
        };
        match taken_or(&shell, made) {
            Ok(Applied::IdentityMade { .. }) => {}
            Ok(other) => return Ok(answer_taken(n::VAULT_INIT, &shell, &Taken::Said(other))),
            Err(v) => return Ok(v),
        }
    }
    if shell.machine.network.is_none() {
        let _ = apply_waiting(&mut shell, Action::ChooseNetwork { name: network.clone() }, None);
    }
    if shell.unfetched.is_some() {
        let _ = apply_waiting(&mut shell, Action::CheckTail { every: true }, None);
    }
    let entry = if shell.unfetched.is_some() || shell.rooted {
        None
    } else {
        let got = apply_waiting(&mut shell, Action::Genesis { statement }, None);
        match taken_or(&shell, got) {
            Ok(Applied::Genesised { id, .. }) => Some(id),
            Ok(other) => return Ok(answer_taken(n::VAULT_INIT, &shell, &Taken::Said(other))),
            Err(v) => return Ok(v),
        }
    };
    if let Err(f) = crate::desk_port::take_untaken() {
        return refused(f);
    }
    let Some(row) = seated(&shell) else { return refused(Fault::known(Known::NoIdentity, String::new())) };
    let role = shell.settings.role;
    let state = tail_state(shell.unfetched.as_ref()).unwrap_or(ROOTED);
    let seats = crate::roles::Role::ALL.into_iter().filter_map(|s| row.address(s).map(|a| (s.as_str().to_string(), cmd::s(&a.hex())))).collect();
    let mut m = vec![
        (n::K_ID, cmd::s(&row.id)),
        (n::K_ADDRESS, cmd::s(&row.address(role).map(|a| a.hex()).unwrap_or_default())),
        (n::K_ROLE, cmd::s(role.as_str())),
        (n::K_LABEL, cmd::s(&row.label)),
        (n::K_PATH, cmd::s(&shell.home.as_ref().map(|h| h.root().display().to_string()).unwrap_or_default())),
        (n::K_NETWORK, cmd::s(&shell.machine.network.clone().unwrap_or(network))),
        (n::K_SEATS, Value::Obj(seats)),
        (n::K_STATE, cmd::s(state)),
        (n::K_DATA, cmd::s(&data.display().to_string())),
    ];
    if let Some(e) = entry {
        m.push((n::K_ENTRY_ID, cmd::s(&e)));
    }
    let answer = cmd::obj(m);
    tell_tail(state);
    Ok(answer)
}
