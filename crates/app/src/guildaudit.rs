use galeed::json::Value;
use std::path::{Path, PathBuf};

pub const FILE: &str = "audit-options.json";

pub mod key {
    pub const AUTO: &str = "auto";
    pub const KITS: &str = "kits";
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub auto: bool,
    pub kits: Option<String>,
}

impl Options {
    pub fn face(&self) -> Value {
        let mut m = vec![(key::AUTO.to_string(), Value::Bool(self.auto))];
        if let Some(k) = &self.kits {
            m.push((key::KITS.to_string(), Value::Str(k.clone())));
        }
        Value::Obj(m)
    }
}

fn path(data: &Path, guild: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, &crate::roster::written_address(guild)).map(|p| p.join(FILE))
}

pub fn options(data: &Path, guild: &str) -> Result<Options, String> {
    let Some(v) = crate::kept::load(path(data, guild).as_deref())? else { return Ok(Options::default()) };
    Ok(Options {
        auto: v.get(key::AUTO) == Some(&Value::Bool(true)),
        kits: v.get(key::KITS).and_then(Value::as_str).map(str::to_string).filter(|k| !k.trim().is_empty()),
    })
}

pub fn set_options(data: &Path, guild: &str, o: Options) -> Result<(), String> {
    if let Some(k) = &o.kits {
        if crate::doorcheck::kits_unread(k) {
            return Err(crate::deskcore::doorcheck::R_KITS_UNREADABLE.to_string());
        }
    }
    options(data, guild)?;
    let at = path(data, guild).ok_or_else(|| guild.to_string())?;
    crate::kept::rewrite(&crate::kept::changing(), &at, &o.face())
}

pub fn auto(data: &Path, guild: &str) -> bool {
    options(data, guild).is_ok_and(|o| o.auto)
}

pub fn kits(data: &Path, guild: &str) -> Option<String> {
    options(data, guild).ok().and_then(|o| o.kits)
}

use galeed_send::behind::{Audits, Job, Key, State, Store};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

pub type Open = State<Value, String>;

pub mod res {
    pub const LABEL: &str = "label";
    pub const REPORT: &str = "report";
    pub const BASIS: &str = "basis";
    pub const DECLARED: &str = "declared";
    pub const LAPSES: &str = "lapses";
    pub const ROOT: &str = "root";
    pub const ENTRIES: &str = "entries";
    pub const SEQ: &str = "audited";
    pub const AT: &str = "at";
    pub const KEYS: &str = "keys";
    pub const CHAINS: &str = "chains";
    pub const UNREAD: &str = galeed_cli::names::K_UNREAD_ON;
}

pub fn chains_read(r: &Value) -> (Vec<u64>, Vec<(u64, String)>) {
    let read = match r.get(res::CHAINS) {
        Some(Value::Arr(a)) => a.iter().filter_map(|c| match c {
            Value::Int(n) => Some(*n),
            _ => None,
        }).collect(),
        _ => Vec::new(),
    };
    let unread = match r.get(res::UNREAD) {
        Some(Value::Arr(a)) => a.iter().filter_map(|x| Some((match x.get("chain")? {
            Value::Int(n) => *n,
            _ => return None,
        }, x.get("why").and_then(Value::as_str).unwrap_or_default().to_string()))).collect(),
        _ => Vec::new(),
    };
    (read, unread)
}

struct Kept;

impl Store<Value> for Kept {
    fn load(&self, key: &Key) -> Option<Value> {
        use galeed_send::checked::Room;
        crate::sendx::record::Desk.read(&galeed_send::checked::audit_file(key)).and_then(|b| galeed::json::read_open(&b))
    }
    fn save(&self, key: &Key, result: &Value) {
        use galeed_send::checked::Room;
        let got = galeed::json::canonical(result)
            .map_err(|t| t.name().to_string())
            .and_then(|b| crate::sendx::record::Desk.put(&galeed_send::checked::audit_file(key), &b).map_err(|t| crate::fault::Fault::from(t).human().to_string()));
        let mut held = UNKEPT.lock().unwrap_or_else(|e| e.into_inner());
        match got {
            Ok(()) => {
                held.remove(key);
            }
            Err(why) => {
                held.insert(*key, why);
            }
        }
    }
}

fn audits() -> &'static Audits<Value, String> {
    static A: OnceLock<Audits<Value, String>> = OnceLock::new();
    A.get_or_init(|| Audits::new(Some(Arc::new(Kept))))
}

static LANDED: AtomicU64 = AtomicU64::new(0);
static SEEN: AtomicU64 = AtomicU64::new(u64::MAX);
static RUNNING: AtomicBool = AtomicBool::new(false);
static OPEN: AtomicBool = AtomicBool::new(false);
static WAKE: std::sync::Mutex<Option<crate::work::Handle>> = std::sync::Mutex::new(None);
static ASKED: std::sync::Mutex<std::collections::BTreeSet<Key>> = std::sync::Mutex::new(std::collections::BTreeSet::new());

static UNKEPT: std::sync::Mutex<std::collections::BTreeMap<Key, String>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

pub fn said_of(wire: &crate::publish::Wire, member: &str, st: &State<Value, String>, seen: Option<usize>) -> String {
    let mut w = words(st, seen);
    if done(st) {
        if let Some(why) = UNKEPT.lock().unwrap_or_else(|e| e.into_inner()).get(&key_of(wire, member)) {
            w.push_str(" · ");
            w.push_str(&crate::lang::fill1(crate::lang::Key::AuditUnkept, why));
        }
    }
    w
}

pub const R_AUDIT_ABORTED: &str = "audit-aborted";

pub fn key_of(wire: &crate::publish::Wire, member: &str) -> Key {
    let mut also: Vec<u64> = wire.also().to_vec();
    also.sort();
    let also: Vec<String> = also.iter().map(u64::to_string).collect();
    let basis = if also.is_empty() { format!("{}:{}:{}", wire.chain_id, wire.registry.trim().to_ascii_lowercase(), wire.start().unwrap_or(0)) } else { format!("{}:{}:{}:{}", wire.chain_id, wire.registry.trim().to_ascii_lowercase(), wire.start().unwrap_or(0), also.join(",")) };
    Key::of(format!("member:{}", crate::roster::written_address(member)).as_bytes(), basis.as_bytes(), b"")
}

pub fn state(wire: &crate::publish::Wire, member: &str) -> State<Value, String> {
    let key = key_of(wire, member);
    let st = audits().state(&key);
    if matches!(st, State::Unaudited) && OPEN.load(Ordering::SeqCst) {
        let first = ASKED.lock().unwrap_or_else(|e| e.into_inner()).insert(key);
        if first && audits().recall(key) {
            run(WAKE.lock().unwrap_or_else(|e| e.into_inner()).clone());
        }
    }
    st
}

fn opened(open: bool, wake: Option<crate::work::Handle>) {
    if open && !OPEN.swap(true, Ordering::SeqCst) {
        ASKED.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
    if !open {
        OPEN.store(false, Ordering::SeqCst);
    }
    *WAKE.lock().unwrap_or_else(|e| e.into_inner()) = wake;
}

fn guarded(w: crate::publish::Wire, who: String) -> Box<dyn FnOnce() -> Result<Value, String> + Send> {
    guarded_with(move || audit_member(&w, &who))
}

fn guarded_with(work: impl FnOnce() -> Result<Value, String> + Send + 'static) -> Box<dyn FnOnce() -> Result<Value, String> + Send> {
    Box::new(move || std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|_| Err(R_AUDIT_ABORTED.to_string())))
}

pub fn audit_member(wire: &crate::publish::Wire, member: &str) -> Result<Value, String> {
    let _reader = galeed_cli::net::reader_rows_in(wire.reader_rows());
    let line = crate::publish::Line::Wire(wire);
    let (net, eps) = line.open(wire.chain_id)?;
    let mut c = crate::admission::Case { candidate: crate::roster::written_address(member), ..Default::default() };
    let before = galeed_cli::v4::reader_chains_take();
    crate::admission::step_resolve_on(&mut c, &net, &eps, wire.chain_id, &wire.registry)?;
    crate::admission::step_audit_on(&mut c, &net, &eps, wire.chain_id, galeed_cli::v4::Whole::Audit)?;
    let read_on = galeed_cli::v4::reader_chains_take();
    if let Some(b) = before {
        galeed_cli::v4::reader_chains_put(b);
    }
    let mut r = result_of(&c, crate::deskcore::now());
    if let (false, Value::Obj(m)) = (wire.also().is_empty(), &mut r) {
        let rc = read_on.unwrap_or_else(|| galeed_cli::v4::ReaderChains { read: c.basis.as_ref().map(|b| galeed_cli::basisgen::chain_ids_of(std::slice::from_ref(b))).unwrap_or_default().into_iter().collect(), unread: Default::default() });
        if let Value::Obj(face) = rc.face() {
            for (k, v) in face {
                m.push((if k == galeed_cli::names::K_READ { res::CHAINS.to_string() } else { k }, v));
            }
        }
        m.sort_by(|a, b| a.0.cmp(&b.0));
    }
    Ok(r)
}

pub fn result_of(c: &crate::admission::Case, now: u64) -> Value {
    let label = c.report.as_ref().and_then(|r| r.get(crate::quality::key::LABEL)).cloned().unwrap_or(Value::Null);
    let (entries, root) = c.ledger.clone().unwrap_or_default();
    let mut m = vec![
        (res::LABEL.to_string(), label),
        (res::REPORT.to_string(), c.report.clone().unwrap_or(Value::Null)),
        (res::BASIS.to_string(), c.basis.clone().unwrap_or(Value::Null)),
        (res::DECLARED.to_string(), c.declared.clone().unwrap_or(Value::Null)),
        (res::LAPSES.to_string(), c.lapses.map_or(Value::Null, |x| Value::Arr(vec![Value::Int(x.seats), Value::Int(x.lapses)]))),
        (res::ROOT.to_string(), Value::Str(root)),
        (res::SEQ.to_string(), Value::Int(entries.len() as u64)),
        (res::ENTRIES.to_string(), Value::Arr(entries.iter().map(|b| Value::Str(galeed::hexform::encode(b))).collect())),
        (res::AT.to_string(), Value::Int(now)),
        (res::KEYS.to_string(), Value::Arr(c.keys.iter().map(|k| Value::Str(k.clone())).collect())),
    ];
    m.extend(c.lapses.into_iter().flat_map(|x| [(galeed_cli::names::K_QUOTES_APART, x.apart), (galeed_cli::names::K_QUOTES_UNREAD, x.unread)]).map(|(k, n)| (k.to_string(), Value::Int(n))));
    m.sort_by(|a, b| a.0.cmp(&b.0));
    Value::Obj(m)
}

pub fn into_case(c: &mut crate::admission::Case, r: &Value) {
    let get = |k: &str| r.get(k).filter(|v| **v != Value::Null).cloned();
    c.report = get(res::REPORT);
    c.basis = get(res::BASIS).or(c.basis.take());
    c.declared = get(res::DECLARED);
    c.lapses = match r.get(res::LAPSES) {
        Some(Value::Arr(a)) => match a.as_slice() {
            [Value::Int(seats), Value::Int(lapses)] => {
                let more = |k: &str, unsaid: u64| r.get(k).and_then(Value::as_int).unwrap_or(unsaid);
                Some(galeed_cli::v4::MemberSeats { seats: *seats, lapses: *lapses, apart: more(galeed_cli::names::K_QUOTES_APART, 0), unread: more(galeed_cli::names::K_QUOTES_UNREAD, *lapses) })
            }
            _ => None,
        },
        _ => None,
    };
    let entries: Vec<Vec<u8>> = match r.get(res::ENTRIES) {
        Some(Value::Arr(a)) => a.iter().filter_map(|x| x.as_str().and_then(galeed::hexform::decode)).collect(),
        _ => Vec::new(),
    };
    c.ledger = Some((entries, r.get(res::ROOT).and_then(Value::as_str).unwrap_or_default().to_string()));
}

pub fn ask(wire: &crate::publish::Wire, members: &[String], wake: Option<crate::work::Handle>) -> usize {
    let mut asked = 0;
    for m in members {
        let (w, who) = (wire.clone(), crate::roster::written_address(m));
        let job = Job { keeper: Some(crate::sendx::record::settled_keeper()), work: guarded(w, who) };
        if audits().ask(key_of(wire, m), job) {
            asked += 1;
        }
    }
    run(wake);
    asked
}

pub fn audit_now(wire: &crate::publish::Wire, member: &str) -> Open {
    let key = key_of(wire, member);
    let (w, who) = (wire.clone(), crate::roster::written_address(member));
    audits().ask(key, Job { keeper: Some(crate::sendx::record::settled_keeper()), work: guarded(w, who) });
    if !RUNNING.load(Ordering::SeqCst) {
        audits().run();
    }
    LANDED.fetch_add(1, Ordering::SeqCst);
    audits().state(&key)
}

struct Ran;

impl Drop for Ran {
    fn drop(&mut self) {
        RUNNING.store(false, Ordering::SeqCst);
    }
}

fn run(wake: Option<crate::work::Handle>) {
    if !audits().waiting() || RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let spawned = crate::desk_task::start_named("guild-audits", move || loop {
        let _ran = Ran;
        let tell = || {
            LANDED.fetch_add(1, Ordering::SeqCst);
            if let Some(w) = &wake {
                w.wake();
            }
        };
        audits().run_each(tell);
        tell();
        drop(_ran);
        if !audits().waiting() || RUNNING.swap(true, Ordering::SeqCst) {
            break;
        }
    });
    if spawned.is_err() {
        RUNNING.store(false, Ordering::SeqCst);
    }
}

pub fn overlay(profiles: &mut [crate::quality::Profile], wire: &crate::publish::Wire) {
    for p in profiles.iter_mut() {
        p.case.report = match state(wire, &p.final_addr()) {
            State::Done(r) => r.get(res::REPORT).filter(|v| **v != Value::Null).cloned(),
            _ => None,
        };
    }
}

pub fn land(s: &mut crate::state::Shell, wake: Option<crate::work::Handle>) {
    if s.seat != crate::state::SEATS[1] {
        return;
    }
    let wire = s.reader_line();
    let rows: Vec<(String, String)> = s.roster.draft.as_ref().map(|d| d.judges.iter().map(|j| {
        let w = crate::roster::written_address(&j.addr);
        let fin = s.quality.profiles.iter().find(|p| p.listed.eq_ignore_ascii_case(&w)).map(|p| p.final_addr()).unwrap_or_else(|| w.clone());
        (w, fin)
    }).collect()).unwrap_or_default();
    opened(!s.locked(), wake);
    for (_, fin) in &rows {
        let _ = state(&wire, fin);
    }
    let now = LANDED.load(Ordering::SeqCst);
    if SEEN.swap(now, Ordering::SeqCst) != now {
        overlay(&mut s.quality.profiles, &wire);
        if let Some(guild) = s.account() {
            for (listed, fin) in &rows {
                keep(&s.data, &guild, listed, &state(&wire, fin));
            }
        }
    }
}

pub fn keep(data: &Path, guild: &str, listed: &str, st: &Open) {
    if let State::Done(r) = st {
        let entries: Vec<Vec<u8>> = match r.get(res::ENTRIES) {
            Some(Value::Arr(a)) => a.iter().filter_map(|x| x.as_str().and_then(galeed::hexform::decode)).collect(),
            _ => return,
        };
        let _ = crate::roster::keep_whole(data, guild, listed, &entries);
    }
}

pub fn words(st: &State<Value, String>, seen: Option<usize>) -> String {
    use crate::lang::{fill1, t, Key};
    match st {
        State::Unaudited | State::Before(_) => t(Key::BoardLabelUnaudited).to_string(),
        State::Auditing | State::Partial(_) => t(Key::AuditRunning).to_string(),
        State::Failed(why) => crate::lang::fill1(Key::AuditFailedWhy, &crate::deskcore::refusal_sentence(&crate::actions::Refusal::named(why.clone()))),
        State::Done(r) => {
            let label = r.get(res::LABEL).and_then(Value::as_str).map_or_else(|| "—".to_string(), |l| t(crate::deskcore::quality::label_key(l)).to_string());
            let n = r.get(res::SEQ).and_then(|v| if let Value::Int(x) = v { Some(*x as usize) } else { None }).unwrap_or(0);
            let mut w = format!("{label} · {}", fill1(Key::AuditToN, &n.to_string()));
            if let Some(m) = seen.filter(|m| *m > n) {
                w.push_str(&format!(" · {}", fill1(Key::AuditAfterN, &(m - n).to_string())));
            }
            w
        }
    }
}

pub fn cell(st: &Open) -> String {
    use crate::lang::{t, Key};
    match st {
        State::Done(r) => r.get(res::LABEL).and_then(Value::as_str).map_or_else(|| "—".to_string(), |l| t(cell_label_key(l)).to_string()),
        State::Failed(_) => t(Key::AuditFailed).to_string(),
        other => words(other, None),
    }
}

pub fn cell_states() -> Vec<String> {
    use crate::lang::{t, Key};
    let mut out = vec![t(Key::BoardLabelUnaudited).to_string(), t(Key::AuditRunning).to_string(), t(Key::AuditFailed).to_string(), "—".to_string()];
    for l in [galeed::audit::LABEL_COMPLETE, galeed::audit::LABEL_GAPS, galeed::audit::LABEL_UNPROVEN, galeed::audit::LABEL_BROKEN_CHAIN] {
        out.push(t(cell_label_key(l)).to_string());
    }
    out
}

fn cell_label_key(label: &str) -> crate::lang::Key {
    if label == galeed::audit::LABEL_UNPROVEN { crate::lang::Key::U3AuUnproven } else { crate::deskcore::quality::label_key(label) }
}

pub fn done(st: &State<Value, String>) -> bool {
    matches!(st, State::Done(_))
}

pub fn current(st: &State<Value, String>, seen: Option<&(Vec<Vec<u8>>, String)>) -> bool {
    let (State::Done(r), Some((entries, root))) = (st, seen) else { return false };
    let audited = r.get(res::SEQ).and_then(|v| if let Value::Int(x) = v { Some(*x as usize) } else { None }).unwrap_or(0);
    r.get(res::ROOT).and_then(Value::as_str).is_some_and(|a| a.eq_ignore_ascii_case(root)) && audited >= entries.len()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_members_audit_is_kept_under_its_record_and_window_and_fills_the_case() {
        use galeed::json::Value;
        let w = crate::publish::Wire::of_nodes(1, &["http://127.0.0.1:9"]);
        let a = "0x00000000000000000000000000000000000000Ab";
        assert_eq!(super::key_of(&w, a), super::key_of(&w, &a.to_ascii_lowercase()), "地址写法不进键");
        assert_ne!(super::key_of(&w, a), super::key_of(&crate::publish::Wire::of_nodes(11155111, &["http://127.0.0.1:9"]), a), "换链即换键");
        let report = Value::Obj(vec![("label".to_string(), Value::Str(galeed::audit::LABEL_COMPLETE.to_string()))]);
        let c = crate::admission::Case { report: Some(report.clone()), ledger: Some((vec![b"e1".to_vec(), b"e2".to_vec()], "0xroot".to_string())), lapses: Some(galeed_cli::v4::MemberSeats { seats: 3, lapses: 1, apart: 2, unread: 1 }), keys: vec![a.to_ascii_lowercase()], ..Default::default() };
        let r = super::result_of(&c, 1_800_000_000);
        assert_eq!(r.get(super::res::SEQ), Some(&Value::Int(2)));
        let mut back = crate::admission::Case::default();
        super::into_case(&mut back, &r);
        assert_eq!((back.report, back.ledger, back.lapses), (Some(report), c.ledger.clone(), c.lapses), "审计结果原样填回案卷");
        let mut older = super::result_of(&c, 7);
        if let Value::Obj(m) = &mut older {
            m.retain(|(k, _)| k != galeed_cli::names::K_QUOTES_APART && k != galeed_cli::names::K_QUOTES_UNREAD);
        }
        let mut kept = crate::admission::Case::default();
        super::into_case(&mut kept, &older);
        assert_eq!(kept.lapses, Some(galeed_cli::v4::MemberSeats { seats: 3, lapses: 1, apart: 0, unread: 1 }), "victim: one marked by an audit kept from before quotes were compared, as if they had been");
        let done = super::Open::Done(r);
        assert!(super::done(&done) && !super::done(&super::Open::Auditing) && !super::done(&super::Open::Unaudited));
        assert!(super::words(&done, Some(5)) != super::words(&done, Some(2)), "其后多出的条目单说");
        assert_eq!(super::words(&done, Some(2)), super::words(&done, None), "没有多出的不说");
    }

    #[test]
    fn a_review_file_is_written_only_from_an_audit_of_the_ledger_the_quick_check_read() {
        let result = |root: &str, n: u64| {
            let c = crate::admission::Case { ledger: Some(((0..n).map(|i| vec![i as u8]).collect(), root.to_string())), ..Default::default() };
            super::Open::Done(super::result_of(&c, 1_800_000_000))
        };
        let seen = (vec![vec![0u8], vec![1u8], vec![2u8]], "0xRoot".to_string());
        assert!(super::current(&result("0xroot", 3), Some(&seen)), "同一本:可写(根的大小写不论)");
        assert!(super::current(&result("0xroot", 4), Some(&seen)), "审到的多于快读所见:可写");
        assert!(!super::current(&result("0xroot", 2), Some(&seen)), "落后:快读其后多出一条,不写");
        assert!(!super::current(&result("0xother", 3), Some(&seen)), "换了根:另一本账,不写");
        assert!(!super::current(&super::Open::Auditing, Some(&seen)) && !super::current(&result("0xroot", 3), None), "没有结果或没有快读:不写");
        let src = include_str!("window/desk_review.rs");
        assert!(src.contains("let ready = !foreign && current;") && src.contains("if make && current {"), "审查页「生成报告」只在 current 时可按,按下也只在 current 时写");
    }

    #[test]
    fn an_audit_result_not_kept_is_said_beside_it() {
        use crate::lang::{t, Key};
        let w = crate::publish::Wire::of_nodes(1, &["http://127.0.0.1:9"]);
        let (kept, lost) = ("0x00000000000000000000000000000000000928a1", "0x00000000000000000000000000000000000928a2");
        super::UNKEPT.lock().unwrap().insert(super::key_of(&w, lost), "盘满".to_string());
        let c = crate::admission::Case { report: Some(galeed::json::Value::Obj(vec![("label".into(), galeed::json::Value::Str(galeed::audit::LABEL_COMPLETE.into()))])), ..Default::default() };
        let done = super::Open::Done(super::result_of(&c, 1));
        let note = crate::lang::fill1(Key::AuditUnkept, "盘满");
        assert!(super::said_of(&w, lost, &done, None).ends_with(&note), "存不成的一回:有结果,另带没存住与因");
        assert!(!super::said_of(&w, kept, &done, None).contains(&note), "存得成的不带");
        assert_eq!(super::said_of(&w, lost, &super::Open::Unaudited, None), t(Key::BoardLabelUnaudited), "没有结果的不带");
        let src = include_str!("guildaudit.rs");
        assert!(src.contains("held.insert(*key, why);") && src.contains("held.remove(key);"), "存处的一回写下或抹去");
        super::UNKEPT.lock().unwrap().remove(&super::key_of(&w, lost));
    }

    #[test]
    fn an_audit_cell_writes_the_short_word_and_the_page_the_sentence() {
        use crate::lang::{t, Key};
        let states = super::cell_states();
        assert!(states.contains(&t(Key::U3AuUnproven).to_string()) && !states.contains(&t(Key::AuditStateUnavailable).to_string()), "{states:?}");
        let c = crate::admission::Case { report: Some(galeed::json::Value::Obj(vec![("label".into(), galeed::json::Value::Str(galeed::audit::LABEL_UNPROVEN.into()))])), ..Default::default() };
        let done = super::Open::Done(super::result_of(&c, 1));
        assert_eq!(super::cell(&done), t(Key::U3AuUnproven));
        assert!(super::words(&done, None).starts_with(t(Key::AuditStateUnavailable)), "成员页照写整句");
    }

    #[test]
    fn an_audit_that_panics_is_failed_by_name_and_the_queue_goes_on() {
        use galeed::json::Value;
        use galeed_send::behind::{Audits, Job, Key, State};
        let a: Audits<Value, String> = Audits::new(None);
        let (k1, k2) = (Key::of(b"t183-panics", b"", b""), Key::of(b"t183-next", b"", b""));
        assert!(a.ask(k1, Job { keeper: None, work: super::guarded_with(|| panic!("审计的活崩了")) }));
        assert!(a.ask(k2, Job { keeper: None, work: super::guarded_with(|| Ok(Value::Str("done".into()))) }));
        assert_eq!(a.run(), 2, "两回都跑了");
        assert!(matches!(a.state(&k1), State::Failed(ref why) if why == super::R_AUDIT_ABORTED), "具名失败");
        assert!(matches!(a.state(&k2), State::Done(Value::Str(ref s)) if s == "done"), "队列接着走");
        assert!(!a.waiting(), "队列不停在那一位");
    }

    #[test]
    fn a_kept_result_is_asked_back_once_per_opening_and_again_after_a_lock() {
        let w = crate::publish::Wire::of_nodes(1, &["http://127.0.0.1:9"]);
        let m = "0x00000000000000000000000000000000000208b8";
        let key = super::key_of(&w, m);
        let asked = || super::ASKED.lock().unwrap_or_else(|e| e.into_inner()).contains(&key);
        super::opened(false, None);
        let _ = super::state(&w, m);
        assert!(!asked(), "锁着不问");
        super::opened(true, None);
        let _ = super::state(&w, m);
        assert!(asked(), "开了即问一次");
        super::opened(false, None);
        super::opened(true, None);
        assert!(!asked(), "再开即忘了问过哪些");
        let _ = super::state(&w, m);
        assert!(asked(), "再开即再问");
        super::opened(false, None);
    }

    #[test]
    fn the_automatic_audit_is_off_by_default_and_kept_as_set() {
        let d = std::env::temp_dir().join(format!("gd-guildaudit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let g = "0x00000000000000000000000000000000000000ab";
        let _ = galeed_store::local::create_dir_all(&galeed_store::places::papers_dir(&d, g).unwrap());
        assert_eq!(super::options(&d, g), Ok(super::Options::default()));
        assert!(!super::auto(&d, g), "缺省关");
        let kits = d.join("kits");
        let _ = std::fs::create_dir_all(&kits);
        let on = super::Options { auto: true, kits: Some(kits.display().to_string()) };
        super::set_options(&d, g, on.clone()).unwrap();
        assert_eq!(super::options(&d, g), Ok(on));
        assert_eq!(super::kits(&d, g), Some(kits.display().to_string()));
        let gone = super::Options { auto: false, kits: Some(d.join("no-such").display().to_string()) };
        assert!(super::set_options(&d, g, gone).is_err(), "读不成的目录具名拒");
        assert!(super::auto(&d, g), "拒了即一字不写");
        let _ = std::fs::remove_dir_all(&d);
    }
}
