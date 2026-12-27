use galeed::json::{self, Value};
use galeed_cli::names as n;
use galeed_papers::door::{self, Bench, Ledger};
use galeed_roster as ro;

pub mod key {
    pub const CLOCK: &str = "clock";
    pub const MISSING: &str = "missing";
    pub const ROOT: &str = "root";
    pub const JUDGE_FROM: &str = "judgeFrom";
    pub const REGISTRY_SOURCING: &str = "registrySourcing";
    pub const BENCH: &str = "bench";
}

pub const CLOCK_CHAIN: &str = "chain";
pub const CLOCK_DEVICE: &str = "device";
pub const CLOCK_NONE: &str = "none";
pub const CLOCK_RECORD: &str = "refusal-record";

pub const FROM_TYPED: &str = "typed";
pub const FROM_CONTRACT: &str = "contract";

pub use galeed_cli::papers::{MISSING_ALL, MISSING_BASIS, MISSING_CHAIN, MISSING_FOREIGN, MISSING_LEDGER_BYTES, MISSING_REGISTRY, MISSING_ROOT, MISSING_SCAN};

pub const BENCH_NOT_ASKED: &str = "not-asked";
pub const BENCH_RESOLVED: &str = "resolved";
pub const BENCH_UNRESOLVED: &str = "unresolved";

pub struct Ask<'a> {
    pub payload: &'a [u8],
    pub judge: &'a str,
    pub judge_from: &'static str,
    pub endpoint: &'a str,
    pub chain_id: u64,
    pub registry: &'a str,
    pub start: Option<u64>,
    pub bench: bool,
    pub own_clock: Option<u64>,
    pub record: Option<&'a [u8]>,
    pub kits: Option<&'a str>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Owned {
    pub payload: Vec<u8>,
    pub judge: String,
    pub judge_from: &'static str,
    pub endpoint: String,
    pub chain_id: u64,
    pub registry: String,
    pub start: Option<u64>,
    pub bench: bool,
    pub own_clock: Option<u64>,
    pub record: Option<Vec<u8>>,
    pub kits: Option<String>,
}

impl Owned {
    pub fn ask(&self) -> Ask<'_> {
        Ask { payload: &self.payload, judge: &self.judge, judge_from: self.judge_from, endpoint: &self.endpoint, chain_id: self.chain_id, registry: &self.registry, start: self.start, bench: self.bench, own_clock: self.own_clock, record: self.record.as_deref(), kits: self.kits.as_deref() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Checked {
    pub payload_fail: Option<Value>,
    pub answer: Value,
    pub case: Value,
    pub scope_md: String,
    pub offline: bool,
    pub record_at: Option<u64>,
    pub record_fail: Option<String>,
    pub one_witness: bool,
}

impl Checked {
    pub fn result(&self) -> Value {
        self.answer.get(n::K_RESULT).cloned().unwrap_or(Value::Null)
    }

    pub fn notes(&self) -> Value {
        self.answer.get(n::K_NOTES).cloned().unwrap_or(Value::Null)
    }

    pub fn unread(&self) -> Option<galeed_cli::v4::ReaderChains> {
        self.answer.get(n::K_READER_CHAINS).and_then(galeed_cli::v4::ReaderChains::of_face)
    }

    pub fn undecided(&self) -> Option<&str> {
        (self.answer.get(n::K_TOKEN).and_then(Value::as_str) == Some(galeed_cli::door_fast::R_DOOR_UNDECIDED)).then(|| self.answer.get(n::K_DETAIL).and_then(Value::as_str).unwrap_or_default())
    }

    pub fn verdict(&self) -> String {
        self.result().get("verdict").and_then(Value::as_str).unwrap_or_default().to_string()
    }
}

fn s(x: &str) -> Value {
    Value::Str(x.to_string())
}

pub const R_BUNDLE: &str = "refusal-bundle-unread";
pub const R_UNPAIRED: &str = "refusal-record-unpaired";

pub fn refusal_papers(bundle: &[u8]) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>), String> {
    let Some(galeed_cli::papers::RefusalFile::Bundle { note, pass, refusal }) = galeed_cli::papers::RefusalFile::of(bundle) else { return Err(R_BUNDLE.to_string()) };
    let payload = galeed_papers::payload::encode(&pass, &note).map_err(|_| R_BUNDLE.to_string())?;
    Ok((payload.into_bytes(), note, pass, refusal))
}

pub fn refusal_at(bundle: &[u8], current: &galeed_papers::current::Current) -> Result<u64, String> {
    let (_, note, pass, refusal) = refusal_papers(bundle)?;
    galeed_papers::pair::refusal_moment(&note, &pass, &refusal, current).map_err(|verdict| crate::lang::with_detail(R_UNPAIRED, verdict.name()))
}

pub fn current_at_door(net: Option<&(galeed_cli::net::Net, galeed_chain::endpoints::Endpoints)>, chain: u64, note: &[u8]) -> galeed_papers::current::Current {
    galeed_cli::papers::door_current(net.map(|(n, e)| (n, e)), chain, note)
}


static PROGRESS: std::sync::Mutex<Option<bool>> = std::sync::Mutex::new(None);

fn tell(p: Option<bool>) {
    *PROGRESS.lock().unwrap_or_else(|e| e.into_inner()) = p;
}

pub fn progress() -> Option<bool> {
    *PROGRESS.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn check(ask: &Ask) -> Checked {
    let wire = crate::endpoints::door(&crate::endpoints::Typed { endpoint: ask.endpoint.to_string(), chain_id: ask.chain_id, registry: ask.registry.to_string() }, ask.start);
    check_on(ask, &crate::publish::Line::Wire(&wire))
}

pub fn check_on(ask: &Ask, line: &crate::publish::Line) -> Checked {
    tell(None);
    crate::actions::door_payload_kept(ask.payload);
    let machine = galeed_cli::ledger::checked::bare_machine().or_else(|| crate::home::machine_dir().ok());
    let _bare = machine.as_deref().map(|m| galeed_cli::net::bare_facts_in(Some(m)));
    let _keeping = machine.map(crate::sendx::record::bare_keeper).and_then(|keep| match galeed_chain::action::current() {
        Some(_) if galeed_chain::action::keeper().is_none() => {
            galeed_chain::action::keep_in(keep);
            None
        }
        Some(_) => None,
        None => Some(galeed_chain::action::open(Some(keep))),
    });
    let decoded = match galeed_papers::payload::decode(ask.payload) {
        Ok(d) => d,
        Err(f) => {
            return Checked { payload_fail: Some(galeed_papers::face::failed(&f)), answer: Value::Null, case: Value::Null, scope_md: String::new(), offline: false, record_at: None, record_fail: None, one_witness: false };
        }
    };
    let loose = json::read_open(&decoded.note);
    let case = loose.as_ref().and_then(|v| v.get(crate::inbox::key::CASE).cloned()).unwrap_or(Value::Null);
    let scope_md = loose.as_ref().and_then(|v| v.get(crate::inbox::key::SCOPE_MD).and_then(Value::as_str).map(str::to_string)).unwrap_or_default();

    let mut notes: Vec<(&'static str, Value)> = Vec::new();
    let mut net = line.open(ask.chain_id).ok();
    if let (Some((net, _)), Some(k)) = (net.as_mut(), ask.kits) {
        net.hand_kits(std::path::PathBuf::from(k));
    }

    let (chain_now, answered) = match net.as_ref() {
        Some((net, eps)) => crate::chaintime::ChainNow::reach(&net.wire, eps, ask.chain_id),
        None => (None, false),
    };
    let offline = !any_answered(answered);
    let current = current_at_door(net.as_ref().filter(|_| !offline), ask.chain_id, &decoded.note);
    let record_at = match ask.record.map(|b| refusal_at(b, &current)) {
        Some(Err(why)) => return Checked { payload_fail: None, answer: Value::Null, case, scope_md, offline, record_at: None, record_fail: Some(why), one_witness: false },
        Some(Ok(at)) => Some(at),
        None => None,
    };
    let now = match (record_at, chain_now, ask.own_clock) {
        (Some(at), _, _) => {
            notes.push((key::CLOCK, s(CLOCK_RECORD)));
            Some(at)
        }
        (None, Some(c), _) => {
            notes.push((key::CLOCK, s(CLOCK_CHAIN)));
            Some(c.secs())
        }
        (None, None, Some(d)) => {
            notes.push((key::CLOCK, s(CLOCK_DEVICE)));
            Some(d)
        }
        (None, None, None) => {
            notes.push((key::CLOCK, s(CLOCK_NONE)));
            None
        }
    };

    let seat = match (ask.bench, net.as_ref()) {
        (true, Some((net, eps))) if !offline => galeed_cli::papers::bench_seat(net, eps, ask.chain_id, &case),
        _ => None,
    };
    let fast = galeed_cli::door_fast::Ask::of(&decoded.note, seat.clone()).telling(std::rc::Rc::new(|counted| tell(Some(counted))));
    let got = if offline { DoorRead::absent(MISSING_CHAIN) } else { acquire(ask, &judge_of(ask, loose.as_ref()), net.as_ref(), Some(&fast)) };
    if let Some(answer) = galeed_cli::papers::undecided_read(&got) {
        return Checked { payload_fail: None, answer, case, scope_md, offline, record_at, record_fail: None, one_witness: false };
    }
    let read_off_chain = matches!(got.ledger, Ledger::Given(_) | Ledger::Invalid);
    if let (true, Some((_, eps))) = (read_off_chain, net.as_ref()) {
        let single = galeed_cli::papers::door_single(got.single, eps, ask.chain_id);
        let place = galeed_cli::papers::door_place(&decoded.note, Some(&decoded.pass));
        if !galeed_cli::exit::with_told(|told| galeed_cli::exit::decided(told, &place, single)) {
            return Checked { payload_fail: None, answer: Value::Null, case, scope_md, offline, record_at, record_fail: None, one_witness: true };
        }
    }
    notes.push((key::JUDGE_FROM, s(ask.judge_from)));
    if let Some(r) = &got.root {
        notes.push((key::ROOT, s(r)));
    }
    if let Some(m) = got.missing {
        notes.push((key::MISSING, s(m)));
    }
    if let Some(w) = got.registry_sourcing {
        notes.push((key::REGISTRY_SOURCING, s(w)));
    }
    notes.extend(got.notes);
    if let Some((net, _)) = net.as_ref() {
        galeed_cli::papers::kits_note(net, &mut notes);
    }

    let bench = if !ask.bench {
        notes.push((key::BENCH, s(BENCH_NOT_ASKED)));
        Bench::Absent
    } else {
        let b = match (&net, &got.held) {
            (Some((net, eps)), Some(_)) => match (&got.ledger, &seat) {
                (Ledger::Given(input), Some((word, seating))) => galeed_cli::papers::door_bench(net, eps, ask.chain_id, ask.registry, input, word, seating),
                _ => Bench::Unresolved,
            },
            _ => Bench::Unresolved,
        };
        notes.push((key::BENCH, s(if matches!(b, Bench::Resolved(_)) { BENCH_RESOLVED } else { BENCH_UNRESOLVED })));
        b
    };

    let result = decided(&door::Inputs { note: &decoded.note, pass: Some(&decoded.pass), now, ledger: got.ledger, bench, current });
    notes.sort_by(|a, b| a.0.cmp(b.0));
    let notes = Value::Obj(notes.into_iter().map(|(k, v)| (k.to_string(), v)).collect());
    galeed::marks::mark(galeed::marks::Feature::P1);
    Checked { payload_fail: None, answer: galeed_cli::papers::door_answer(result, notes), case, scope_md, offline, record_at, record_fail: None, one_witness: false }
}

fn decided(inputs: &door::Inputs) -> Value {
    door::decide(inputs)
}


fn any_answered(answered: bool) -> bool {
    answered
}


use galeed_cli::papers::DoorRead;

fn judge_of(ask: &Ask, note: Option<&Value>) -> String {
    let _ = note;
    ask.judge.to_string()
}


fn acquire(ask: &Ask, judge: &str, net: Option<&(galeed_cli::net::Net, galeed_chain::endpoints::Endpoints)>, fast: Option<&galeed_cli::door_fast::Ask>) -> DoorRead {
    match net {
        Some((net, eps)) => galeed_cli::papers::door_read(net, eps, ask.chain_id, ask.registry, judge, door_lineage, fast),
        None => DoorRead::absent(MISSING_CHAIN),
    }
}

fn door_lineage(input: &galeed::audit::Input, held: &[Vec<u8>]) -> std::collections::BTreeSet<String> {
    galeed_cli::papers::door_lineage(input, held)
}


pub fn track_of(line: &crate::publish::Line, chain: u64, registry: &str, judge: &str, case: &Value, set: &[u64]) -> Result<Option<String>, String> {
    tracks_of(line, chain, registry, judge, &[case], set).pop().unwrap_or_else(|| Err(MISSING_SCAN.to_string()))
}

pub fn tracks_of(line: &crate::publish::Line, chain: u64, registry: &str, judge: &str, cases: &[&Value], set: &[u64]) -> Vec<Result<Option<String>, String>> {
    let ask = Ask { payload: b"", judge, judge_from: FROM_TYPED, endpoint: "", chain_id: chain, registry, start: None, bench: false, own_clock: None, record: None, kits: None };
    let net = match line.open(chain) {
        Ok(n) => n,
        Err(e) => return cases.iter().map(|_| Err(e.clone())).collect(),
    };
    let wants: galeed_cli::v4::Wants = std::rc::Rc::new(|_: &str, bytes: Option<&[u8]>| bytes.is_some_and(|b| galeed::envelope::accept(b).ok().is_some_and(|e| e.body_of_type(galeed::body::AMANAH).is_some())));
    fn input_of(g: &DoorRead) -> Option<&galeed::audit::Input> {
        match &g.ledger {
            Ledger::Given(i) => Some(i),
            _ => None,
        }
    }
    let Some((got, _)) = galeed_cli::v4::read_fast(&net.0, wants, || acquire(&ask, judge, Some(&net), None), input_of) else {
        return cases.iter().map(|_| Err(n::EXCLUDE_UNDECIDED.to_string())).collect();
    };
    if got.held.is_some() {
        let faces: Vec<(String, [u8; 32], u64)> = cases.iter().filter_map(|case| seat_ref(case, chain).ok()).collect();
        galeed_venue::read::faces_together(&net.0.wire, &net.1, chain, &faces);
    }
    cases.iter().map(|case| track_in(&got, &net, chain, case, set)).collect()
}

fn seat_ref(case: &Value, chain: u64) -> Result<(String, [u8; 32], u64), &'static str> {
    let int = |k: &str| match case.get(k) {
        Some(Value::Int(i)) => Some(*i),
        _ => None,
    };
    let text = |k: &str| case.get(k).and_then(Value::as_str).map(crate::amanah::canon_addr).unwrap_or_default();
    let (Some(c), Some(seat)) = (int("chainId"), int("seat")) else { return Err(TRACK_NO_SEAT) };
    let (contract, id) = (text("contract"), text("id"));
    let Some(case_id) = galeed::hexform::is_hex32(&id).then(|| galeed::hexform::decode_form(&id).try_into().ok()).flatten() else { return Err(TRACK_NO_SEAT) };
    if c != chain || !galeed::hexform::is_hex20(&contract) {
        return Err(TRACK_NO_SEAT);
    }
    Ok((contract, case_id, seat))
}

fn track_in(got: &DoorRead, net: &(galeed_cli::net::Net, galeed_chain::endpoints::Endpoints), chain: u64, case: &Value, set: &[u64]) -> Result<Option<String>, String> {
    let (Some(held), Ledger::Given(input)) = (&got.held, &got.ledger) else { return Err(got.missing.unwrap_or(MISSING_SCAN).to_string()) };
    let (contract, case_id, seat) = seat_ref(case, chain).map_err(str::to_string)?;
    let face = galeed_venue::read::seat_of(&net.0.wire, &net.1, chain, &contract, &case_id, seat).map_err(|_| MISSING_CHAIN.to_string())?;
    let named = hit_set(held, input);
    let versions = crate::amanah::versions_in(named.iter().map(|(id, b)| (id.as_str(), *b)));
    let index = crate::resolve::index(&versions, &held.docs.iter().map(|(id, _)| id.to_ascii_lowercase()).collect(), &|_| None);
    let on = |code: &str| crate::resolve::rested(&index, &face.value.amanah_hash, &crate::resolve::terms_of(&face.value, chain, &contract, code));
    let rested = codes_quoted(&versions, chain).iter().map(|c| on(c)).find(|r| r.own.is_some()).unwrap_or_else(|| on(""));
    let hit = rested.hit().ok_or_else(|| match rested.on {
        crate::resolve::Frozen::GuildCopy => crate::resolve::SAYS_GUILD_COPY.to_string(),
        _ => TRACK_UNRESOLVED.to_string(),
    })?;
    if !anchored_on_chain(input, &hit.entry_id) {
        return Err(TRACK_UNANCHORED.to_string());
    }
    if hit.track == n::TRACK_PERSONAL {
        return Ok(None);
    }
    ro::pointer(&hit.track).filter(|(pc, _)| *pc == chain || (set.contains(pc) && set.contains(&chain))).map(|(_, g)| Some(g.to_ascii_lowercase())).ok_or_else(|| TRACK_UNRESOLVED.to_string())
}

fn codes_quoted(versions: &[crate::amanah::Version], chain: u64) -> Vec<String> {
    let quoted = |v: &crate::amanah::Version| match v.body.get(crate::amanah::member::QUOTES) {
        Some(Value::Obj(m)) => m.iter().map(|(k, _)| k.clone()).collect(),
        _ => Vec::new(),
    };
    let mut codes: Vec<String> = versions
        .iter()
        .flat_map(quoted)
        .filter_map(|k| match ro::quote_key(&k) {
            Ok(ro::QuoteKey { chain: c, item: ro::QuoteItem::Standard(h), .. }) if c == chain => Some(h),
            _ => None,
        })
        .collect();
    codes.sort();
    codes.dedup();
    codes
}

fn hit_set<'a>(held: &'a galeed_cli::papers::DoorHeld, input: &galeed::audit::Input) -> Vec<(String, &'a [u8])> {
    let _ = input;
    held.named()
}


fn anchored_on_chain(input: &galeed::audit::Input, entry_id: &str) -> bool {
    let report = galeed::audit::audit(input);
    matches!(report.get("anchored"), Some(Value::Arr(a)) if a.iter().any(|r| r.get("entry_id").and_then(Value::as_str) == Some(entry_id)))
}


pub const TRACK_NO_SEAT: &str = "track-no-seat";
pub const TRACK_UNRESOLVED: &str = "track-unresolved";
pub const TRACK_UNANCHORED: &str = "track-unanchored";

pub fn judges_in_contract(bytes: &[u8]) -> Vec<String> {
    galeed_cli::papers::judges_in_contract(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bad_payload_answers_the_payload_token_and_runs_no_checks() {
        let c = check(&Ask { payload: b"not-a-pass", judge: "", judge_from: FROM_TYPED, endpoint: "", chain_id: 0, registry: "", start: None, bench: false, own_clock: None, record: None, kits: None });
        assert!(c.payload_fail.is_some());
        assert_eq!(c.answer, Value::Null);
        assert_eq!(c.verdict(), "");
    }

    #[test]
    fn contract_addresses_are_listed_not_parsed() {
        let a = "0x".to_string() + &"ab".repeat(20);
        let b = "0x".to_string() + &"CD".repeat(20);
        let text = format!("判官 {a},另见 {b};{a} 再提一次;0x{} 太长", "1".repeat(41));
        assert_eq!(judges_in_contract(text.as_bytes()), vec![a, b.to_ascii_lowercase()]);
    }

    #[test]
    fn a_seats_word_hits_only_the_entries_the_ledger_counts() {
        let (counted, stranger) = (b"{\"counted\":1}".to_vec(), b"{\"stranger\":1}".to_vec());
        let held = galeed_cli::papers::DoorHeld { pile: galeed_cli::ledger::Pile { names: Vec::new(), entries: vec![counted.clone()] }, docs: Vec::new() };
        let record = |entry: &[u8], sender: &str| galeed::audit::Record { chain_id: 1, block_number: 1, block_timestamp: 1, tx: format!("0x{}", "11".repeat(32)), sender: sender.into(), hash: galeed::hexform::encode(&galeed::cryptox::sha256(entry)), verdict: galeed::audit::Verdict::Counted, entry: Some(entry.to_vec()) };
        let input = galeed::audit::Input { root: format!("0x{}", "aa".repeat(20)), anchors: vec![record(&counted, &format!("0x{}", "aa".repeat(20))), record(&stranger, &format!("0x{}", "bb".repeat(20)))], basis: Value::Null };
        let ids: Vec<String> = hit_set(&held, &input).into_iter().map(|(id, _)| id).collect();
        assert_eq!(ids, vec![galeed::hexform::encode(&galeed::cryptox::sha256(&counted))], "陌生钥携带的那一则不进命中集");
    }
}

#[cfg(test)]
mod refusal_record_tests {
    use galeed::json::Value;

    fn corpus(name: &str) -> Vec<u8> {
        std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/papers-pair").join(name)).expect("the papers corpus pair cases, byte copies of the base corpus")
    }

    fn bundle(note: &str, pass: &str, refusal: &str) -> Vec<u8> {
        galeed_cli::papers::refusal_bundle(&corpus(note), &corpus(pass), &corpus(refusal)).unwrap()
    }

    #[test]
    fn a_paired_record_gives_its_moment_and_an_unpaired_one_none() {
        use galeed_papers::current::Current;
        let (note, pass, refusal) = (corpus("p021_refusal_paired_note.json"), corpus("p022_refusal_paired_pass.json"), corpus("p023_refusal_paired_refusal.json"));
        let verifier = galeed::json::read_open(&refusal).and_then(|v| v.get("verifier").and_then(Value::as_str).map(str::to_string)).expect("the record's verifier");
        assert_eq!(galeed_papers::pair::refusal_moment(&note, &pass, &refusal, &Current::Key(verifier.clone())), Ok(1250), "the record's own `at`, its verifier current");
        let paired = bundle("p021_refusal_paired_note.json", "p022_refusal_paired_pass.json", "p023_refusal_paired_refusal.json");
        assert_eq!(super::refusal_at(&paired, &Current::Key(verifier.clone())), Ok(1250));
        let unresolved = super::refusal_at(&paired, &Current::Unresolved).expect_err("unresolved");
        assert!(unresolved.starts_with(super::R_UNPAIRED) && unresolved.contains("VERIFIER_UNRESOLVED"), "{unresolved}");
        let unpaired = super::refusal_at(&bundle("p036_refusal_note_mismatch_note.json", "p037_refusal_note_mismatch_pass.json", "p038_refusal_note_mismatch_refusal.json"), &Current::Key(verifier)).expect_err("unpaired");
        assert!(unpaired.starts_with(super::R_UNPAIRED), "{unpaired}");
        assert_eq!(super::refusal_at(b"{}", &Current::Unresolved).err().as_deref(), Some(super::R_BUNDLE));
    }
}

pub fn kits_unread(kits: &str) -> bool {
    !kits.trim().is_empty() && !galeed_store::local::is_dir(std::path::Path::new(kits.trim()))
}
