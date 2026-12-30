use galeed_glue::door::Rule;
use crate::args::{self, Args};
use crate::verbs_own::{ACCEPTS, ALL_FLAGS, MORE_FLAGS};
pub use crate::verbs_own::{BY_HAND, KEYED_TOO, REPEATED, WRITE};
use crate::codes::{Contract, Exit, Key, Reason};
use crate::names as n;
use crate::out::{self, s, Answer};
use galeed::json::Value;

fn flags<'a>(base: &[&'a str], more: &[&'a str]) -> Vec<&'a str> {
    base.iter().chain(more.iter()).copied().collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Need {
    Flag(&'static str),
    OneOf(&'static [&'static str]),
    AnyOf(&'static [&'static str]),
}

impl Need {
    pub fn flags(self) -> Vec<&'static str> {
        match self {
            Need::Flag(f) => vec![f],
            Need::OneOf(fs) | Need::AnyOf(fs) => fs.to_vec(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Takes {
    Text,
    Path,
    Whole,
    Moment { by_clock: bool },
    OnOff,
    Words(&'static [&'static str]),
    Address,
    Hash,
}

pub(crate) fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn asked(verb: &str) -> Vec<Need> {
    let filled = |n: &Need| n.flags().iter().any(|f| crate::desk_own::STRIPPED.contains(f));
    let itself = crate::verbs_own::ASKED.iter().filter(|(v, _)| *v == verb).flat_map(|(_, n)| n.iter());
    required(verb, false).iter().chain(itself).copied().filter(|n| !filled(n)).collect()
}

pub fn required(verb: &str, homed: bool) -> &'static [Need] {
    if homed && (crate::desk_own::home_flags(verb).is_some() || BY_HAND.contains(&verb)) {
        return home_needs(verb);
    }
    ACCEPTS.iter().find(|(name, _, _, _)| *name == verb).map(|(_, _, _, need)| *need).unwrap_or(&[])
}

fn home_needs(verb: &str) -> &'static [Need] {
    use galeed_glue::doorverbs::Flag;
    static NEEDS: std::sync::LazyLock<Vec<(&'static str, Vec<Need>)>> = std::sync::LazyLock::new(|| {
        galeed_glue::doorverbs::HOME.iter().map(|(v, fl)| (*v, fl.iter().filter(|(_, k)| matches!(k, Flag::File | Flag::Out)).map(|(f, _)| Need::Flag(f)).collect())).collect()
    });
    NEEDS.iter().find(|(v, _)| *v == verb).map_or(&[], |(_, n)| n.as_slice())
}

pub fn homed_needs(verb: &str) -> Vec<Need> {
    if crate::deskport::is_local(verb) {
        return required(verb, false).iter().copied().filter(|n| !n.flags().contains(&crate::verbs_own::DATA)).collect();
    }
    if BY_HAND.contains(&verb) || !HOME.iter().any(|(name, _)| *name == verb) {
        return required(verb, true).to_vec();
    }
    crate::verbs_own::HOMED_NEEDS.iter().find(|(name, _)| *name == verb).map(|(_, need)| need.to_vec()).unwrap_or_default()
}

pub static HOME: std::sync::LazyLock<Vec<(&'static str, Vec<&'static str>)>> = std::sync::LazyLock::new(crate::desk_own::home_verbs);

pub const HOME_FLAG: &str = n::O_HOME;

pub fn accepts(verb: &str, homed: bool) -> Option<Vec<&'static str>> {
    if let (true, Some(own)) = (homed, crate::desk_own::home_flags(verb)) {
        return Some(std::iter::once(HOME_FLAG).chain(own).collect());
    }
    ACCEPTS.iter().find(|(name, _, _, _)| *name == verb).map(|(_, shared, own, _)| {
        let mut all = listed(verb, shared, own);
        if crate::verbs_own::opens_vault(verb, &all) {
            all.push(crate::verbs_own::PASSCODE_FILE);
        }
        if crate::verbs_own::reads_through(&all) {
            all.push(crate::verbs_own::LOG_INDEX);
        }
        all.into_iter().filter(|f| !(homed && *f == crate::verbs_own::DATA)).collect()
    })
}

pub fn repeated(verb: &str, flag: &str) -> bool {
    REPEATED.contains(&(verb, flag)) || (flag == crate::verbs_own::LOG_INDEX && accepts(verb, false).is_some_and(|all| all.contains(&flag)))
}

fn listed(verb: &str, shared: &[&'static str], own: &[&'static str]) -> Vec<&'static str> {
    let mut fl = flags(shared, own);
    if let (Some(at), false) = (fl.iter().position(|f| *f == n::O_RPC), fl.contains(&n::O_PROXY)) {
        fl.insert(at, n::O_PROXY);
    }
    if (crate::desk_own::home_flags(verb).is_some() || BY_HAND.contains(&verb)) && !fl.contains(&HOME_FLAG) {
        fl.push(HOME_FLAG);
    }
    fl
}

pub(crate) fn proxy_from(a: &Args) {
    use galeed_chain::body::{proxy_of, set_choice, Choice};
    galeed_chain::rpc::follow_the_terminal();
    let choice = match a.one(n::O_PROXY).as_deref().map(str::trim) {
        None | Some("system") => Choice::System,
        Some("none") => Choice::Off,
        Some(p) => match proxy_of(p) {
            Ok(p) => Choice::Manual(p),
            Err(_) => out::misuse(Reason::Args, out::Subject::flag(n::O_PROXY), out::Said::ProxyShape),
        },
    };
    set_choice(choice);
}

fn known(name: &str) -> bool {
    ALL_FLAGS.contains(&name) || MORE_FLAGS.contains(&name)
}

pub fn run(a: &Args) -> Answer {
    crate::seam();
    if let Err(galeed_os::NoData::NotAbsolute(_)) = galeed_os::data_named() {
        out::misuse(Reason::Args, out::Subject::Variable(galeed_os::DATA_VAR), out::Said::DataNotAbsolute);
    }
    let answer = {
        let _action = galeed_chain::action::open(None);
        let (replay, record) = (a.one(n::O_REPLAY).map(std::ffi::OsString::from), a.one(n::O_RECORD).map(std::ffi::OsString::from));
        let _tape = crate::net::tape_call(replay.as_deref(), record.as_deref());
        run_in(a)
    };
    with_unkept(answer)
}

pub fn with_unkept(answer: Answer) -> Answer {
    let unkept = galeed_chain::settled::unkept();
    if unkept.is_empty() {
        return answer;
    }
    let line = out::pick(format!("本机未保存本次读取的内容:{}", unkept.join(";")), format!("This machine kept none of: {}", unkept.join("; ")));
    let told = match &answer.told {
        Some(t) => format!("{t}\n{line}"),
        None => line,
    };
    answer.with(vec![(Key::Unkept, Value::Arr(unkept.iter().map(|w| s(w)).collect()))]).telling(told)
}

pub fn unkept_into(body: Value) -> Value {
    let unkept = galeed_chain::settled::unkept();
    match body {
        Value::Obj(mut ms) if !unkept.is_empty() => {
            ms.push((Key::Unkept.as_str().to_string(), Value::Arr(unkept.iter().map(|w| s(w)).collect())));
            Value::Obj(ms)
        }
        other => other,
    }
}

fn run_in(a: &Args) -> Answer {
    let takes_passcode = !a.homed() && accepts(a.verb(), false).is_some_and(|f| f.contains(&crate::verbs_own::PASSCODE_FILE));
    if let Some(path) = a.one(crate::verbs_own::PASSCODE_FILE).filter(|_| takes_passcode) {
        crate::sealed::hold_passcode(crate::secretfile::need(&path));
    }
    if let Some(refused) = crate::verbs_own::network_gate(a) {
        return refused;
    }
    if let Some(allowed) = accepts(a.verb(), a.homed()) {
        a.close(&allowed, required(a.verb(), a.homed()));
    }
    if a.homed() && accepts(a.verb(), true).is_some() {
        if BY_HAND.contains(&a.verb()) {
            return crate::desk::on_desktop();
        }
        return crate::desk::ask(a);
    }
    crate::verbs_own::dispatch(a)
}

pub(crate) fn contract(_a: &Args) -> Answer {
    let m = |k: Contract, v: Value| (k.as_str().to_string(), v);
    let names = |xs: &[&str]| Value::Arr(xs.iter().map(|x| s(x)).collect());
    let exits = Exit::ALL
        .iter()
        .map(|e| Value::Obj(vec![m(Contract::Code, Value::Int(e.code() as u64)), m(Contract::Name, s(e.name()))]))
        .collect();
    let reasons = Reason::ALL.iter().map(|r| s(r.as_str())).collect();
    let stands = args::STANDS_FOR
        .iter()
        .map(|(flag, of)| Value::Obj(vec![m(Contract::Flag, s(flag)), m(Contract::For, s(of))]))
        .collect();
    let shown = ACCEPTS.iter();
    let verbs = shown
        .map(|(name, _, _, _)| {
            let mut ms = vec![m(Contract::Name, s(name)), m(Contract::Flags, names(&accepts(name, false).unwrap_or_default()))];
            if let Some(home) = crate::desk_own::home_flags(name) {
                ms.push(m(Contract::HomeFlags, names(&home)));
            }
            ms.push(m(Contract::Required, Value::Arr(required(name, false).iter().map(|n| names(&n.flags())).collect())));
            Value::Obj(ms)
        })
        .collect();
    out::verbatim(
        Exit::Affirmed,
        Value::Obj(vec![
            (Key::Ok.as_str().to_string(), Value::Bool(true)),
            m(Contract::Exits, Value::Arr(exits)),
            m(Contract::Reasons, Value::Arr(reasons)),
            m(Contract::StandsFor, Value::Arr(stands)),
            m(Contract::Verbs, Value::Arr(verbs)),
        ]),
    )
}

pub fn all_flag_names() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = ALL_FLAGS.to_vec();
    v.extend(MORE_FLAGS.iter().copied());
    v
}

pub fn is_known_flag(x: &str) -> bool {
    known(x)
}

pub fn flag_named(x: &str) -> Option<&'static str> {
    ALL_FLAGS.iter().chain(MORE_FLAGS.iter()).find(|f| **f == x).copied()
}

pub const VERBS: [&str; ACCEPTS.len()] = {
    let mut names = [""; ACCEPTS.len()];
    let mut i = 0;
    while i < ACCEPTS.len() {
        names[i] = ACCEPTS[i].0;
        i += 1;
    }
    names
};


pub(crate) fn anchored(tx: &str, block: Option<u64>) -> Answer {
    let mut m = vec![(crate::names::K_TX_HASH, out::s(tx)), (crate::names::K_OK, Value::Bool(true))];
    if let Some(b) = block {
        m.push((crate::names::K_BLOCK, Value::Int(b)));
    }
    crate::cmd::answer(Ok(crate::cmd::obj(m)))
}

pub(crate) fn tx_failed(tx: &str, status: u64) -> Answer {
    crate::cmd::answer(Ok(crate::cmd::refused(Reason::RefusedTx, vec![(crate::names::K_TX_HASH, out::s(tx)), (crate::names::K_STATUS, Value::Int(status))])))
}

pub(crate) fn tx_not_yet(tx: &str, waited: u64) -> Answer {
    crate::cmd::answer(Ok(crate::cmd::refused(Reason::Receipt, vec![(crate::names::K_TX_HASH, out::s(tx)), (crate::names::K_COUNT, Value::Int(waited))])))
}

pub(crate) fn tx_unheard(tx: &str, detail: &str) -> Answer {
    crate::cmd::answer(Ok(crate::cmd::refused(Reason::Read, vec![(crate::names::K_TX_HASH, out::s(tx)), (crate::names::K_DETAIL, out::s(detail))])))
}

pub(crate) fn tx_void(tx: &str) -> Answer {
    crate::cmd::answer(Ok(crate::cmd::refused(Reason::TxVoid, vec![(crate::names::K_TX_HASH, out::s(tx))])))
}

pub(crate) fn on_chain(names: &[String], tx: &str, block: u64) -> Answer {
    out::denied(Reason::OnChain, vec![(Key::Block, Value::Int(block)), (Key::Names, Value::Arr(names.iter().map(|n| out::s(n)).collect())), (Key::TxHash, out::s(tx))])
        .telling(out::Said::OnChain.text().to_string())
}

pub(crate) fn too_early(detail: &str) -> Answer {
    out::unanswered(Reason::TooEarly, vec![(Key::Detail, s(detail))]).telling(out::pick(
        "链头时刻还没过上一笔的块时刻,这一次没有发;过一块再发".to_string(),
        "The chain has not yet passed the block time of the last record before this batch; nothing was sent. Send again after the next block".to_string(),
    ))
}

pub(crate) fn nonce_gap(detail: &str) -> Answer {
    out::denied(Reason::NonceGap, vec![(Key::Detail, s(detail))]).telling(out::pick(
        "此账户在这条链上更早的一个交易序号还空着,这一笔暂时上不了链,本次未发送;请先用此账户在这条链上发送任意一笔交易,再重发这一笔".to_string(),
        "An earlier transaction nonce of this account on this chain is still empty, so this one cannot go on chain yet; nothing was sent. Send any transaction from this account on this chain first, then send this one again".to_string(),
    ))
}

pub(crate) fn fence_detail(chain: u64, head_time: u64, after: u64) -> String {
    galeed_send::said(&galeed_send::Why::TooEarly { chain, head_time, after })
}

pub(crate) fn queued(count: u64) -> Answer {
    out::partial(Reason::Queued, vec![(Key::Count, Value::Int(count))]).telling(out::Said::Queued.text().to_string())
}


pub(crate) fn rule_refused(rule: Rule, token: Option<&str>, entry_id: Option<&str>, names: Option<&[String]>) -> Answer {
    let reason = match rule {
        Rule::Annotation => Reason::Entry,
        Rule::WouldBreak => Reason::LedgerFindings,
    };
    let mut m = Vec::new();
    if let Some(t) = token {
        m.push((Key::Token, s(t)));
    }
    if let Some(e) = entry_id {
        m.push((Key::EntryId, s(e)));
    }
    if let Some(ns) = names {
        m.push((Key::Names, Value::Arr(ns.iter().map(|x| s(x)).collect())));
    }
    out::denied(reason, m)
}

