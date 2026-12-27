use crate::action::{Action, Applied};
use crate::task::Kind;
use galeed::json::Value;
use galeed_cli::cmd::{self, Misuse, Opts, Verb};
use galeed_cli::codes::Reason;
use galeed_cli::names as n;

pub const VERBS: [&str; 39] = [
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
    n::A_FACE_CONSENT,
    n::A_REST_MODE,
    n::A_REST_ADD,
    n::A_REST_REMOVE,
    n::A_LOG_INDEX_ADD,
    n::A_LOG_INDEX_REMOVE,
    n::A_LOG_ASKS,
    n::A_CHAIN_LIST,
    n::A_CHAIN_TEST,
    n::A_CHAIN_REMOVE,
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

pub fn entered_first(verb: &str, o: &Opts) -> Option<Result<crate::roles::Role, Misuse>> {
    (verb == n::A_SEAT_OPEN).then(|| seat_of(o))
}

pub struct Unsigned {
    pub answer: Value,
    pub was_open: bool,
}

pub fn opened_unsigned(verb: &str, o: &Opts, shell: &crate::shell::Shell) -> Option<Unsigned> {
    let seat = seat_of(o).ok().filter(|s| verb == n::A_SEAT_OPEN && *s != crate::roles::Role::Judge)?;
    let done = crate::register::now_row_listed().and_then(|now| {
        let addr = now.and_then(|(row, _)| row.address(seat)).ok_or_else(|| crate::fault::Fault::known(crate::fault::Known::NoIdentity, seat.as_str().to_string()))?;
        let was_open = crate::desk_port::opened_unsigned(&addr.hex()).unwrap_or(false);
        crate::desk_port::open_unsigned(&addr.hex()).map(|()| was_open)
    });
    Some(match done {
        Ok(was_open) => Unsigned { answer: done_answer(verb, shell, "Opened"), was_open },
        Err(f) => Unsigned { answer: answer_of(verb, shell, &Applied::Trouble(f)), was_open: false },
    })
}

fn said_chain(o: &Opts) -> Result<String, Misuse> {
    match o.get(n::O_CHAIN) {
        Some(c) => Ok(cmd::text(c)?.trim().to_string()),
        None => Ok(String::new()),
    }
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
        n::A_AUDIT_EVERY => Action::SetAuditEvery { secs: int(n::O_SECS)? },
        n::A_AUTO_ANCHOR => Action::SetAutoAnchor { on: o.on(n::O_AUTO)? },
        n::A_ANCHOR_ESTIMATE => Action::EstimateGas { count: 0 },
        n::A_ANCHOR_RESUME => Action::Resume,
        n::A_ANCHOR_BUMP => Action::BumpFee { tx: text(n::O_TX)?, cap: int(n::O_CAP)? },
        n::A_QUEUE_ENTRY => Action::QueueEntry { id: text(n::O_ENTRY)? },
        n::A_ZONE_SET => {
            let z = text(n::O_ZONE)?;
            Action::SetZone { zone: crate::when::Zone::parse(&z).ok_or_else(|| Misuse::flag(n::O_ZONE, galeed_cli::out::Said::OneOf))? }
        }
        n::A_TAIL_CHECK => Action::CheckTail { every: false },
        n::A_TAKE_WRITER => Action::TakeWriter,
        n::A_CLI_PATH => match o.get(n::O_OPEN) {
            Some(_) => Action::SetCliPath { on: o.on(n::O_OPEN)? },
            None => Action::ReadCliPath,
        },
        n::A_PROXY_SET => Action::SetProxy { choice: text(n::O_WAY)? },
        n::A_REST_MODE => Action::SetRestMode { on: o.on(n::O_STATE)? },
        n::A_REST_ADD => Action::AddRest {
            chain: said_chain(o)?,
            base: text(n::O_BASE)?,
            key: match o.get(n::O_REST_KEY_FILE) {
                Some(f) => crate::secret::Secret::of(String::from_utf8_lossy(galeed::cryptox::file_secret(&cmd::secret_file(f)?)).trim()),
                None => crate::secret::Secret::of(""),
            },
        },
        n::A_REST_REMOVE => Action::RemoveRest { chain: said_chain(o)?, base: text(n::O_BASE)? },
        n::A_LOG_INDEX_ADD => Action::AddLogIndex { chain: said_chain(o)?, url: text(n::O_URL)? },
        n::A_LOG_INDEX_REMOVE => Action::RemoveLogIndex { chain: said_chain(o)?, url: text(n::O_URL)? },
        n::A_LOG_ASKS => Action::SetLogAsks { n: int(n::O_ASKS)? },
        n::A_CHAIN_LIST => Action::ListChains,
        n::A_CHAIN_TEST => {
            let c = chain_cells(o)?;
            let at = |i: usize| c.get(i).cloned().unwrap_or_default();
            let k = crate::chainpages::CONTRACTS;
            Action::CheckChain { name: at(crate::chainpages::NAME), chain: at(crate::chainpages::CHAIN), from_block: at(crate::chainpages::FROM), nodes: at(crate::chainpages::NODES), rest: String::new(), log_indexes: at(crate::chainpages::INDEXES), registry: at(k), revocations: String::new(), book: at(k + 1) }
        }
        n::A_CHAIN_REMOVE => Action::RemoveChain { chain: text(n::O_CHAIN)? },
        n::A_FACE_CONSENT => {
            let role = text(n::O_ROLE)?.trim().to_string();
            if !n::CONSENT_ROLES.contains(&role.as_str()) {
                return Err(Misuse::flag(n::O_ROLE, galeed_cli::out::Said::OneOf));
            }
            Action::FaceConsent { identity: text(n::O_IDENTITY)?, role, pin: pin()? }
        }
        _ => return Err(Misuse::new(Reason::Args, galeed_cli::out::Subject::Program, galeed_cli::out::Said::NotAVerb)),
    })
}

pub fn chain_cells(o: &Opts) -> Result<Vec<String>, Misuse> {
    let text = |name: &'static str| -> Result<Option<String>, Misuse> { o.get(name).map(|v| cmd::text(v).map(|t| t.trim().to_string())).transpose() };
    if let Some(p) = text(n::O_PRESET)? {
        if o.get(n::O_CHAIN).is_some() {
            return Err(Misuse::flags(&[n::O_PRESET, n::O_CHAIN], galeed_cli::out::Said::AtMostOne));
        }
        let d = crate::deploy::of_kind(crate::deploy::Kind::Preset).find(|d| d.name == p).ok_or_else(|| Misuse::flag(n::O_PRESET, galeed_cli::out::Said::OneOf))?;
        return Ok(crate::own::preset_cells(d));
    }
    let chain = text(n::O_CHAIN)?.unwrap_or_default();
    let id = chain.parse::<u64>().ok();
    let mut nodes: Vec<String> = Vec::new();
    for e in o.many(n::O_ENDPOINT) {
        let e = cmd::text(e)?.trim().to_string();
        let url = match e.split_once('=') {
            Some((c, u)) if c.chars().all(|x| x.is_ascii_digit()) => {
                if Some(c.parse::<u64>().unwrap_or(0)) != id {
                    return Err(Misuse::flag(n::O_ENDPOINT, galeed_cli::out::Said::NotShape));
                }
                u.to_string()
            }
            _ => e,
        };
        nodes.push(url);
    }
    let tabled = crate::deploy::KNOWN.iter().find(|d| Some(d.chain_id) == id && o.get(n::O_REGISTRY).is_none()).map(|d| d.from_block.to_string());
    let mut cells = vec![text(n::O_NAME)?.unwrap_or_default(), chain, text(n::O_FROM_BLOCK)?.or(tabled).unwrap_or_default(), nodes.join("\n"), String::new(), String::new()];
    cells.push(text(n::O_REGISTRY)?.unwrap_or_else(|| crate::own::prefilled(crate::own::Contract::Registry, id)));
    cells.push(text(n::O_BOOK_ADDRESS)?.unwrap_or_else(|| crate::own::prefilled(crate::own::Contract::Book, id)));
    cells[crate::chainpages::INDEXES] = crate::own::index_prefilled(&cells);
    Ok(cells)
}

fn verdicts_face(v: &crate::own::Verdicts) -> Value {
    Value::Arr(
        v.iter()
            .map(|(k, x)| {
                let mut m = vec![(n::K_CONTRACT, cmd::s(k.word())), (n::K_VERDICT, cmd::s(crate::own::verdict_kind(x)))];
                if let Some(c) = crate::own::served_chain(x) {
                    m.push((n::K_SERVED, Value::Int(c)));
                }
                cmd::obj(m)
            })
            .collect(),
    )
}

pub fn chains_face(shell: &crate::shell::Shell) -> Value {
    let standing = |c: &galeed_seal::ground::Chain| match c.standing {
        galeed_seal::ground::Standing::Write => "first",
        galeed_seal::ground::Standing::Earlier => "added",
        galeed_seal::ground::Standing::Watch => "adding",
    };
    Value::Arr(
        shell
            .settings
            .chains
            .iter()
            .map(|c| {
                let mut m = vec![
                    (n::K_CHAIN, Value::Int(c.chain_id)),
                    (n::K_NAME, c.name.as_deref().map_or(Value::Null, cmd::s)),
                    (n::K_STANDING, cmd::s(standing(c))),
                    (n::K_REGISTRY, cmd::s(&galeed::hexform::encode(&c.registry))),
                    (n::K_BOOK, crate::own::Contract::Book.at(c).map_or(Value::Null, |b| cmd::s(&galeed::hexform::encode(&b)))),
                    (n::K_NODES, Value::Arr(c.nodes.iter().map(|u| cmd::s(u)).collect())),
                    (n::K_LOG_INDEXES, Value::Arr(c.log_indexes.iter().map(|u| cmd::s(&galeed_net::sayable(u))).collect())),
                    (n::K_LOG_INDEXES_IDLE, Value::Arr(c.log_indexes.iter().filter(|u| !crate::chainx::log_index_in_use(c, u)).map(|u| cmd::s(&galeed_net::sayable(u))).collect())),
                ];
                if let Some((_, v)) = shell.chain_reads.iter().find(|(x, _)| *x == c.chain_id) {
                    m.push((n::K_CONTRACTS, verdicts_face(v)));
                }
                cmd::obj(m)
            })
            .collect(),
    )
}

fn judged_face(verb: &str, shell: &crate::shell::Shell) -> Value {
    let Some(j) = shell.chain_check.as_ref() else { return answer_of(verb, shell, &Applied::Trouble(crate::fault::Fault::known(crate::fault::Known::OutcomeLost, crate::task::Kind::ChainCheck.as_str().to_string()))) };
    let chain = j.cells.get(crate::chainpages::CHAIN).and_then(|c| c.trim().parse::<u64>().ok()).unwrap_or(0);
    let mut m = vec![(n::K_CHAIN, Value::Int(chain)), (n::K_CONTRACTS, verdicts_face(&j.each))];
    if let Some(f) = crate::own::check_said(&j.each) {
        let refused = answer_of(verb, shell, &Applied::Trouble(f));
        return match refused {
            Value::Obj(mut r) => {
                r.extend(m.into_iter().map(|(k, v)| (k.to_string(), v)));
                Value::Obj(r)
            }
            other => other,
        };
    }
    m.insert(0, (n::K_OK, Value::Bool(true)));
    cmd::obj(m)
}

pub fn chain_or_home(chain: String, home: Option<u64>) -> Result<String, crate::fault::Fault> {
    if !chain.is_empty() {
        return Ok(chain);
    }
    home.map(|c| c.to_string()).ok_or_else(|| crate::fault::Fault::known(crate::fault::Known::NoChainId, String::new()))
}

pub fn fill(shell: &crate::shell::Shell, a: Action) -> Result<Action, crate::fault::Fault> {
    let home_chain = |chain: String| chain_or_home(chain, shell.settings.chain_id());
    Ok(match a {
        Action::EstimateGas { .. } => Action::EstimateGas { count: crate::onchain::batch_count_here(shell) },
        Action::AddRest { chain, base, key } => Action::AddRest { chain: home_chain(chain)?, base, key },
        Action::RemoveRest { chain, base } => Action::RemoveRest { chain: home_chain(chain)?, base },
        Action::AddLogIndex { chain, url } => Action::AddLogIndex { chain: home_chain(chain)?, url },
        Action::RemoveLogIndex { chain, url } => Action::RemoveLogIndex { chain: home_chain(chain)?, url },
        other => other,
    })
}

pub fn fault_answer(f: &crate::fault::Fault) -> Value {
    let code = f.which().map_or_else(|| f.class().as_str(), |k| k.as_str());
    let (reason, token) = galeed_cli::codes_own::desk_reason(code).map_or((Reason::DeskRule, code), |(r, t)| (r, t.unwrap_or(code)));
    cmd::refused_by(reason, token, vec![(n::K_DETAIL, cmd::s(f.tail_in(crate::lang::Lang::En)))])
}

pub fn answer_of(verb: &str, shell: &crate::shell::Shell, got: &Applied) -> Value {
    let body = answered(verb, shell, got);
    let entry = match got {
        Applied::Queued { id, .. } => Some(id.as_str()),
        Applied::Trouble(f) if f.which() == Some(crate::fault::Known::AlreadyAnchored) => Some(f.tail()),
        _ => None,
    };
    match (verb == n::A_QUEUE_ENTRY, entry, body) {
        (true, Some(id), Value::Obj(mut m)) => {
            m.push((n::K_OWED.to_string(), crate::placing::owed_face(&shell.queue, id, crate::placing::reached(shell))));
            Value::Obj(m)
        }
        (_, _, body) => body,
    }
}

fn answered(verb: &str, shell: &crate::shell::Shell, got: &Applied) -> Value {
    match got {
        Applied::Trouble(f) => fault_answer(f),
        Applied::Refused(k) => cmd::refused_by(Reason::InFlight, crate::fault::Known::InFlight.as_str(), vec![(n::K_DETAIL, cmd::s(k.as_str()))]),
        Applied::Consented { text } => cmd::obj(vec![(n::K_OK, Value::Bool(true)), (n::K_APPLIED, cmd::s("Consented")), (n::K_CONSENT, cmd::s(text))]),
        other => done_answer(verb, shell, &name_of(other)),
    }
}

fn name_of(x: &impl std::fmt::Debug) -> String {
    let name = format!("{x:?}");
    name.split(|c: char| !c.is_alphanumeric()).next().unwrap_or_default().to_string()
}

fn done_answer(verb: &str, shell: &crate::shell::Shell, name: &str) -> Value {
    if verb == n::A_CHAIN_TEST {
        return judged_face(verb, shell);
    }
    let mut m = vec![(n::K_OK, Value::Bool(true)), (n::K_APPLIED, cmd::s(name))];
    if verb == n::A_CHAIN_LIST {
        m.push((n::K_CHAINS, chains_face(shell)));
    }
    match verb {
        n::A_CLI_PATH => {
            use galeed_os::cli_path::State;
            let state = match &shell.cli_path {
                Some(State::On) => "on",
                Some(State::Off) => "off",
                Some(State::Taken(_)) => "taken",
                Some(State::Provided) => "provided",
                Some(State::InstalledWithoutPath) | Some(State::Unsupported(_)) => "unsupported",
                None => "unread",
            };
            m.push((n::K_STATE, cmd::s(state)));
        }
        n::A_ANCHOR_ESTIMATE if name == "Gas" => {
            if let Some((count, gas)) = shell.gas.map(|(n, g)| (shell.gas_lane.as_ref().map_or(n, |(_, ids)| ids.len()), g)) {
                m.push((n::K_COUNT, Value::Int(count as u64)));
                m.push((n::K_GAS, Value::Int(gas)));
            }
            if let Some(f) = shell.fees {
                m.push((n::K_CAP, cmd::s(&f.cap_wei().to_string())));
            }
            if let Some(c) = shell.gas_lane.as_ref().map(|(c, _)| *c).or(shell.settings.chain_id()) {
                m.push((n::K_CHAIN, Value::Int(c)));
            }
        }
        n::A_CHAIN_READ => {
            if let Ok(Some(crate::task::Done::Chain { gas_wei: Some(w), .. })) = shell.chain_reading() {
                m.push((n::K_HAVE, cmd::s(&w.to_string())));
            }
            if let Some(c) = shell.settings.chain_id() {
                m.push((n::K_CHAIN, Value::Int(c)));
            }
        }
        n::A_HOME_MEASURE => {
            if let Some(a) = &shell.archive {
                m.push((n::K_BYTES, Value::Int(a.bytes)));
                m.push((n::K_COUNT, Value::Int(a.items as u64)));
            }
        }
        _ => {}
    }
    cmd::obj(m)
}

fn audit_basis(verb: &'static str, o: &Opts) -> Verb {
    let text = |name: &'static str| -> Result<String, Misuse> { Ok(cmd::text(o.req(name)?)?.to_string()) };
    let (chain, registry, from) = (text(n::O_CHAIN)?, text(n::O_REGISTRY)?, text(n::O_START_BLOCK)?);
    let mut shell = crate::shell::Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
    shell.opened = crate::desk_port::take_opened();
    crate::action::start(&mut shell);
    let _ = wait_out(&mut shell, &mut Vec::new(), |_| true);
    let answer = basis_answer(verb, &mut shell, &chain, &registry, &from);
    let _ = wait_out(&mut shell, &mut Vec::new(), Kind::writes_local);
    Ok(answer)
}

pub fn basis_answer(verb: &str, shell: &mut crate::shell::Shell, chain: &str, registry: &str, from: &str) -> Value {
    let got = crate::action::set_basis_now(shell, chain, registry, from);
    basis_said(verb, shell, got)
}

pub fn basis_said(verb: &str, shell: &crate::shell::Shell, got: Result<u64, crate::fault::Fault>) -> Value {
    match got {
        Ok(_) => done_answer(verb, shell, "Basis"),
        Err(f) => answer_of(verb, shell, &Applied::Trouble(f)),
    }
}

pub fn run(verb: &'static str, o: &Opts) -> Option<Verb> {
    if verb == n::A_AUDIT_BASIS {
        return Some(audit_basis(verb, o));
    }
    if galeed_cli::verbs_own::at_desk(verb) {
        return Some(Ok(galeed_cli::cmd::refused(galeed_cli::codes::Reason::OnDesktop, vec![])));
    }
    let a = match action_of(verb, o)? {
        Ok(a) => a,
        Err(m) => return Some(Err(m)),
    };
    let mut shell = crate::shell::Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
    shell.opened = crate::desk_port::take_opened();
    crate::action::start(&mut shell);
    let faults = shell.faults.len();
    let landed = wait_out(&mut shell, &mut Vec::new(), |_| true);
    let before = shell.settings.role;
    if let Some(to) = entered_first(verb, o) {
        let to = match to {
            Ok(to) => to,
            Err(m) => return Some(Err(m)),
        };
        let unsigned = opened_unsigned(verb, o, &shell);
        if let Some(u) = unsigned.as_ref().filter(|u| refused(&u.answer)) {
            return Some(Ok(seated(u.answer.clone(), &shell)));
        }
        let first = match fill(&shell, Action::SwitchRole { to }) {
            Ok(a) => a,
            Err(f) => return Some(Ok(seated(answer_of(verb, &shell, &Applied::Trouble(f)), &shell))),
        };
        let got = apply_waiting(&mut shell, first, Some(Started { landed: &landed, faults }));
        if shell.settings.role != to {
            return Some(Ok(seated(answer_taken(verb, &shell, &got), &shell)));
        }
        if let Some(u) = unsigned {
            let kept = u.was_open && matches!(got, Taken::Said(Applied::SeatKept(_)));
            return Some(Ok(seated(if kept { answer_taken(verb, &shell, &got) } else { u.answer }, &shell)));
        }
    }
    let a = match fill(&shell, a) {
        Ok(a) => a,
        Err(f) => return Some(Ok(answer_of(verb, &shell, &Applied::Trouble(f)))),
    };
    if verb == n::A_CHAIN_LIST && shell.settings.chains.iter().any(|c| c.standing.anchors()) {
        let _ = apply_waiting(&mut shell, Action::ReadChains, None);
    }
    let got = apply_waiting(&mut shell, a, Some(Started { landed: &landed, faults }));
    let answer = answer_taken(verb, &shell, &got);
    if verb == n::A_TAKE_WRITER && matches!(got, Taken::Said(Applied::Homed { .. })) {
        if shell.unfetched.is_some() && shell.tasks.landed_at(Kind::Fetch).is_none() {
            let _ = apply_waiting(&mut shell, Action::CheckTail { every: false }, None);
        }
        return Some(Ok(crate::cli_build::told_over(answer, shell.unfetched.as_ref())));
    }
    if verb == n::A_SEAT_OPEN && refused(&answer) && shell.settings.role != before {
        let _ = apply_waiting(&mut shell, Action::SwitchRole { to: before }, None);
    }
    let switched = verb == n::A_SEAT_SWITCH && matches!(got, Taken::Said(Applied::Seated(_)));
    Some(Ok(if verb == n::A_SEAT_OPEN || switched { seated(answer, &shell) } else { answer }))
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
    NotYet(String, String),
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
        Ok(done) => match not_yet(done) {
            Some(tx) => Taken::NotYet(name_of(done), tx),
            None => Taken::Done(name_of(done)),
        },
        Err(f) => Taken::Failed(f.clone()),
    })
}

fn not_yet_answer(v: Value, tx: &str) -> Value {
    cmd::with(cmd::refusing(v, Reason::Receipt, None), n::K_TX_HASH, cmd::s(tx))
}

fn not_yet(done: &crate::task::Done) -> Option<String> {
    use crate::task::Done;
    match done {
        Done::Submitted { tx, .. } => Some(tx.clone()),
        Done::Anchored { tx, state, voided: false, .. } if crate::action::receipt_of(state).is_none() => Some(tx.clone()),
        _ => None,
    }
}

fn failed_within(done: &crate::task::Done) -> Option<crate::fault::Fault> {
    use crate::task::Done;
    match done {
        Done::TailChecked { checked } => checked.iter().find_map(|(_, r)| r.as_ref().err().cloned()),
        Done::Anchored { unbumped: Some(f), .. } => Some(f.clone()),
        Done::Anchored { voided: true, tx, .. } => Some(crate::fault::Fault::known(crate::fault::Known::BatchVoided, tx.clone())),
        Done::Anchored { tx, state, .. } if crate::action::receipt_failed(state) => Some(crate::fault::Fault::known(crate::fault::Known::SendFailed, tx.clone())),
        _ => None,
    }
}

pub fn answer_taken(verb: &str, shell: &crate::shell::Shell, t: &Taken) -> Value {
    match t {
        Taken::Said(a) => answer_of(verb, shell, a),
        Taken::Done(name) => done_answer(verb, shell, name),
        Taken::NotYet(name, tx) => not_yet_answer(done_answer(verb, shell, name), tx),
        Taken::Failed(f) => answer_of(verb, shell, &Applied::Trouble(f.clone())),
    }
}

pub struct Started<'a> {
    pub landed: &'a [crate::task::Outcome],
    pub faults: usize,
}

fn wait_out(shell: &mut crate::shell::Shell, kinds: &mut Vec<Kind>, waits: impl Fn(Kind) -> bool) -> Vec<crate::task::Outcome> {
    let mut landed: Vec<crate::task::Outcome> = Vec::new();
    loop {
        for k in shell.tasks.flying() {
            if !kinds.contains(&k) {
                kinds.push(k);
            }
        }
        landed.extend(shell.drain());
        if !shell.tasks.flying().into_iter().any(&waits) {
            return landed;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn answer_from(shell: &mut crate::shell::Shell, kinds: &[crate::task::Kind], landed: &[crate::task::Outcome], faults: usize) -> Taken {
    let mut got: Vec<(crate::task::Kind, Taken)> = kinds.iter().filter_map(|k| taken(shell, *k, landed).map(|t| (*k, t))).collect();
    let mut own = kinds.first().copied();
    let mut followed: Vec<crate::task::Kind> = Vec::new();
    let mine = loop {
        let Some(k) = own.filter(|k| !followed.contains(k)) else { break None };
        followed.push(k);
        let Some(at) = got.iter().position(|(x, _)| *x == k) else { break None };
        match &got[at].1 {
            Taken::Said(Applied::Started(next)) if got.iter().any(|(x, _)| x == next) => own = Some(*next),
            _ => break Some(got.swap_remove(at).1),
        }
    };
    match mine {
        Some(t) => t,
        None => match shell.faults.get(faults..).and_then(|new| new.first()) {
            Some(f) => Taken::Failed(f.clone()),
            None => Taken::Failed(crate::fault::Fault::known(crate::fault::Known::OutcomeLost, kinds.first().map_or("", |k| k.as_str()).to_string())),
        },
    }
}

pub fn out_tx(shell: &crate::shell::Shell) -> Option<String> {
    shell.queue.items.iter().find_map(|q| q.step.awaited().and_then(|(txs, _)| txs.last().cloned()))
}

pub fn resumed(got: Applied) -> Applied {
    match got {
        Applied::Resumed(Ok(())) => Applied::Started(crate::task::Kind::Anchor),
        Applied::Resumed(Err(f)) => Applied::Trouble(f),
        other => other,
    }
}

pub fn apply_waiting(shell: &mut crate::shell::Shell, a: Action, started: Option<Started>) -> Taken {
    let faults = shell.faults.len();
    let resuming = a == Action::Resume;
    let first = resumed(crate::action::apply(shell, a));
    let kind = match first {
        Applied::Started(kind) => kind,
        Applied::Trouble(_) if resuming => match started {
            Some(s) if s.landed.iter().any(|o| o.kind == Kind::Anchor) => return answer_from(shell, &[Kind::Anchor], s.landed, s.faults),
            _ => return Taken::Said(first),
        },
        Applied::Refused(_) => return Taken::Said(first),
        other => {
            let _ = wait_out(shell, &mut Vec::new(), Kind::writes_local);
            return Taken::Said(other);
        }
    };
    let mut kinds = vec![kind];
    let landed = wait_out(shell, &mut kinds, |_| true);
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
        let anchored = |state: &str, voided: bool| Done::Anchored { tx: "0xt".into(), chain: 1, confirmed: true, state: state.into(), sent: 1, dropped: 0, queue: Vec::new(), gas: None, calldata: String::new(), stuck: None, voided, waited: 0, whole: None, unbumped: None };
        assert!(failed_within(&anchored("status 1 · block 9", false)).is_none());
        assert_eq!(failed_within(&anchored("status 0 · block 9", false)).and_then(|f| f.which()), Some(Known::SendFailed));
        assert_eq!(failed_within(&anchored("", true)).and_then(|f| f.which()), Some(Known::BatchVoided));
    }

    #[test]
    fn a_rest_row_without_a_chain_named_goes_to_the_homes_write_chain() {
        let sepolia = galeed_cli::names::SEPOLIA;
        assert_eq!(chain_or_home(String::new(), None).err().and_then(|f| f.which()), Some(Known::NoChainId), "没定链的家具名拒");
        assert_eq!(chain_or_home(String::new(), Some(sepolia)).ok(), Some(sepolia.to_string()), "Sepolia 的家不给 --chain 即这条写入链");
        assert_eq!(chain_or_home("10".into(), Some(sepolia)).ok(), Some("10".to_string()), "给了 --chain 照给的");
        let mut s = crate::settings::Settings::default();
        s.put_write_specs(sepolia, crate::key::Address(galeed_cli::chain::registry_bytes()), 0, &[format!("{sepolia}=https://a.example")]);
        assert_eq!(chain_or_home(String::new(), s.chain_id()).ok(), Some(sepolia.to_string()), "取的是家设置的写入链,不是链表首行");
        assert_ne!(Some(galeed_cli::chain::first().id), s.chain_id());
    }

    #[test]
    fn a_resume_not_started_and_a_raise_left_undone_say_their_own_reason() {
        assert_eq!(resumed(Applied::Resumed(Ok(()))), Applied::Started(crate::task::Kind::Anchor));
        for k in [Known::InFlight, Known::Broken, Known::ReadOnly, Known::NoHome, Known::NothingOut, Known::NoEndpoint] {
            let f = Fault::known(k, "t".to_string());
            assert_eq!(resumed(Applied::Resumed(Err(f.clone()))), Applied::Trouble(f), "{k:?}");
        }
        let unbumped = |f: Fault| Done::Anchored { tx: "0xt".into(), chain: 1, confirmed: false, state: String::new(), sent: 1, dropped: 0, queue: Vec::new(), gas: None, calldata: String::new(), stuck: None, voided: false, waited: 9, whole: None, unbumped: Some(f) };
        for k in [Known::TxNotOut, Known::CapBelow, Known::PriceNotAbove, Known::PriceUnread, Known::ResendsSpent] {
            assert_eq!(failed_within(&unbumped(Fault::known(k, "0xt".to_string()))).and_then(|f| f.which()), Some(k), "{k:?}");
        }
    }
}

#[cfg(test)]
mod not_yet_tests {
    use super::*;
    use crate::task::Done;

    fn anchored(state: &str) -> Done {
        Done::Anchored { tx: "0xt".into(), chain: 1, confirmed: false, state: state.into(), sent: 1, dropped: 0, queue: Vec::new(), gas: None, calldata: String::new(), stuck: None, voided: false, waited: 9, whole: None, unbumped: None }
    }

    #[test]
    fn an_anchor_sent_and_not_yet_confirmed_is_refused_as_not_yet_and_keeps_what_was_applied_and_the_transaction() {
        assert_eq!(not_yet(&anchored("")), Some("0xt".to_string()), "sent, no receipt heard: not done yet");
        assert_eq!(not_yet(&anchored("status 1 · block 9")), None, "a receipt with a block: done");
        let v = not_yet_answer(cmd::obj(vec![(n::K_OK, Value::Bool(true)), (n::K_APPLIED, cmd::s("Anchored"))]), "0xt");
        assert_eq!(v.get(n::K_OK), Some(&Value::Bool(false)), "{v:?}");
        assert_eq!(v.get(n::K_REASON).and_then(Value::as_str), Some("E_TX_NOT_YET"), "{v:?}");
        assert_eq!(cmd::exit_of(&v), galeed_cli::codes::Exit::Unanswered, "{v:?}");
        assert_eq!((v.get(n::K_APPLIED), v.get(n::K_TX_HASH)), (Some(&cmd::s("Anchored")), Some(&cmd::s("0xt"))), "{v:?}");
    }
}
