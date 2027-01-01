use crate::shell::Shell;
use galeed::json::Value;
use galeed_cli::names as n;
use galeed_glue::door::{Reply, Request};
use std::sync::mpsc::Receiver;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Ask {
    pub verb: String,
    pub args: Vec<(String, String)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    OnDesktop,
    Send,
    Run,
}

pub fn way(verb: &str) -> Option<Way> {
    let flags = galeed_cli::desk_own::home_flags(verb)?;
    if galeed_cli::desk_own::ON_DESKTOP.contains(&verb) {
        return Some(Way::OnDesktop);
    }
    Some(if crate::cover::sends(verb) || n::SIGNED_OUT.contains(&verb) || flags.contains(&n::O_SENDS_OUT) { Way::Send } else { Way::Run })
}

pub fn turn_of(shell: &Shell, q: &Request) -> Option<Result<crate::door::Turn, crate::fault::Fault>> {
    if q.verb == n::V_ANCHOR
        && let Some(f) = owed_unread(shell)
    {
        return Some(Err(f));
    }
    if crate::door::verbs().iter().any(|(v, _)| *v == q.verb) {
        return None;
    }
    way(&q.verb)?;
    Some(Ok(crate::door::Turn::Act(crate::action::Action::Desk(Ask { verb: q.verb.clone(), args: q.args.clone() }))))
}

pub fn owed_unread(shell: &Shell) -> Option<crate::fault::Fault> {
    use crate::fault::{Fault, Known};
    if !shell.door_followed || !shell.queue.submitted().is_empty() || shell.queue.sendable() > 0 || !shell.queue_uncovered_now() || crate::onchain::whole_reading(shell).is_some() {
        return None;
    }
    let said = match shell.audit.as_ref().filter(|a| a.mark == shell.book_mark) {
        Some(a) => std::iter::once(if a.label.is_empty() { galeed::audit::NO_LABEL.to_string() } else { a.label.clone() }).chain(a.unanswered.iter().cloned()).collect::<Vec<_>>().join("; "),
        None => Known::NotAudited.as_str().to_string(),
    };
    Some(Fault::known(Known::ScanRefused, said))
}

fn line_filled(shell: &Shell, ask: &Ask) -> Vec<(&'static str, String)> {
    let needs: Vec<&'static str> = galeed_cli::verbs::required(&ask.verb, false).iter().filter_map(|need| match need {
        galeed_cli::verbs::Need::Flag(f) => Some(*f),
        _ => None,
    }).collect();
    let wanted = |f: &str| needs.contains(&f) && !ask.args.iter().any(|(k, _)| k == f);
    let said = ask.args.iter().find(|(k, _)| k == n::O_CHAIN).and_then(|(_, v)| v.trim().parse::<u64>().ok());
    let w = said.map_or_else(|| shell.desk.line_first(), |c| shell.desk.line_on(c));
    let mut out = Vec::new();
    if wanted(n::O_RPC) {
        out.extend(w.endpoint.split([',', ' ', '\t', '\n']).map(str::trim).filter(|x| !x.is_empty()).map(|e| (n::O_RPC, e.to_string())));
    }
    if wanted(n::O_REGISTRY) && !w.registry.trim().is_empty() {
        out.push((n::O_REGISTRY, w.registry.trim().to_string()));
    }
    out
}

fn filled(shell: &Shell) -> Vec<(&'static str, String)> {
    let d = &shell.desk;
    let data = d.data.display().to_string();
    let mut out = vec![(n::O_DATA, data.clone()), (n::O_VAULT, data)];
    if let Some(k) = d.key() {
        out.push((n::O_AS, k.to_string()));
    }
    if let Some(a) = d.account() {
        out.push((n::O_ROOT, a));
    }
    out
}


fn estimates(ask: &Ask) -> bool {
    ask.args.iter().any(|(f, v)| f == n::O_ESTIMATE && v == galeed_cli::cmd::ON)
}

fn key_behind(shell: &Shell) -> bool {
    let d = &shell.desk;
    !d.pinned && d.worker.busy() && shell.anchor.is_some_and(|a| d.key().is_none_or(|k| !k.eq_ignore_ascii_case(&a.hex())))
}

pub fn apply(shell: &mut Shell, ask: Ask) -> crate::action::Applied {
    use crate::action::Applied;
    crate::deskcore::deskwin::follow(shell);
    if key_behind(shell) && galeed_cli::desk_own::writes_home(&ask.verb) {
        return Applied::Desk(Reply::Answer { body: crate::cli_app::ruled(&crate::actions::Refusal::Busy.name()) });
    }
    match way(&ask.verb) {
        None => Applied::Desk(Reply::Refused { code: "E_ARGS".into(), tail: ask.verb, network: false, zh: String::new(), en: String::new(), own: None, landing: None, next: None }),
        Some(Way::OnDesktop) => Applied::Desk(Reply::OnDesktop),
        Some(Way::Send) if shell.machine.cli_anchor != crate::machine::CliAnchor::Send && !estimates(&ask) => Applied::Desk(Reply::Answer { body: crate::cli_app::ruled(R_NOT_QUEUED) }),
        Some(_) if ask.verb == n::V_AUDIT && ask.args.iter().all(|(f, _)| f == n::O_INPUT_OUT) => self_audit(shell, ask),
        Some(_) if crate::cli_app::presses(&ask.verb) && !ask.args.iter().any(|(f, _)| f == n::O_ALL) => press(shell, ask),
        Some(_) if crate::cli_family::VERBS.contains(&ask.verb.as_str()) => family(shell, ask),
        Some(_) if ask.verb == n::A_ENDPOINTS_SET => endpoints_set(shell, ask),
        Some(_) if ask.verb == n::A_ACCOUNT_RECEIVE => receive_account(shell, ask),
        Some(_) if ask.verb == n::A_ACCOUNT_TAKE_OVER => take_over_account(shell, ask),
        Some(_) if ask.verb == n::A_ACCOUNT_HAND_OVER => hand_over_account(shell, ask),
        Some(_) => run(shell, ask),
    }
}

fn endpoints_set(shell: &mut Shell, ask: Ask) -> crate::action::Applied {
    use crate::action::Applied;
    let o = match opts_of(shell, &ask) {
        Ok(o) => o,
        Err(body) => return Applied::Desk(Reply::Answer { body }),
    };
    match crate::cli_app::network_fixed(&ask.verb, &o, shell.settings.chain_id(), &crate::placing::set_of(&shell.settings), &crate::endpoints::kept_of(&shell.settings)) {
        Ok(Some(body)) => return Applied::Desk(Reply::Answer { body }),
        Ok(None) => {}
        Err(m) => return Applied::Desk(Reply::Answer { body: misused(&m) }),
    }
    let found = match crate::cli_app::endpoints_chain(&o, shell.settings.chain_id()) {
        Ok(c) => c,
        Err(m) => return Applied::Desk(Reply::Answer { body: misused(&m) }),
    };
    let Some(open_chain) = crate::cli_app::chain_taken(found) else { return Applied::Desk(Reply::Answer { body: crate::cli_app::ruled(galeed_cli::chain::R_CHAIN_UNSET) }) };
    let (account, section) = match crate::cli_app::endpoints_asked(&o, |_| open_chain) {
        Ok(x) => x,
        Err(m) => return Applied::Desk(Reply::Answer { body: misused(&m) }),
    };
    let open = shell.home.as_ref().map(|h| h.root().to_path_buf());
    let theirs = crate::endpoints::family_home(&shell.desk.data, &crate::account::root_of(&shell.desk.data, &account)).map(|h| h.root().to_path_buf());
    if open.is_none() || open != theirs {
        return run(shell, ask);
    }
    let body = match crate::endpoints::checked_for(&shell.settings, &section) {
        Err(why) => crate::cli_app::ruled(&why),
        Ok(table) => {
            let mut next = shell.settings.clone();
            crate::endpoints::into_family(&mut next, &table, &section);
            let kept = if (next.chain_id(), next.from_block()) == (shell.settings.chain_id(), shell.settings.from_block()) {
                Ok(())
            } else {
                shell.commit_settings(|st| {
                    if let Some(w) = next.write_chain() {
                        let mut w = w.clone();
                        w.nodes = st.chain(w.chain_id).map(|c| c.nodes.clone()).unwrap_or_default();
                        st.put_chain(w);
                    }
                })
            };
            let written = format!("{}=", table.chain_ids().first().copied().unwrap_or(0));
            let specs: Vec<String> = next.endpoints().into_iter().filter(|e| e.starts_with(&written)).collect();
            let specs = if specs.is_empty() { written } else { specs.join(" ") };
            match kept.map(|()| crate::action::apply(shell, crate::action::Action::SetEndpoints { specs })) {
                Ok(crate::action::Applied::Endpoints(_)) => galeed_cli::cmd::obj(vec![(n::K_OK, Value::Bool(true))]),
                Ok(crate::action::Applied::Trouble(f)) | Err(f) => crate::cli_app::ruled(&crate::actions::Refusal::of(&f).name()),
                Ok(_) => crate::cli_app::ruled(crate::fault::Known::OutcomeLost.as_str()),
            }
        }
    };
    Applied::Desk(Reply::Answer { body })
}

fn receive_account(shell: &mut Shell, ask: Ask) -> crate::action::Applied {
    use crate::action::Applied;
    let o = match opts_of(shell, &ask) {
        Ok(o) => o,
        Err(body) => return Applied::Desk(Reply::Answer { body }),
    };
    let asked = o.req(n::O_ROOT).and_then(|r| galeed_cli::cmd::address(r)).and_then(|a| o.req(n::O_DIR).and_then(|d| galeed_cli::cmd::path(d)).map(|d| (a, d)));
    let (addr, from) = match asked {
        Ok((a, d)) => (crate::account::root_of(&shell.desk.data, &a), d),
        Err(m) => return Applied::Desk(Reply::Answer { body: misused(&m) }),
    };
    let press = crate::desk_action::Action::Record(crate::desk_action::Record::ReceiveAccount { addr: addr.clone(), from: from.clone() });
    let got = match crate::desk_action::held_back(&shell.desk, &press) {
        Some(r) => Err(r),
        None => {
            let (writer, machine) = (shell.desk.pen_writer(), shell.desk.machine.clone());
            crate::archive::receive(&shell.desk.data, &addr, writer, &machine, &from)
        }
    };
    if got.is_ok() {
        shell.desk.follow_register();
    }
    shell.desk.refresh();
    let body = received(shell, got);
    Applied::Desk(Reply::Answer { body })
}

fn take_over_account(shell: &mut Shell, ask: Ask) -> crate::action::Applied {
    use crate::action::Applied;
    let o = match opts_of(shell, &ask) {
        Ok(o) => o,
        Err(body) => return Applied::Desk(Reply::Answer { body }),
    };
    let file = match o.req(n::O_HANDOFF).and_then(|f| galeed_cli::cmd::path(f)) {
        Ok(f) => f,
        Err(m) => return Applied::Desk(Reply::Answer { body: misused(&m) }),
    };
    let addr = match o.get(n::O_ROOT).map(|r| galeed_cli::cmd::address(r)).transpose() {
        Ok(a) => a.map(|a| crate::account::root_of(&shell.desk.data, &a)).unwrap_or_default(),
        Err(m) => return Applied::Desk(Reply::Answer { body: misused(&m) }),
    };
    let press = crate::desk_action::Action::Record(crate::desk_action::Record::TakeOver { addr: addr.clone(), file: file.clone() });
    let got = match crate::desk_action::held_back(&shell.desk, &press) {
        Some(r) => Err(r),
        None => {
            let (writer, machine) = (shell.desk.pen_writer(), shell.desk.machine.clone());
            crate::archive::take_over(&shell.desk.data, &addr, writer, &machine, &file)
        }
    };
    if got.is_ok() {
        shell.desk.follow_register();
    }
    shell.desk.refresh();
    let body = received(shell, got);
    Applied::Desk(Reply::Answer { body })
}

fn hand_over_account(shell: &mut Shell, ask: Ask) -> crate::action::Applied {
    use crate::action::Applied;
    let o = match opts_of(shell, &ask) {
        Ok(o) => o,
        Err(body) => return Applied::Desk(Reply::Answer { body }),
    };
    let out = match o.req(n::O_OUT).and_then(|f| galeed_cli::cmd::path(f)) {
        Ok(f) => f,
        Err(m) => return Applied::Desk(Reply::Answer { body: misused(&m) }),
    };
    let addr = match o.get(n::O_ROOT).map(|r| galeed_cli::cmd::address(r)).transpose() {
        Ok(Some(a)) => Ok(crate::account::root_of(&shell.desk.data, &a)),
        Ok(None) => crate::archive::only_account(&shell.desk.data),
        Err(m) => return Applied::Desk(Reply::Answer { body: misused(&m) }),
    };
    let press = crate::desk_action::Action::HandOver { run: Box::new(|| -> crate::work::Apply { Box::new(|_: &mut crate::state::Shell| {}) }) };
    let got = addr.and_then(|addr| match crate::desk_action::held_back(&shell.desk, &press) {
        Some(r) => Err(r),
        None => {
            let (writer, machine) = (shell.desk.pen_writer(), shell.desk.machine.clone());
            crate::archive::hand_over(&shell.desk.data, &addr, writer, &machine, &out)
        }
    });
    shell.desk.refresh();
    let body = crate::cli_app::handed(got, &out).unwrap_or_else(|m| misused(&m));
    Applied::Desk(Reply::Answer { body })
}

#[derive(Clone, Default)]
struct Missed(std::sync::Arc<std::sync::Mutex<std::collections::BTreeMap<String, String>>>);

struct Telling {
    keeper: std::sync::Arc<dyn galeed_chain::settled::Keep>,
    missed: Missed,
}

impl Missed {
    fn told_by(&self, keeper: std::sync::Arc<dyn galeed_chain::settled::Keep>) -> std::sync::Arc<dyn galeed_chain::settled::Keep> {
        std::sync::Arc::new(Telling { keeper, missed: self.clone() })
    }

    fn into(self, body: Value) -> Value {
        let missed: Vec<Value> = self.0.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|(part, why)| Value::Str(format!("{part}: {why}"))).collect();
        match body {
            Value::Obj(_) if !missed.is_empty() => galeed_cli::cmd::with(body, n::K_UNKEPT, Value::Arr(missed)),
            other => other,
        }
    }
}

impl galeed_chain::settled::Keep for Telling {
    fn load(&self, part: &str) -> Option<Vec<u8>> {
        self.keeper.load(part)
    }

    fn save(&self, part: &str, plain: &[u8]) -> Result<(), galeed_chain::settled::Unkept> {
        let got = self.keeper.save(part, plain);
        if let Err(galeed_chain::settled::Unkept::Said(why)) = &got {
            self.missed.0.lock().unwrap_or_else(|e| e.into_inner()).insert(part.to_string(), why.clone());
        }
        got
    }

    fn parts(&self) -> Vec<String> {
        self.keeper.parts()
    }

    fn hold(&self) -> Option<Box<dyn std::any::Any>> {
        self.keeper.hold()
    }

    fn public(&self) -> bool {
        self.keeper.public()
    }
}

fn run(shell: &mut Shell, ask: Ask) -> crate::action::Applied {
    use crate::action::Applied;
    {
        {
            let fill = [filled(shell), line_filled(shell, &ask)].concat();
            let (tx, rx) = std::sync::mpsc::channel();
            let (wake, data) = (shell.door_waker.clone(), shell.desk.data.clone());
            let Ask { verb, args } = ask;
            let started = crate::desk_task::start_named("door-verb", move || {
                let missed = Missed::default();
                let body = {
                    let _own = galeed_chain::action::open(Some(missed.told_by(crate::sendx::record::settled_keeper())));
                    let _round = galeed_chain::phase::open();
                    let imports = verb == galeed_cli::names::V_IMPORT;
                    let run = || galeed_cli::desk_own::run_in(&verb, &args, &fill);
                    if imports { crate::desk_port::importing(&data, run) } else { run() }
                };
                let body = missed.into(body);
                let _ = tx.send(Reply::Answer { body });
                if let Some(w) = wake {
                    w();
                }
            });
            match started {
                Ok(_) => {
                    shell.desk.door_runs.serial += 1;
                    let id = shell.desk.door_runs.serial;
                    shell.desk.door_runs.waiting.push((id, rx));
                    Applied::DeskLater(id)
                }
                Err(e) => Applied::Trouble(crate::fault::Fault::known(crate::fault::Known::DoorShut, e.to_string())),
            }
        }
    }
}

fn self_audit(shell: &mut Shell, ask: Ask) -> crate::action::Applied {
    use crate::action::Applied;
    let data = shell.desk.data.clone();
    let Some(addr) = shell.desk.account() else { return Applied::Desk(Reply::Answer { body: crate::cli_app::ruled(n::R_NO_KEY) }) };
    let Some(w) = crate::audit::wire_of(&data, &addr) else { return Applied::Desk(Reply::Answer { body: crate::cli_app::ruled(crate::audit::NO_WIRE) }) };
    let input_out = ask.args.iter().find(|(f, _)| f == n::O_INPUT_OUT).map(|(_, v)| std::ffi::OsString::from(v));
    let (tx, rx) = std::sync::mpsc::channel();
    let wake = shell.door_waker.clone();
    let started = crate::desk_task::start_named("door-audit", move || {
        let missed = Missed::default();
        let (body, report) = {
            let _own = galeed_chain::action::open(Some(missed.told_by(crate::sendx::record::settled_keeper())));
            let _round = galeed_chain::phase::open();
            crate::audit::door_run(&data, &addr, &w, input_out.as_deref())
        };
        let body = missed.into(body);
        let _ = tx.send((Reply::Answer { body }, report));
        if let Some(w) = wake {
            w();
        }
    });
    match started {
        Ok(_) => {
            shell.desk.door_runs.serial += 1;
            let id = shell.desk.door_runs.serial;
            shell.desk.door_runs.audits.push((id, rx));
            Applied::DeskLater(id)
        }
        Err(e) => Applied::Trouble(crate::fault::Fault::known(crate::fault::Known::DoorShut, e.to_string())),
    }
}

fn family(shell: &mut Shell, ask: Ask) -> crate::action::Applied {
    use crate::action::Applied;
    let Some(verb) = crate::cli_family::VERBS.iter().copied().find(|v| *v == ask.verb) else { return Applied::Desk(Reply::OnDesktop) };
    let o = match opts_of(shell, &ask) {
        Ok(o) => o,
        Err(body) => return Applied::Desk(Reply::Answer { body }),
    };
    match crate::cli_app::network_fixed(verb, &o, shell.settings.chain_id(), &crate::placing::set_of(&shell.settings), &crate::endpoints::kept_of(&shell.settings)) {
        Ok(Some(body)) => return Applied::Desk(Reply::Answer { body }),
        Ok(None) => {}
        Err(m) => return Applied::Desk(Reply::Answer { body: misused(&m) }),
    }
    if verb == n::A_AUDIT_BASIS {
        let cell = |name: &'static str| o.get(name).map(|v| galeed_cli::cmd::text(v).map(str::to_string)).transpose();
        let (chain, registry, from) = match (cell(n::O_CHAIN), cell(n::O_REGISTRY), cell(n::O_START_BLOCK)) {
            (Ok(c), Ok(r), Ok(f)) => (c.unwrap_or_default(), r.unwrap_or_default(), f.unwrap_or_default()),
            (Err(m), _, _) | (_, Err(m), _) | (_, _, Err(m)) => return Applied::Desk(Reply::Answer { body: misused(&m) }),
        };
        return basis(shell, verb, [chain, registry, from]);
    }
    if let Some(to) = crate::cli_family::entered_first(verb, &o) {
        let to = match to {
            Ok(to) => to,
            Err(m) => return Applied::Desk(Reply::Answer { body: misused(&m) }),
        };
        if to != shell.settings.role {
            return Applied::Desk(Reply::Answer { body: galeed_cli::cmd::refused(galeed_cli::codes::Reason::Seat, vec![(n::K_SEAT, Value::Str(shell.settings.role.as_str().to_string()))]) });
        }
        if let Some(u) = crate::cli_family::opened_unsigned(verb, &o, shell) {
            return Applied::Desk(Reply::Answer { body: u.answer });
        }
    }
    let action = match crate::cli_family::action_of(verb, &o) {
        Some(Ok(a)) => match crate::cli_family::fill(shell, a) {
            Ok(a) => a,
            Err(f) => return Applied::Desk(Reply::Answer { body: crate::cli_family::answer_of(verb, shell, &crate::action::Applied::Trouble(f)) }),
        },
        Some(Err(m)) => return Applied::Desk(Reply::Answer { body: misused(&m) }),
        None => return Applied::Desk(Reply::OnDesktop),
    };
    let faults = shell.faults.len();
    match crate::cli_family::resumed(crate::action::apply(shell, action)) {
        Applied::Started(kind) => {
            shell.desk.door_runs.serial += 1;
            let id = shell.desk.door_runs.serial;
            shell.desk.door_runs.tasks.push((id, verb, kind, faults));
            Applied::DeskLater(id)
        }
        got => {
            let body = crate::cli_family::answer_of(verb, shell, &got);
            let took = verb == n::A_TAKE_WRITER && matches!(got, Applied::Homed { .. });
            Applied::Desk(Reply::Answer { body: if took { crate::cli_build::taken_over(body, shell.unfetched.as_ref()) } else { body } })
        }
    }
}

fn received(shell: &Shell, got: Result<crate::archive::Received, crate::actions::Refusal>) -> Value {
    let left = got.as_ref().ok().and_then(|r| crate::pen::owed_now(&shell.desk.data, &r.account));
    crate::cli_app::received(got).map(|a| crate::cli_build::taken_over(a, left.as_ref())).unwrap_or_else(|m| misused(&m))
}

fn basis(shell: &mut Shell, verb: &'static str, cells: [String; 3]) -> crate::action::Applied {
    use crate::action::Applied;
    let [chain, registry, from] = &cells;
    let check = match crate::action::basis_question(shell, chain, registry, from) {
        Ok(Some(check)) => check,
        Ok(None) => return Applied::Desk(Reply::Answer { body: crate::cli_family::basis_answer(verb, shell, chain, registry, from) }),
        Err(f) => return Applied::Desk(Reply::Answer { body: crate::cli_family::basis_said(verb, shell, Err(f)) }),
    };
    let (tx, said) = std::sync::mpsc::channel();
    let wake = shell.door_waker.clone();
    let started = crate::desk_task::start_named("door-basis", move || {
        let _ = tx.send(check());
        if let Some(w) = wake {
            w();
        }
    });
    if let Err(e) = started {
        return Applied::Trouble(crate::fault::Fault::known(crate::fault::Known::DoorShut, e.to_string()));
    }
    shell.desk.door_runs.serial += 1;
    let id = shell.desk.door_runs.serial;
    let root = shell.home.as_ref().map(|h| h.root().to_path_buf());
    shell.desk.door_runs.basis.push(Basis { id, verb, cells, root, said });
    Applied::DeskLater(id)
}

fn basis_landed(shell: &mut Shell, at: usize) -> Option<Reply> {
    use crate::fault::{Fault, Known};
    let got = match shell.desk.door_runs.basis[at].said.try_recv() {
        Ok(got) => got,
        Err(std::sync::mpsc::TryRecvError::Empty) => return None,
        Err(std::sync::mpsc::TryRecvError::Disconnected) => Err(Fault::known(Known::OutcomeLost, n::A_AUDIT_BASIS.to_string())),
    };
    let Basis { verb, cells: [chain, registry, from], root, .. } = shell.desk.door_runs.basis.remove(at);
    let here = shell.home.as_ref().map(|h| h.root().to_path_buf());
    let got = got
        .and_then(|()| if here == root { Ok(()) } else { Err(crate::task::void_ticket_fault(root.as_deref().unwrap_or(std::path::Path::new("")))) })
        .and_then(|()| crate::action::basis_kept(shell, &chain, &registry, &from));
    Some(Reply::Answer { body: crate::cli_family::basis_said(verb, shell, got) })
}

pub const R_NOT_QUEUED: &str = "door.not-queued";

fn opts_of(shell: &Shell, ask: &Ask) -> Result<galeed_cli::cmd::Opts, Value> {
    let Some((spec, _)) = galeed_cli::rows_own::row(&ask.verb) else { return Err(galeed_cli::cmd::refused(galeed_cli::codes::Reason::Args, vec![(n::K_DETAIL, galeed_cli::cmd::s(&ask.verb))])) };
    let (single, multi) = spec.accepts();
    let takes = |f: &str| single.contains(&f) || multi.contains(&f);
    let argv: Vec<std::ffi::OsString> = filled(shell)
        .into_iter()
        .filter(|(f, _)| takes(f))
        .map(|(f, v)| (f.to_string(), v))
        .chain(ask.args.iter().cloned())
        .flat_map(|(f, v)| [std::ffi::OsString::from(format!("{}{f}", n::OPTION_PREFIX)), std::ffi::OsString::from(v)])
        .collect();
    galeed_cli::cmd::Opts::parse(&argv, spec).map_err(|m| misused(&m))
}

fn misused(m: &galeed_cli::cmd::Misuse) -> Value {
    let (first, said) = m.lines();
    galeed_cli::cmd::refused(m.reason, vec![(n::K_DETAIL, galeed_cli::cmd::s(&format!("{first} {said}")))])
}

fn press(shell: &mut Shell, ask: Ask) -> crate::action::Applied {
    use crate::action::Applied;
    let o = match opts_of(shell, &ask) {
        Ok(o) => o,
        Err(body) => return Applied::Desk(Reply::Answer { body }),
    };
    match crate::cli_app::network_fixed(&ask.verb, &o, shell.settings.chain_id(), &crate::placing::set_of(&shell.settings), &crate::endpoints::kept_of(&shell.settings)) {
        Ok(Some(body)) => return Applied::Desk(Reply::Answer { body }),
        Ok(None) => {}
        Err(m) => return Applied::Desk(Reply::Answer { body: misused(&m) }),
    }
    let action = match crate::cli_app::press(&ask.verb, &o) {
        Ok(crate::cli_app::Press::Sign(what)) => crate::desk_action::Action::Sign { what, key: None, batched: false },
        Ok(crate::cli_app::Press::Desk(what)) => crate::desk_action::Action::Desk { what },
        Err(Ok(body)) => return Applied::Desk(Reply::Answer { body }),
        Err(Err(m)) => return Applied::Desk(Reply::Answer { body: misused(&m) }),
    };
    match crate::desk_action::apply(&mut shell.desk, None, action) {
        crate::desk_action::Applied::Started(_) => {
            shell.desk.door_runs.serial += 1;
            let id = shell.desk.door_runs.serial;
            shell.desk.door_runs.jobs.push(id);
            shell.desk.door_job = Some(id);
            Applied::DeskLater(id)
        }
        crate::desk_action::Applied::Refused(r) => Applied::Desk(Reply::Answer { body: crate::cli_app::ruled(&r.name()) }),
        _ => Applied::Desk(Reply::Answer { body: crate::cli_app::ruled(&crate::actions::Refusal::Busy.name()) }),
    }
}

#[derive(Default)]
pub struct Runs {
    serial: u64,
    waiting: Vec<(u64, Receiver<Reply>)>,
    tasks: Vec<(u64, &'static str, crate::task::Kind, usize)>,
    jobs: Vec<u64>,
    audits: Vec<(u64, Receiver<(Reply, Option<crate::audit::Read>)>)>,
    settling: Vec<(u64, Reply)>,
    starting: Vec<u64>,
    basis: Vec<Basis>,
}

struct Basis {
    id: u64,
    verb: &'static str,
    cells: [String; 3],
    root: Option<std::path::PathBuf>,
    said: Receiver<Result<(), crate::fault::Fault>>,
}

impl Runs {
    pub fn running(&self) -> bool {
        !self.waiting.is_empty() || !self.audits.is_empty()
    }
}

pub fn later(shell: &mut Shell, got: crate::action::Applied) -> crate::action::Applied {
    if got != crate::action::Applied::Started(crate::task::Kind::Genesis) {
        return got;
    }
    shell.desk.door_runs.serial += 1;
    let id = shell.desk.door_runs.serial;
    shell.desk.door_runs.starting.push(id);
    crate::action::Applied::DeskLater(id)
}

pub fn genesised(shell: &Shell, body: Value) -> Value {
    let body = galeed_cli::cmd::with(body, galeed_cli::names::K_IDENTITY, galeed_store::identity::Bedding::default().face());
    if crate::own::asked_chains(&shell.settings).is_empty() { galeed_cli::cmd::with(body, galeed_cli::names::K_NOT_ASKED, galeed_cli::cmd::s(galeed_cli::names::NOT_ASKED_THEN)) } else { body }
}

pub fn landed(shell: &mut Shell, id: u64, landed: &[crate::task::Outcome]) -> Option<Reply> {
    if let Some(at) = shell.desk.door_runs.starting.iter().position(|i| *i == id) {
        use crate::action::Applied;
        use crate::cli_family::Taken;
        use crate::fault::{Fault, Known};
        let kind = crate::task::Kind::Genesis;
        let got = match crate::cli_family::taken(shell, kind, landed) {
            Some(Taken::Said(a)) => a,
            Some(Taken::Failed(f)) => Applied::Trouble(f),
            None if shell.tasks.in_flight(kind) => return None,
            _ => Applied::Trouble(Fault::known(Known::OutcomeLost, kind.as_str().to_string())),
        };
        shell.desk.door_runs.starting.remove(at);
        let reply = shell.door_reply(&got);
        if !matches!(got, Applied::Trouble(_)) {
            shell.door_told.push(got);
        }
        return Some(reply);
    }
    if let Some(at) = shell.desk.door_runs.tasks.iter().position(|(i, ..)| *i == id) {
        shell.desk.probe_now.set(true);
        let (_, verb, kind, _) = shell.desk.door_runs.tasks[at];
        let got = match crate::cli_family::taken(shell, kind, landed) {
            Some(t) => t,
            None if shell.tasks.in_flight(kind) || shell.tasks.flying().contains(&kind) => return None,
            None => crate::cli_family::Taken::Failed(crate::fault::Fault::known(crate::fault::Known::OutcomeLost, kind.as_str().to_string())),
        };
        shell.desk.door_runs.tasks.remove(at);
        return Some(Reply::Answer { body: crate::cli_family::answer_taken(verb, shell, &got) });
    }
    if let Some(at) = shell.desk.door_runs.basis.iter().position(|b| b.id == id) {
        return basis_landed(shell, at);
    }
    if let Some(at) = shell.desk.door_runs.jobs.iter().position(|i| *i == id) {
        let reply = match shell.desk.door_done.iter().position(|(i, _)| *i == id) {
            Some(d) => Reply::Answer { body: shell.desk.door_done.remove(d).1 },
            None if shell.desk.door_job == Some(id) => return None,
            None => crate::door::refused(&crate::fault::Fault::known(crate::fault::Known::OutcomeLost, id.to_string())),
        };
        shell.desk.door_runs.jobs.remove(at);
        shell.desk.refresh();
        return Some(reply);
    }
    if let Some(at) = shell.desk.door_runs.audits.iter().position(|(i, _)| *i == id) {
        let (reply, report) = match shell.desk.door_runs.audits[at].1.try_recv() {
            Ok(got) => got,
            Err(std::sync::mpsc::TryRecvError::Empty) => return None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => (crate::door::refused(&crate::fault::Fault::known(crate::fault::Known::OutcomeLost, id.to_string())), None),
        };
        shell.desk.door_runs.audits.remove(at);
        if let Some(r) = report {
            shell.desk.audit.took_read(r);
            shell.desk.lamps_follow_audit();
        }
        shell.desk.refresh();
        return Some(reply);
    }
    if let Some(at) = shell.desk.door_runs.settling.iter().position(|(i, _)| *i == id) {
        if shell.tasks.in_flight(crate::task::Kind::Seat) {
            return None;
        }
        crate::deskcore::deskwin::follow(shell);
        return Some(shell.desk.door_runs.settling.remove(at).1);
    }
    let runs = &mut shell.desk.door_runs;
    let at = runs.waiting.iter().position(|(i, _)| *i == id)?;
    let got = match runs.waiting[at].1.try_recv() {
        Ok(r) => r,
        Err(std::sync::mpsc::TryRecvError::Empty) => return None,
        Err(std::sync::mpsc::TryRecvError::Disconnected) => crate::door::refused(&crate::fault::Fault::known(crate::fault::Known::OutcomeLost, id.to_string())),
    };
    runs.waiting.remove(at);
    shell.desk.refresh();
    shell.desk.read_verifier(crate::verifier_books::AFTER_READ_OR_DOOR);
    shell.desk.follow_roster_disk();
    shell.desk.follow_draft_disk();
    crate::deskcore::deskwin::follow(shell);
    crate::deskcore::deskwin::follow(shell);
    if shell.tasks.in_flight(crate::task::Kind::Seat) {
        shell.desk.door_runs.settling.push((id, got));
        return None;
    }
    Some(got)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Refusing;

    impl galeed_chain::settled::Keep for Refusing {
        fn load(&self, _: &str) -> Option<Vec<u8>> {
            None
        }

        fn save(&self, _: &str, _: &[u8]) -> Result<(), galeed_chain::settled::Unkept> {
            Err(galeed_chain::settled::Unkept::Said("DENIED".to_string()))
        }
    }

    #[test]
    fn what_a_door_verb_could_not_keep_is_said_in_its_answer_though_the_window_took_the_word_first() {
        let missed = Missed::default();
        {
            let _read = galeed_chain::action::open(Some(missed.told_by(std::sync::Arc::new(Refusing))));
            galeed_chain::settled::keep_carried(&[((31337, [7u8; 32]), Some(b"body".to_vec()))]);
        }
        assert!(!galeed_chain::settled::unkept().is_empty(), "the window's frame took the word");
        let ok = galeed_cli::cmd::obj(vec![(n::K_OK, Value::Bool(true))]);
        let told = missed.into(ok.clone());
        assert!(matches!(told.get(n::K_UNKEPT), Some(Value::Arr(u)) if u.len() == 1 && u[0].as_str().is_some_and(|w| w.ends_with(": DENIED"))), "victim: a caller of the door told nothing was left unkept: {told:?}");
        assert_eq!(Missed::default().into(ok.clone()), ok, "kept: nothing said");
    }

    #[test]
    fn this_desks_verbs_come_only_while_unlocked() {
        let (_turn, _data, _me) = crate::desk_port::bench::vault(&[0u8; 16], "judge");
        let mut sh = Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
        crate::action::start(&mut sh);
        sh.door_sync();
        assert!(sh.unlocked() && sh.door.is_some(), "unlocked and writing its home: the door is open");
        let ask = || crate::action::Action::Desk(Ask { verb: galeed_cli::names::KEY_LIST.to_string(), args: Vec::new() });
        assert_eq!(crate::action::held_back(&sh, &ask()), None, "unlocked: taken");
        crate::keybox::lock();
        sh.after_lock();
        sh.door_sync();
        assert!(!sh.unlocked() && sh.door.is_none(), "locked: the door is closed");
        assert_eq!(crate::action::held_back(&sh, &ask()), Some(crate::fault::Known::Locked), "locked: held back");
        assert!(matches!(crate::action::apply(&mut sh, ask()), crate::action::Applied::Trouble(_)), "and not run");
        assert!(sh.desk.door_runs.waiting.is_empty(), "nothing started");
    }

    #[test]
    fn the_door_writes_the_open_homes_nodes_through_the_shell_and_receives_under_its_pen() {
        let (_turn, _data, _me) = crate::desk_port::bench::vault(&[0u8; 16], "judge");
        let mut sh = Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
        crate::action::start(&mut sh);
        sh.door_sync();
        let answer = |got: crate::action::Applied| match got {
            crate::action::Applied::Desk(Reply::Answer { body }) => body,
            other => panic!("answered at once: {other:?}"),
        };
        let set = answer(apply(&mut sh, Ask { verb: n::A_ENDPOINTS_SET.to_string(), args: vec![(n::O_RPC.to_string(), "http://127.0.0.1:9/".to_string())] }));
        assert_eq!(set.get(n::K_OK), Some(&Value::Bool(true)), "{set:?}");
        assert!(sh.settings.endpoints().iter().any(|e| e.ends_with("http://127.0.0.1:9/")), "the shell holds the new nodes: {:?}", sh.settings.endpoints());
        let disk = crate::settings::Settings::read(sh.home.as_ref().unwrap()).unwrap();
        assert_eq!(disk.endpoints(), sh.settings.endpoints(), "memory and file are one");
        let got = answer(apply(&mut sh, Ask { verb: n::A_ACCOUNT_RECEIVE.to_string(), args: vec![(n::O_DIR.to_string(), "/nonexistent-galeed-bundle".to_string())] }));
        let token = got.get(n::K_TOKEN).and_then(Value::as_str).unwrap_or_default().to_string();
        assert!(got.get(n::K_OK) == Some(&Value::Bool(false)) && token != crate::desk_fault::Name::PenElsewhere.as_str(), "the bundle's own refusal, never another writer: {got:?}");
    }

    #[test]
    fn taking_over_through_the_door_says_what_writing_waits_for() {
        let (_turn, data, me) = crate::desk_port::bench::vault(&[0x64; 16], "judge");
        let home = crate::endpoints::family_home(&data, &me).expect("the judge's home");
        std::fs::write(crate::lock::mark_path(&home), "ffffffffffffffffffffffffffffffff\n").unwrap();
        let mut sh = Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
        crate::action::start(&mut sh);
        let mut take = || match apply(&mut sh, Ask { verb: n::A_TAKE_WRITER.to_string(), args: Vec::new() }) {
            crate::action::Applied::Desk(Reply::Answer { body }) => (body.get(n::K_OK).cloned(), body.get(n::K_STATE).and_then(Value::as_str).map(str::to_string)),
            other => panic!("answered at once: {other:?}"),
        };
        assert_eq!(take(), (Some(Value::Bool(true)), Some(crate::cli_build::AWAITS_TAIL.to_string())), "taken over; written once the tail is checked");
        crate::restorex::clear(&home).unwrap();
        crate::desk_port::marks_moved();
        crate::deskcore::deskwin::mark_followed(&mut sh);
        assert!(sh.unfetched.is_none() && sh.desk.data == data);
        let again = match apply(&mut sh, Ask { verb: n::A_TAKE_WRITER.to_string(), args: Vec::new() }) {
            crate::action::Applied::Desk(Reply::Answer { body }) => body,
            other => panic!("{other:?}"),
        };
        assert_eq!(again.get(n::K_STATE), None, "checked, and already this computer's: answered as before: {again:?}");
    }

    #[test]
    fn a_switch_that_is_neither_on_nor_off_is_refused_at_the_door_before_the_verb() {
        let (_turn, _data, _me) = crate::desk_port::bench::vault(&[0x71u8; 16], "guild");
        let mut sh = Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
        crate::action::start(&mut sh);
        sh.door_sync();
        sh.machine.cli_anchor = crate::machine::CliAnchor::Send;
        let mut seen = 0;
        for (verb, spec, _) in galeed_cli::rows_own::ROWS.iter().chain(galeed_cli::app_own::ROWS).filter(|(v, _, _)| way(v).is_some()) {
            for f in spec.switches {
                for bad in ["true", "ON", "1", ""] {
                    seen += 1;
                    let body = match apply(&mut sh, Ask { verb: verb.to_string(), args: vec![(f.to_string(), bad.to_string())] }) {
                        crate::action::Applied::Desk(Reply::Answer { body }) => body,
                        crate::action::Applied::DeskLater(id) => match std::iter::repeat_with(|| landed(&mut sh, id, &[])).find_map(|got| got.or_else(|| { std::thread::yield_now(); None })) {
                            Some(Reply::Answer { body }) => body,
                            other => panic!("{verb} --{f} {bad:?}: {other:?}"),
                        },
                        other => panic!("{verb} --{f} {bad:?}: {other:?}"),
                    };
                    let detail = body.get(n::K_DETAIL).and_then(Value::as_str).unwrap_or_default();
                    assert!(body.get(n::K_OK) == Some(&Value::Bool(false)) && detail.starts_with(&format!("E_ARGS --{f} ")), "victim: one who writes {verb} --home --{f} {bad:?}: {body:?}");
                }
            }
        }
        assert!(seen > 100, "the switches that come through the door: {seen}");
    }

    #[test]
    fn opening_a_seat_through_the_door_opens_the_seat_asked_or_refuses_by_name() {
        let (_turn, _data, _me) = crate::desk_port::bench::vault(&[0x6eu8; 16], "judge");
        let mut sh = Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
        crate::action::start(&mut sh);
        sh.door_sync();
        assert_eq!(sh.settings.role, crate::roles::Role::Judge);
        let before = sh.home.as_ref().map(|h| h.root().to_path_buf());
        let body = match apply(&mut sh, Ask { verb: n::A_SEAT_OPEN.to_string(), args: vec![(n::O_SEAT.to_string(), "verifier".to_string())] }) {
            crate::action::Applied::Desk(Reply::Answer { body }) => body,
            other => panic!("answered at once: {other:?}"),
        };
        assert_eq!((body.get(n::K_OK), body.get(n::K_REASON).and_then(Value::as_str), body.get(n::K_SEAT).and_then(Value::as_str)), (Some(&Value::Bool(false)), Some(galeed_cli::codes::Reason::Seat.as_str()), Some("judge")), "{body:?}");
        assert_eq!(sh.settings.role, crate::roles::Role::Judge, "the window's seat stays");
        assert_eq!(sh.home.as_ref().map(|h| h.root().to_path_buf()), before, "nothing opened");
        assert!(sh.desk.ledger.as_ref().and_then(|r| r.rows().ok().map(<[_]>::len)).unwrap_or(0) == 0, "no genesis written on the judge's seat");
    }

    #[test]
    fn nodes_set_for_an_added_chain_land_on_that_chain_in_the_open_window_too_and_the_first_chain_keeps_its_own() {
        let (_turn, _data, _me) = crate::desk_port::bench::vault(&[0x5du8; 16], "judge");
        let mut sh = Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
        crate::action::start(&mut sh);
        let (first, added) = (galeed_cli::chain::ROWS[0].id, galeed_cli::names::OP_MAINNET);
        let registry = crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address");
        sh.commit_settings(|s| s.put_write(first, registry, 7, vec!["http://127.0.0.1:9/".to_string()])).expect("the first chain");
        sh.commit_settings(|s| s.put_chain(galeed_seal::ground::Chain { nodes: vec!["http://127.0.0.1:8/".to_string()], ..galeed_seal::ground::Chain::new(added, galeed_seal::ground::Standing::Earlier, registry.0, 0) })).expect("the added chain");
        sh.door_sync();
        let body = match apply(&mut sh, Ask { verb: n::A_ENDPOINTS_SET.to_string(), args: vec![(n::O_CHAIN.to_string(), added.to_string()), (n::O_RPC.to_string(), "http://127.0.0.1:7/".to_string())] }) {
            crate::action::Applied::Desk(Reply::Answer { body }) => body,
            other => panic!("answered at once: {other:?}"),
        };
        assert_eq!(body.get(n::K_OK), Some(&Value::Bool(true)), "{body:?}");
        let disk = crate::settings::Settings::read(sh.home.as_ref().unwrap()).unwrap();
        assert_eq!(disk.chain(added).map(|c| c.nodes.clone()), Some(vec!["http://127.0.0.1:7/".to_string()]), "the added chain's nodes");
        let on = |all: &[crate::chainx::Endpoint]| all.iter().filter(|e| e.chain == added).cloned().collect::<Vec<_>>();
        assert_eq!(on(&sh.endpoints), on(&crate::chainx::nodes_of(&disk)), "victim: a judge who replaced a dead node of the added chain, whose open window goes on asking the dead one until it is opened again");
        assert_eq!(on(&sh.endpoints).len(), 1, "the one node given");
        assert_eq!(disk.chain(first).map(|c| c.nodes.clone()), Some(vec!["http://127.0.0.1:9/".to_string()]), "the first chain untouched");
        let other = match apply(&mut sh, Ask { verb: n::A_ENDPOINTS_SET.to_string(), args: vec![(n::O_CHAIN.to_string(), "42".to_string()), (n::O_RPC.to_string(), "http://127.0.0.1:6/".to_string())] }) {
            crate::action::Applied::Desk(Reply::Answer { body }) => body,
            other => panic!("answered at once: {other:?}"),
        };
        assert_eq!(other.get(n::K_OK), Some(&Value::Bool(false)), "a chain outside the set is refused by name: {other:?}");
    }

    #[test]
    fn nodes_not_given_through_the_door_are_refused_and_the_table_stays() {
        let (_turn, _data, _me) = crate::desk_port::bench::vault(&[0x5cu8; 16], "judge");
        let mut sh = Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
        crate::action::start(&mut sh);
        let first = galeed_cli::chain::ROWS[0].id;
        let registry = crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address");
        sh.commit_settings(|s| s.put_write(first, registry, 7, vec!["http://127.0.0.1:9/".to_string()])).expect("the first chain");
        sh.door_sync();
        for args in [vec![], vec![(n::O_CHAIN, first.to_string())], vec![(n::O_RPC, String::new())], vec![(n::O_CLEAR, "off".to_string())]] {
            let body = match apply(&mut sh, Ask { verb: n::A_ENDPOINTS_SET.to_string(), args: args.iter().map(|(f, v)| (f.to_string(), v.clone())).collect() }) {
                crate::action::Applied::Desk(Reply::Answer { body }) => body,
                other => panic!("answered at once: {other:?}"),
            };
            let disk = crate::settings::Settings::read(sh.home.as_ref().unwrap()).unwrap();
            assert!(body.get(n::K_OK) == Some(&Value::Bool(false)) && body.get(n::K_DETAIL).and_then(Value::as_str).is_some_and(|d| d.starts_with("E_ARGS")), "{args:?}: {body:?}");
            assert_eq!(disk.chain(first).map(|c| c.nodes.clone()), Some(vec!["http://127.0.0.1:9/".to_string()]), "victim: a judge whose draws are all refused after a command that gave no node ({args:?})");
        }
    }

    #[test]
    fn clearing_the_nodes_through_the_door_clears_that_chain_alone() {
        let (first, added) = (galeed_cli::chain::ROWS[0].id, galeed_cli::names::OP_MAINNET);
        for (tag, gone, kept) in [(0x5eu8, added, first), (0x5f, first, added)] {
            let (_turn, _data, _me) = crate::desk_port::bench::vault(&[tag; 16], "judge");
            let mut sh = Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
            crate::action::start(&mut sh);
            let registry = crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address");
            sh.commit_settings(|s| s.put_write(first, registry, 7, vec!["http://127.0.0.1:9/".to_string()])).expect("the first chain");
            sh.commit_settings(|s| s.put_chain(galeed_seal::ground::Chain { nodes: vec!["http://127.0.0.1:8/".to_string()], ..galeed_seal::ground::Chain::new(added, galeed_seal::ground::Standing::Earlier, registry.0, 0) })).expect("the added chain");
            sh.door_sync();
            let was = sh.settings.chain(kept).map(|c| c.nodes.clone());
            let body = match apply(&mut sh, Ask { verb: n::A_ENDPOINTS_SET.to_string(), args: vec![(n::O_CHAIN.to_string(), gone.to_string()), (n::O_CLEAR.to_string(), galeed_cli::cmd::ON.to_string())] }) {
                crate::action::Applied::Desk(Reply::Answer { body }) => body,
                other => panic!("answered at once: {other:?}"),
            };
            let disk = crate::settings::Settings::read(sh.home.as_ref().unwrap()).unwrap();
            assert_eq!(body.get(n::K_OK), Some(&Value::Bool(true)), "{body:?}");
            assert_eq!((disk.chain(kept).map(|c| c.nodes.clone()), disk.chain(gone).map(|c| c.nodes.len())), (was, Some(0)), "victim: one who empties {gone} and loses the nodes of {kept}: {body:?}");
        }
    }

    #[test]
    fn an_estimate_only_ask_is_not_a_send_and_passes_the_queue_only_door() {
        let est = |v: &str| Ask { verb: n::P_ENGAGE_VERB.to_string(), args: vec![(n::O_ESTIMATE.to_string(), v.to_string())] };
        assert!(estimates(&est("on")));
        assert!(!estimates(&est("off")));
        assert!(!estimates(&Ask { verb: n::P_ENGAGE_VERB.to_string(), args: Vec::new() }));
        assert_eq!(way(n::P_ENGAGE_VERB), Some(Way::Send), "the verb itself sends");
        for v in n::A_MSG_SIGNED {
            assert_eq!(way(v), Some(Way::Send), "{v}: signed in the judge's name, so queue only holds it back");
        }
        for v in [n::A_MSG_LINES, n::A_MSG_LIST, n::A_MSG_INBOX, n::A_MSG_STATUS, n::A_EV_LIST, n::A_EV_SAVE] {
            assert_eq!(way(v), Some(Way::Run), "{v}: a read is answered");
        }
        assert_eq!(way(n::A_EV_ADD), Some(Way::Send), "adding evidence commits on chain and tells the group in the judge's name");
    }
}

pub fn home_arg(mut argv: Vec<std::ffi::OsString>) -> Vec<std::ffi::OsString> {
    let flag = format!("{}{}", galeed_cli::names::OPTION_PREFIX, galeed_cli::names::O_HOME);
    let Some(at) = argv.iter().position(|a| a.to_str() == Some(flag.as_str())).map(|i| i + 1).filter(|i| *i < argv.len()) else { return argv };
    if let Some(open) = open_home_for(std::path::Path::new(&argv[at])) {
        argv[at] = open.into_os_string();
    }
    argv
}

fn open_home_for(given: &std::path::Path) -> Option<std::path::PathBuf> {
    let (machine, _) = galeed_os::machine::here().ok()?;
    let data = galeed_os::data_dir().ok()?;
    let same = |a: &std::path::Path, b: &std::path::Path| std::fs::canonicalize(a).ok().zip(std::fs::canonicalize(b).ok()).is_some_and(|(x, y)| x == y);
    if !(same(given, &machine) || same(given, &data) || galeed_os::user_home().is_some_and(|u| same(given, &u))) {
        return None;
    }
    let dirs = |at: &std::path::Path| -> Vec<std::path::PathBuf> { std::fs::read_dir(at).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default() };
    let homes: Vec<std::path::PathBuf> = dirs(&machine).iter().flat_map(|d| dirs(d)).collect();
    let served = homes.iter().find(|home| galeed_os::door::connect(&galeed_glue::door::place(&machine, home)).is_ok());
    served.or_else(|| homes.iter().find(|home| a_window_stands_on(home))).cloned()
}

fn a_window_stands_on(home: &std::path::Path) -> bool {
    let mut o = galeed_os::Options::new();
    o.read(true).write(true);
    galeed_os::LockFile::open(&o, &galeed_seal::writer::window_path(home)).is_ok_and(|f| !galeed_os::lock_now(f.file()))
}

#[cfg(test)]
mod office_tests {
    use super::*;
    use crate::roles::Role;

    fn as_of(sh: &Shell) -> Option<String> {
        filled(sh).into_iter().find(|(f, _)| *f == n::O_AS).map(|(_, k)| k)
    }

    fn open_on(entropy: &[u8], seat: &'static str) -> (std::sync::MutexGuard<'static, ()>, std::path::PathBuf, String, Shell) {
        let (turn, data, me) = crate::desk_port::bench::vault(entropy, seat);
        let mut sh = Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
        crate::action::start(&mut sh);
        let role = Role::ALL.into_iter().find(|r| r.as_str() == seat).expect("a seat");
        let _ = crate::action::apply(&mut sh, crate::action::Action::SwitchRole { to: role });
        let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while sh.tasks.in_flight(crate::task::Kind::Seat) && std::time::Instant::now() < until {
            let _ = sh.drain();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let _ = sh.drain();
        crate::deskcore::deskwin::follow(&mut sh);
        assert_eq!(sh.desk.key(), Some(me.as_str()), "{seat}: the open desk works as its key");
        assert_eq!(as_of(&sh).as_deref(), Some(me.as_str()), "{seat}: the door names it");
        (turn, data, me, sh)
    }

    fn landed(sh: &mut Shell) {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
        for _ in 0..3 {
            crate::deskcore::deskwin::follow(sh);
            while sh.tasks.in_flight(crate::task::Kind::Seat) && std::time::Instant::now() < until {
                let _ = sh.drain();
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let _ = sh.drain();
        }
        crate::deskcore::deskwin::follow(sh);
    }

    fn standing(sh: &Shell) -> (Option<String>, Option<String>) {
        let held = sh.identities.as_ref().and_then(crate::identity::now_row).map(|(r, _)| r.id);
        let listed = crate::register::view().ok().as_ref().and_then(crate::identity::now_row).map(|(r, _)| r.id);
        (held, listed)
    }

    #[test]
    fn a_ledger_the_desk_found_forked_holds_every_anchor_as_it_holds_every_write() {
        let (_turn, _data, _me, sh) = open_on(&[0x5a; 16], "judge");
        let account = sh.desk.account().expect("the open desk has an account");
        assert!(crate::onchain::broken_gate(&sh).is_ok(), "no report, no lock");
        let report = Value::Obj(vec![("label".to_string(), Value::Str(galeed::audit::LABEL_BROKEN_CHAIN.to_string()))]);
        crate::audit::keep(&sh.desk.data, &account, &report).expect("the report is kept");
        assert!(!sh.broken(), "the shell's own reconciliation never ran: only the desk's audit found the fork");
        let held = sh.may_anchor().expect_err("a forked ledger is anchored");
        assert_eq!(held.which(), Some(crate::fault::Known::Broken), "{held:?}");
        assert!(crate::audit::write_blocked_at(&sh.desk.data, &account).is_some(), "the one judgment a write through the door asks");
        crate::audit::keep(&sh.desk.data, &account, &Value::Obj(Vec::new())).expect("the report is kept");
        assert!(crate::onchain::broken_gate(&sh).is_ok(), "the lock goes with the fork");
    }

    fn answered(sh: &mut Shell, id: u64) -> (Reply, std::time::Duration) {
        let began = std::time::Instant::now();
        let mut worst = std::time::Duration::ZERO;
        loop {
            let at = std::time::Instant::now();
            let got = sh.drain_at(0.0);
            let reply = super::landed(sh, id, &got);
            worst = worst.max(at.elapsed());
            if let Some(r) = reply {
                return (r, worst);
            }
            assert!(began.elapsed() < std::time::Duration::from_secs(40), "answered in time");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn what_the_command_line_asks_of_an_open_desk_is_asked_of_the_chain_behind_its_window() {
        use crate::action::{Action, Applied};
        use crate::window::desk_window::genesis_tests::{holding_node, AWAY, HELD};
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let (_turn, _data, _me) = crate::desk_port::bench::vault(&[0x4fu8; 16], "judge");
        let mut sh = Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
        crate::action::start(&mut sh);
        let (node, asked) = holding_node();
        sh.commit_settings(|s| s.put_chain(galeed_seal::ground::Chain { nodes: vec![node], ..galeed_seal::ground::Chain::new(AWAY, galeed_seal::ground::Standing::Earlier, [0x77; 20], 0) })).expect("one more network");
        let later_of = |got: Applied, began: std::time::Instant| match got {
            Applied::DeskLater(id) if began.elapsed() < HELD / 2 => id,
            other => panic!("victim: a window that stops while the command line's question is answered: {other:?} after {:?}", began.elapsed()),
        };
        let mut start = || {
            let began = std::time::Instant::now();
            let got = crate::action::apply(&mut sh, Action::Genesis { statement: "through the door".into() });
            let id = later_of(later(&mut sh, got), began);
            answered(&mut sh, id)
        };
        let (first, worst) = start();
        assert!(matches!(&first, Reply::Refused { code, .. } if code == crate::fault::Known::Unreachable.as_str()), "a network not asked: refused by name once: {first:?}");
        assert!(worst < HELD / 2, "no turn of the window waits: {worst:?}");
        let (second, _) = start();
        assert!(matches!(&second, Reply::Answer { body } if body.get(n::K_OK) == Some(&Value::Bool(true))), "asked again: started, with the answer the door has always given: {second:?}");
        assert!(sh.rooted, "the ledger stands");
        let before = asked.load(std::sync::atomic::Ordering::SeqCst);
        let began = std::time::Instant::now();
        let ask = Ask { verb: n::A_AUDIT_BASIS.to_string(), args: vec![(n::O_CHAIN.to_string(), AWAY.to_string()), (n::O_REGISTRY.to_string(), format!("0x{}", "78".repeat(20))), (n::O_START_BLOCK.to_string(), "0".to_string())] };
        let got = apply(&mut sh, ask);
        if galeed_cli::chain::FIXED {
            assert!(matches!(&got, Applied::Desk(Reply::Answer { body }) if body.get(n::K_TOKEN).and_then(Value::as_str) == Some(galeed_cli::chain::R_NETWORK_FIXED)), "a product whose network is fixed changes no registry: {got:?}");
            return;
        }
        let id = later_of(got, began);
        let (reply, worst) = answered(&mut sh, id);
        assert!(matches!(&reply, Reply::Answer { body } if body.get(n::K_OK) == Some(&Value::Bool(false))), "a registry no node vouched for is not kept: {reply:?}");
        assert!(worst < HELD / 2 && asked.load(std::sync::atomic::Ordering::SeqCst) > before, "asked, and behind the window: {worst:?}");
        assert!(!sh.settings.chain(AWAY).is_some_and(|c| c.registry == [0x78; 20]), "nothing written");
    }

    #[test]
    fn a_key_change_landed_on_an_open_desk_is_the_key_the_next_write_signs_with() {
        for (entropy, seat, role, scalar) in [([7u8; 16], "judge", Role::Judge, 0x71u8), ([8u8; 16], "guild", Role::Guild, 0x72), ([9u8; 16], "verifier", Role::Verifier, 0x73)] {
            for (form, form_b, after) in [("A", false, false), ("B", true, false), ("C", false, true)] {
                let (_turn, data, me, mut sh) = open_on(&entropy, seat);
                let held = sh.identities.as_ref().and_then(crate::identity::now_row).map(|(r, _)| r.id).expect("the row held");
                let back = || crate::register::change(|reg| crate::identity::switch(reg, &held, role)).expect("switched back to the identity held");
                let to = if form_b {
                    let port = galeed_cli::vault_own::port();
                    let to = port.add_existing(&[scalar; 32], seat, "next", 2).expect("the new key comes in");
                    back();
                    port.mark_retired(&me, &to).expect("lands");
                    to
                } else {
                    let k = crate::key::Secret::take([scalar; 32]).expect("a key");
                    let to = crate::register::change(|reg| crate::identity::add_existing(reg, &k, role, true, "next")).expect("comes in").address(role).expect("the seat").hex();
                    if !after {
                        back();
                    }
                    let household = crate::account::root_of(&data, &me);
                    crate::moves::settle_landed(&data, &household, &me, &to).expect("lands");
                    if after {
                        back();
                    }
                    to
                };
                let before = sh.desk.context_gen;
                for _ in 0..100 {
                    crate::deskcore::deskwin::follow(&mut sh);
                }
                assert_eq!(standing(&sh), (Some(held.clone()), Some(held.clone())), "{seat} {form}: the same identity, on the window and in the register");
                assert_eq!(sh.desk.key(), Some(to.as_str()), "{seat} {form}: the desk works as the key in office");
                assert_eq!(as_of(&sh).as_deref(), Some(to.as_str()), "{seat} {form}: the door's --as is the new key");
                assert_eq!(sh.anchor.map(|a| a.hex()).as_deref(), Some(to.as_str()), "{seat} {form}: the family's anchor too");
                assert_eq!(sh.desk.context_gen - before, 1, "{seat} {form}: changed once over a hundred frames");
                let signed = crate::publish::key_for(&data, &sh.desk.signer().expect("a signer"), crate::publish::Effect::Write).expect("the write gate lets it sign");
                assert_eq!(galeed::hexform::encode(&signed.address()), to, "{seat} {form}: signed by the new key");
                match crate::publish::key_for(&data, &crate::account::Signer::of(&data, &me), crate::publish::Effect::Write) {
                    Err(r) => assert_eq!(r.name(), crate::lang::with_detail(galeed_cli::names::R_KEY_RETIRED, &me), "{seat} {form}"),
                    Ok(_) => panic!("{seat} {form}: the old key's write signed"),
                }
            }
        }
    }

    #[test]
    fn a_key_added_on_an_open_desk_is_followed_whole_and_switched_back_by_hand() {
        let (_turn, _data, me, mut sh) = open_on(&[7u8; 16], "judge");
        let held = sh.identities.as_ref().and_then(crate::identity::now_row).map(|(r, _)| r.id).expect("the row held");
        let to = galeed_cli::vault_own::port().add_words(&[0x21u8; 16], "judge", "next", 2).expect("the new key comes in");
        let made = crate::register::view().ok().as_ref().and_then(crate::identity::now_row).map(|(r, _)| r.id).expect("the register names the new identity");
        assert_ne!(made, held, "the add made its own identity current");
        landed(&mut sh);
        assert_eq!(standing(&sh), (Some(made.clone()), Some(made.clone())), "followed whole: the window and the register on the new identity");
        assert_eq!(as_of(&sh).as_deref(), Some(to.as_str()), "the desk works as the new key");
        let _ = crate::action::apply(&mut sh, crate::action::Action::SwitchIdentity { id: held.clone() });
        landed(&mut sh);
        assert_eq!(standing(&sh), (Some(held.clone()), Some(held)), "switched back by hand: both on the identity it stood on");
        assert_eq!(as_of(&sh).as_deref(), Some(me.as_str()), "the desk works as the old key again");
    }

    #[test]
    fn address_book_commands_one_after_another_through_the_desk_answer_as_they_do_run_directly() {
        let was = format!("0x{}", "a7".repeat(20));
        let moved = format!("0x{}", "b8".repeat(20));
        let steps: Vec<(&str, Vec<(&str, String)>)> = vec![
            (n::A_ADDRBOOK_ADD, vec![(n::O_ADDRESS, was.clone()), (n::O_LABEL, "one".into())]),
            (n::A_ADDRBOOK_LIST, Vec::new()),
            (n::A_ADDRBOOK_RENAME, vec![(n::O_ADDRESS, was.clone()), (n::O_LABEL, "two".into())]),
            (n::A_ADDRBOOK_READDRESS, vec![(n::O_ADDRESS, was), (n::O_TO, moved.clone())]),
            (n::A_ADDRBOOK_LIST, Vec::new()),
            (n::A_ADDRBOOK_REMOVE, vec![(n::O_ADDRESS, moved)]),
            (n::A_ADDRBOOK_LIST, Vec::new()),
        ];
        let (_turn, data, me, mut sh) = open_on(&[0x48; 16], "judge");
        let account = crate::account::root_of(&data, &me);
        let mut through = Vec::new();
        for (verb, args) in &steps {
            let ask = Ask { verb: verb.to_string(), args: args.iter().map(|(k, v)| (k.to_string(), v.clone())).collect() };
            let draw = |sh: &Shell| {
                let _ = crate::roster::labels(&data, &account).expect("the page reads the names");
                crate::addrbook::book(&sh.desk, &account)
            };
            draw(&sh);
            let body = match apply(&mut sh, ask) {
                crate::action::Applied::Desk(Reply::Answer { body }) => body,
                crate::action::Applied::DeskLater(id) => {
                    let until = std::time::Instant::now() + std::time::Duration::from_secs(40);
                    loop {
                        std::thread::sleep(std::time::Duration::from_millis(20));
                        draw(&sh);
                        let got = sh.drain_at(0.0);
                        match super::landed(&mut sh, id, &got) {
                            Some(Reply::Answer { body }) => break body,
                            Some(other) => panic!("{verb}: {other:?}"),
                            None => assert!(std::time::Instant::now() < until, "{verb}: answered in time"),
                        }
                    }
                }
                other => panic!("{verb}: {other:?}"),
            };
            through.push(galeed::json::canonical_text(&body));
        }
        let direct: Vec<String> = steps
            .iter()
            .map(|(verb, args)| {
                let args: Vec<(String, String)> = args.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
                let fill = super::filled(&sh);
                let body = std::thread::scope(|s| s.spawn(move || galeed_cli::desk_own::run_in(verb, &args, &fill)).join()).expect("run directly");
                galeed::json::canonical_text(&body)
            })
            .collect();
        assert_eq!(through, direct, "victim: a script renaming then moving a contact through an open desk, each step answered ok and the rename lost");
        assert!(through[3].contains("\"two\"") && through[5].contains("\"ok\":true") && !through[6].contains("two"), "{through:?}");
    }

    #[test]
    fn a_register_changed_on_another_thread_is_followed() {
        let (_turn, data, me, mut sh) = open_on(&[7u8; 16], "judge");
        let held = sh.identities.as_ref().and_then(crate::identity::now_row).map(|(r, _)| r.id).expect("the row held");
        let (d, m, h) = (data.clone(), me.clone(), held.clone());
        let to = std::thread::scope(|scope| scope.spawn(move || {
            let k = crate::key::Secret::take([0x71u8; 32]).expect("a key");
            let to = crate::register::change(|reg| crate::identity::add_existing(reg, &k, Role::Judge, true, "next")).expect("comes in").address(Role::Judge).expect("the seat").hex();
            crate::register::change(|reg| crate::identity::switch(reg, &h, Role::Judge)).expect("switched back");
            let household = crate::account::root_of(&d, &m);
            crate::moves::settle_landed(&d, &household, &m, &to).expect("lands");
            to
        })
        .join())
        .expect("the other thread");
        for _ in 0..100 {
            crate::deskcore::deskwin::follow(&mut sh);
        }
        assert_eq!(sh.desk.key(), Some(to.as_str()), "the key in office changed on another thread: the desk works as it");
        assert_eq!(as_of(&sh).as_deref(), Some(to.as_str()), "the door's --as is the new key");
        drop(sh);
        drop(_turn);
        let (_turn, _data, _me, mut sh) = open_on(&[7u8; 16], "judge");
        let held = sh.identities.as_ref().and_then(crate::identity::now_row).map(|(r, _)| r.id).expect("the row held");
        let h = held.clone();
        std::thread::scope(|scope| scope.spawn(move || crate::register::change(|reg| crate::identity::switch(reg, &h, Role::Guild)).map(|_| ())).join()).expect("the other thread").expect("the seat switched");
        landed(&mut sh);
        assert_eq!(sh.desk.seat, "guild", "the seat switched on another thread: the desk on the guild seat");
        drop(sh);
        drop(_turn);
        let (_turn, _data, _me, mut sh) = open_on(&[7u8; 16], "judge");
        let held = sh.identities.as_ref().and_then(crate::identity::now_row).map(|(r, _)| r.id).expect("the row held");
        let to = std::thread::scope(|scope| scope.spawn(|| galeed_cli::vault_own::port().add_words(&[0x21u8; 16], "judge", "next", 2)).join()).expect("the other thread").expect("the new key comes in");
        landed(&mut sh);
        let (window, listed) = standing(&sh);
        assert!(window.is_some() && window == listed && window != Some(held), "a new identity made current on another thread: the window on it");
        assert_eq!(as_of(&sh).as_deref(), Some(to.as_str()), "the desk works as the new identity's key");
    }

    #[test]
    fn words_a_command_brings_in_leave_the_open_window_on_the_seat_it_was_on() {
        let (_turn, _data, _me, mut sh) = open_on(&[8u8; 16], "guild");
        let was = standing(&sh).0;
        std::thread::scope(|scope| scope.spawn(|| galeed_cli::vault_own::port().add_words(&[0x22u8; 16], "guild", "two", 2)).join()).expect("the other thread").expect("the words come in");
        landed(&mut sh);
        let (window, listed) = standing(&sh);
        assert!(window.is_some() && window == listed && window != was, "the window is on the new identity");
        let ask = Ask { verb: n::A_SEAT_OPEN.to_string(), args: vec![(n::O_SEAT.to_string(), "judge".to_string())] };
        let body = match apply(&mut sh, ask) {
            crate::action::Applied::Desk(Reply::Answer { body }) => body,
            other => panic!("answered at once: {other:?}"),
        };
        let said = |k: &str| body.get(k).and_then(Value::as_str);
        assert_eq!((said(n::K_REASON), said(n::K_SEAT)), (Some(galeed_cli::codes::Reason::Seat.as_str()), Some("guild")), "victim: a guild whose window is put on the judge seat by an import: {body:?}");
    }

    #[test]
    fn a_seat_switched_by_another_process_is_followed_and_not_put_back() {
        let (_turn, _data, _me, mut sh) = open_on(&[7u8; 16], "judge");
        let held = sh.identities.as_ref().and_then(crate::identity::now_row).map(|(r, _)| r.id).expect("the row held");
        crate::register::change(|reg| crate::identity::switch(reg, &held, Role::Guild)).expect("another process switches the seat");
        landed(&mut sh);
        let seat_of = |r: Option<&crate::identity::Registry>| r.and_then(crate::identity::now_row).map(|(row, seat)| (row.id, seat));
        let listed = crate::register::view().ok();
        assert_eq!(seat_of(listed.as_ref()), Some((held.clone(), Role::Guild)), "the register stays where the writer put it");
        assert_eq!(seat_of(sh.identities.as_ref()), Some((held, Role::Guild)), "the window followed it to the guild seat");
        assert_eq!(sh.desk.seat, "guild", "the desk on the guild seat");
    }

    #[test]
    fn an_identity_is_named_by_any_of_its_seats_addresses() {
        let (_turn, _data, me, sh) = open_on(&[8u8; 16], "guild");
        let held = sh.identities.as_ref().and_then(crate::identity::now_row).map(|(r, _)| r.id).expect("the row held");
        assert_ne!(held, me, "the identity's name is not the guild seat's address");
        assert_eq!(crate::cli_family::identity_named(&me), held, "the guild seat's address names the identity");
        assert_eq!(crate::cli_family::identity_named(&me.to_ascii_uppercase().replace("0X", "0x")), held, "in any case");
        assert_eq!(crate::cli_family::identity_named(&held), held, "its name names it");
        let stranger = "0x00000000000000000000000000000000000000c1";
        assert_eq!(crate::cli_family::identity_named(stranger), stranger, "an address the register does not hold, as given");
    }

    #[test]
    fn a_register_that_does_not_read_is_said_once() {
        let (_turn, _data, _me, mut sh) = open_on(&[7u8; 16], "judge");
        let at = crate::register::path().expect("the register's place");
        std::fs::write(&at, b"not a register").expect("written over");
        let before = sh.faults.len();
        for _ in 0..10 {
            crate::deskcore::deskwin::follow(&mut sh);
        }
        assert_eq!(sh.faults.len() - before, 1, "said once: {:?}", &sh.faults[before..]);
    }

    #[test]
    fn a_write_while_the_key_could_not_follow_is_answered_busy() {
        let (_turn, data, me, mut sh) = open_on(&[7u8; 16], "guild");
        sh.desk.worker.hold_for_test(crate::desk_task::Kind::Signed);
        let k = crate::key::Secret::take([0x74; 32]).expect("a key");
        let held = sh.identities.as_ref().and_then(crate::identity::now_row).map(|(r, _)| r.id).expect("the row held");
        let to = crate::register::change(|reg| crate::identity::add_existing(reg, &k, Role::Guild, true, "next")).expect("comes in").address(Role::Guild).expect("the seat").hex();
        crate::register::change(|reg| crate::identity::switch(reg, &held, Role::Guild)).expect("switched back");
        crate::moves::settle_landed(&data, &crate::account::root_of(&data, &me), &me, &to).expect("lands");
        let verb = galeed_cli::desk_own::home_verbs().into_iter().map(|(v, _)| v).find(|v| galeed_cli::desk_own::writes_home(v) && !crate::cli_app::presses(v)).expect("a writing verb run as the command line runs it");
        match apply(&mut sh, Ask { verb: verb.to_string(), args: Vec::new() }) {
            crate::action::Applied::Desk(Reply::Answer { body }) => assert_eq!(body, crate::cli_app::ruled(&crate::actions::Refusal::Busy.name()), "{verb}"),
            _ => panic!("{verb}: not answered busy"),
        }
        assert!(sh.desk.door_runs.waiting.is_empty(), "nothing started under the old key");
        assert_eq!(sh.desk.key(), Some(me.as_str()), "the job still runs: the old key held");
        sh.desk.worker = crate::work::Worker::default();
        crate::deskcore::deskwin::follow(&mut sh);
        assert_eq!(as_of(&sh).as_deref(), Some(to.as_str()), "the job gone: the next frame works as the new key");
    }
}
