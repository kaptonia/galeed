use galeed::json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bench {
    Pointer(String),
    Own(Vec<String>),
    None,
    Unread(&'static str),
}

impl Bench {
    pub fn candidates(&self) -> Vec<String> {
        match self {
            Bench::Own(list) => list.clone(),
            _ => Vec::new(),
        }
    }
    pub fn says(&self) -> &'static str {
        match self {
            Bench::Pointer(_) => SAYS_POINTER,
            Bench::Own(_) => SAYS_OWN,
            Bench::None => SAYS_NONE,
            Bench::Unread(why) => why,
        }
    }
}

pub const NOTE_NOT_HERE: &str = "note-not-here";
pub const PASS_NOT_HERE: &str = "pass-not-here";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaperCheck {
    pub paper: Result<String, String>,
    pub note: Option<String>,
    pub pass: Option<Option<String>>,
    pub pair: String,
}

fn hash_member(b: &[u8], key: &str) -> Option<String> {
    galeed::json::read_open(b)?.get(key)?.as_str().map(str::to_ascii_lowercase)
}

pub fn report_check(data: &std::path::Path, me: &str, raw: Vec<u8>, current: impl FnOnce(&[u8]) -> galeed_papers::current::Current) -> PaperCheck {
    use galeed_papers::{doc, pair};
    let bytes = galeed_cli::papers::report_bytes(raw);
    let paper = doc::check(doc::Kind::Report, &bytes).map(|id| galeed::hexform::encode(&id)).map_err(|r| r.token.name().to_string());
    let hash = hash_member(&bytes, galeed_cli::names::D_NOTE_HASH);
    let note = hash.as_deref().and_then(|h| crate::dossier::note_bytes(data, me, h));
    let pair = match &note {
        None => NOTE_NOT_HERE.to_string(),
        Some(n) => pair::pair(n, &bytes, &current(n)).name().to_string(),
    };
    PaperCheck { paper, note: note.and(hash), pass: None, pair }
}

pub fn refusal_check(data: &std::path::Path, me: &str, raw: &[u8], current: impl FnOnce(&[u8]) -> galeed_papers::current::Current) -> Result<PaperCheck, String> {
    use galeed_cli::papers::RefusalFile;
    use galeed_papers::{doc, pair};
    let id_of = |b: &[u8]| galeed::hexform::encode(&doc::doc_id(b));
    let file = RefusalFile::of(raw).ok_or_else(|| crate::doorcheck::R_BUNDLE.to_string())?;
    let refusal = file.refusal();
    let paper = doc::check(doc::Kind::Refusal, refusal).map(|id| galeed::hexform::encode(&id)).map_err(|r| r.token.name().to_string());
    let (note, pass) = match &file {
        RefusalFile::Bundle { note, pass, .. } => (Some(note.clone()), Some(pass.clone())),
        RefusalFile::Alone(b) => {
            let note = hash_member(b, galeed_cli::names::D_NOTE_HASH).and_then(|h| crate::inbox::find(data, me, &h).ok());
            let pass = note.as_ref().and_then(|n| {
                let want = hash_member(b, galeed_cli::names::D_PASS_HASH)?;
                crate::passes::issued_for(data, me, &n.hash).ok()?.into_iter().find(|p| id_of(p).eq_ignore_ascii_case(&want))
            });
            (note.map(|n| n.bytes), pass)
        }
    };
    let pair = match (&note, &pass) {
        (None, _) => NOTE_NOT_HERE.to_string(),
        (Some(_), None) => PASS_NOT_HERE.to_string(),
        (Some(n), Some(p)) => pair::pair_refusal(n, p, refusal, &current(n)).name().to_string(),
    };
    Ok(PaperCheck { paper, note: note.as_deref().map(id_of), pass: Some(pass.as_deref().map(id_of)), pair })
}

pub fn verifier_current(data: &std::path::Path, me: &str, seat_key: &str, wire: &crate::publish::Wire, note: &[u8]) -> galeed_papers::current::Current {
    use galeed_papers::current::Current;
    let read = galeed::json::read_open(note);
    let named = read.as_ref().and_then(|v| v.get(galeed_cli::names::D_VERIFIER)).and_then(Value::as_str);
    if named.is_some_and(|v| crate::moves::of_record(data, me, v)) {
        return match crate::moves::own_current_here(data, me) {
            Current::Unresolved => Current::Key(seat_key.to_string()),
            known => known,
        };
    }
    let chain = read.as_ref().and_then(|v| v.get(galeed_cli::names::D_CASE)).and_then(galeed_cli::papers::case_seat).map_or(wire.chain_id, |(c, ..)| c);
    let net = if chain == wire.chain_id { crate::publish::net_with_wire(wire) } else { crate::publish::net_with_wire(&crate::endpoints::read_line(data, me, chain)) };
    crate::doorcheck::current_at_door(net.ok().as_ref(), chain, note)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signed {
    pub hash: String,
    pub verifier: String,
    pub scope_md: String,
    pub protocol: String,
    pub deadline: u64,
    pub issued: u64,
    pub entry: Option<String>,
    pub anchored: bool,
}

pub fn signed_for(data: &std::path::Path, me: &str, case_id: &str, rows: &[crate::ledger::Row]) -> Vec<Signed> {
    use galeed_cli::names as n;
    let Some(dir) = galeed_store::places::papers_dir(data, me).map(|p| p.join(galeed_store::places::fixed::NOTES)) else { return Vec::new() };
    let Ok(read) = std::fs::read_dir(&dir) else { return Vec::new() };
    let entries: Vec<(String, String, bool)> = rows
        .iter()
        .filter(|r| r.kind == galeed_papers::literals::DISPATCH)
        .filter_map(|r| {
            let body = galeed::json::read_open(&r.bytes)?.get("body")?.clone();
            Some((body.get(n::D_NOTE_HASH)?.as_str()?.to_ascii_lowercase(), r.entry_id.clone(), r.anchor_tx.is_some() || r.proven))
        })
        .collect();
    let mut out: Vec<Signed> = read
        .flatten()
        .filter_map(|e| {
            let b = galeed_store::local::read(&e.path()).ok()?;
            let (v, id) = galeed_papers::doc::accept(galeed_papers::doc::Kind::Note, &b).ok()?;
            let case = v.get(n::D_CASE)?.get(n::B_ID)?.as_str()?;
            case.eq_ignore_ascii_case(case_id.trim()).then_some(())?;
            let hash = galeed::hexform::encode(&id);
            let minted = entries.iter().find(|(h, _, _)| *h == hash);
            let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
            Some(Signed {
                verifier: text(n::D_VERIFIER),
                scope_md: text(n::D_SCOPE_MD),
                protocol: text(n::D_PROTOCOL),
                deadline: v.get(n::D_DEADLINE).and_then(Value::as_int).unwrap_or(0),
                issued: v.get(n::D_ISSUED).and_then(Value::as_int).unwrap_or(0),
                entry: minted.map(|(_, e, _)| e.clone()),
                anchored: minted.is_some_and(|(_, _, a)| *a),
                hash,
            })
        })
        .collect();
    out.sort_by(|a, b| (a.issued, &a.hash).cmp(&(b.issued, &b.hash)));
    out
}

pub fn with_hand_pointer(frozen: Bench, hand: &str) -> Bench {
    match frozen {
        Bench::None if !hand.trim().is_empty() => Bench::Pointer(hand.trim().to_string()),
        b => b,
    }
}

pub fn deadline_of(at: Option<u64>, now: crate::chaintime::ChainNow) -> Result<Option<u64>, ()> {
    match at {
        Some(n) if n > 0 && now.known() => Ok(Some(n)),
        Some(n) if n > 0 => Err(()),
        _ => Ok(None),
    }
}

pub fn issued_at(now: crate::chaintime::ChainNow) -> u64 {
    now.secs()
}

pub const SAYS_POINTER: &str = "dispatch.bench.pointer";
pub const SAYS_OWN: &str = "dispatch.bench.own";
pub const SAYS_NONE: &str = "dispatch.bench.none";
pub const SAYS_NO_CASE: &str = "dispatch.bench.no-case";
pub const SAYS_VERSIONS_UNREAD: &str = "dispatch.bench.versions-unread";
pub const SAYS_NOT_HIT: &str = "dispatch.bench.version-not-hit";

pub fn bench_of(body: &Value) -> Bench {
    match body.get(crate::amanah::member::BENCH) {
        Some(Value::Str(p)) if !p.trim().is_empty() => Bench::Pointer(p.clone()),
        Some(Value::Arr(list)) => Bench::Own(list.iter().filter_map(|x| x.as_str().filter(|a| galeed::hexform::is_hex20(a)).map(str::to_string)).collect()),
        _ => Bench::None,
    }
}


pub fn dispatch_seat(bench: &Bench, me: &str) -> String {
    match bench {
        Bench::Pointer(p) => galeed_roster::pointer(p).map_or_else(|| me.to_ascii_lowercase(), |(_, g)| g.to_ascii_lowercase()),
        _ => me.to_ascii_lowercase(),
    }
}

pub fn pointer_candidates(line: &crate::publish::Line, registry: &str, pointer: &str) -> Result<Vec<String>, String> {
    let (chain, g) = galeed_roster::pointer(pointer).ok_or_else(|| SAYS_POINTER.to_string())?;
    let (net, eps) = line.open(chain)?;
    let g = g.to_ascii_lowercase();
    let (logs, _) = galeed_cli::service::closure(&net, &eps, chain, registry, std::slice::from_ref(&g)).map_err(|f| galeed_cli::codes::said_by(&f).unwrap_or_default())?;
    let guild = galeed_roster::guild_of(&logs, chain, &g).map_err(|e| e.name().to_string())?;
    Ok(guild.verifiers.iter().map(|r| r.listed.to_ascii_lowercase()).collect())
}

pub fn serving_now(line: &crate::publish::Line, chain: u64, registry: &str, verifier: &str, seat: &str) -> Result<bool, String> {
    let said = |f: galeed::json::Value| galeed_cli::codes::said_by(&f).unwrap_or_default();
    let (net, eps) = line.open(chain)?;
    let current = asked_key(&net, &eps, chain, verifier).map_err(said)?;
    let (r, yes, _) = galeed_cli::service::serves(&net, &eps, chain, registry, &current, seat).map_err(said)?;
    galeed::marks::mark(galeed::marks::Feature::J7);
    match r {
        galeed_papers::service::Reading::Service(_) => Ok(yes),
        galeed_papers::service::Reading::None => Ok(false),
        other => Err(match other {
            galeed_papers::service::Reading::Unread(rej) => rej.token.name().to_string(),
            _ => galeed_papers::service::SERVICE_MISMATCH.to_string(),
        }),
    }
}


fn asked_key(net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, verifier: &str) -> Result<String, Value> {
    galeed_cli::v4::current_of(net, eps, chain, verifier)
}


pub const HELD_NOT_SERVING: &str = "not-serving";

pub fn sign_at_once(line: &crate::publish::Line, chain: u64, registry: &str, verifier: &str, seat: &str) -> Result<(), String> {
    match serving_now(line, chain, registry, verifier, seat) {
        Ok(true) => Ok(()),
        Ok(false) => Err(HELD_NOT_SERVING.to_string()),
        Err(token) => Err(token),
    }
}

pub fn excluded(candidate: &str, parties: &[String]) -> bool {
    galeed_cli::papers::conflict_of(candidate.trim(), parties, &galeed_roster::Logs::default(), &[]).is_some()
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub address: String,
    pub excluded: bool,
    pub in_flight: usize,
}

pub fn candidates(bench: &Bench, parties: &[String], in_flight: &[(String, usize)]) -> Vec<Candidate> {
    bench
        .candidates()
        .into_iter()
        .map(|address| {
            let n = in_flight.iter().find(|(a, _)| a.eq_ignore_ascii_case(&address)).map_or(0, |(_, n)| *n);
            Candidate { excluded: excluded(&address, parties), address, in_flight: n }
        })
        .collect()
}

pub const R_NOTE_UNKEPT: &str = "dispatch-note-unkept";

pub fn note_file_name(note_hash: &str) -> String {
    format!("dispatch-{}{}", note_hash.trim().trim_start_matches("0x").to_ascii_lowercase(), galeed::json::FILE_EXT)
}

pub fn export_note_out(data: &std::path::Path, judge: &str, note_hash: &str, dir: Option<&std::path::Path>, w: &crate::exit::Wire<'_>) -> Result<std::path::PathBuf, String> {
    let local = || crate::dossier::note_bytes(data, judge, note_hash).map(|_| ()).ok_or_else(|| crate::actions::Refusal::named(R_NOTE_UNKEPT.to_string()));
    crate::exit::gate(data, judge, crate::exit::Act::NoteExport, w, &local).map_err(|r| r.name())?;
    export_note(data, judge, note_hash, dir)
}

pub fn export_note(data: &std::path::Path, judge: &str, note_hash: &str, dir: Option<&std::path::Path>) -> Result<std::path::PathBuf, String> {
    let bytes = crate::dossier::note_bytes(data, judge, note_hash).ok_or_else(|| R_NOTE_UNKEPT.to_string())?;
    let id = galeed_papers::doc::check(galeed_papers::doc::Kind::Note, &bytes).map_err(|_| R_NOTE_UNKEPT.to_string())?;
    if !galeed::hexform::encode(&id).eq_ignore_ascii_case(note_hash.trim()) {
        return Err(R_NOTE_UNKEPT.to_string());
    }
    let at = crate::actions::export_dir(data, dir).join(note_file_name(note_hash));
    crate::actions::land_export(&at, &bytes)?;
    Ok(at)
}


pub const STEPS: [&str; 3] = ["note", "entry", "anchor"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Steps {
    pub state: [crate::amanah::StepState; 3],
    pub note: [String; 3],
    pub entry_id: String,
    pub owner: (String, String),
}

impl Steps {
    pub fn next(&self) -> Option<usize> {
        self.state.iter().position(|s| *s != crate::amanah::StepState::Done)
    }


    pub fn done(&self) -> bool {
        self.state.iter().all(|s| *s == crate::amanah::StepState::Done)
    }

    pub fn unanchored(&self) -> bool {
        self.state[1] == crate::amanah::StepState::Done && self.state[2] != crate::amanah::StepState::Done
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    pub case_id: String,
    pub chain_id: u64,
    pub contract: String,
    pub code_hash: String,
    pub seat: u64,
    pub verifier: String,
    pub protocol: String,
    pub scope_md: String,
    pub deadline: u64,
}

pub fn note_members(d: &Draft, judge: &str, issued: u64) -> Vec<(&'static str, galeed::json::Value)> {
    use galeed::json::Value;
    use galeed_cli::names as n;
    vec![
        (n::D_CASE, crate::verdict::subject_ref(d.chain_id, &d.contract, &d.code_hash, &d.case_id, d.seat)),
        (n::D_DEADLINE, Value::Int(d.deadline)),
        (n::D_ISSUED, Value::Int(issued)),
        (n::D_JUDGE, Value::Str(judge.to_string())),
        (n::D_PROTOCOL, Value::Str(d.protocol.clone())),
        (n::D_SCOPE_MD, Value::Str(d.scope_md.clone())),
        (n::D_VERIFIER, Value::Str(d.verifier.clone())),
    ]
}


pub fn entry_body(note_hash: &str, case_id: &str) -> galeed::json::Value {
    galeed_cli::papers::dispatch_body_of(note_hash, Some(case_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hand_pointer_stands_in_for_no_bench_only() {
        let typed = "0x00000000000000000000000000000000000000a1";
        assert_eq!(with_hand_pointer(Bench::None, &format!(" {typed} ")), Bench::Pointer(typed.to_string()), "no bench plus a pointer typed: that pointer");
        assert_eq!(with_hand_pointer(Bench::Own(Vec::new()), typed), Bench::Own(Vec::new()), "a frozen empty list takes none");
        let frozen = "0x00000000000000000000000000000000000000b2";
        assert_eq!(with_hand_pointer(Bench::Pointer(frozen.into()), typed), Bench::Pointer(frozen.into()), "a frozen pointer stays");
        assert_eq!(with_hand_pointer(Bench::None, "  "), Bench::None, "nothing typed: still no bench");
        assert_eq!(with_hand_pointer(Bench::Unread(SAYS_NO_CASE), typed), Bench::Unread(SAYS_NO_CASE), "not read stays not read");
    }

    #[test]
    fn no_bench_and_a_bench_not_read_are_said_apart() {
        assert_eq!(bench_of(&Value::Obj(Vec::new())), Bench::None);
        assert!(Bench::None.candidates().is_empty());
        assert_eq!(Bench::None.says(), SAYS_NONE);
        for why in [SAYS_NO_CASE, SAYS_VERSIONS_UNREAD, SAYS_NOT_HIT] {
            assert_eq!(Bench::Unread(why).says(), why);
            assert!(Bench::Unread(why).candidates().is_empty());
        }
        let said = crate::lang::t(crate::lang::Key::DispatchBenchNone);
        assert!(said.contains("可手填") || said.contains("type a verifier"), "the words leave the typed address open: {said}");
    }

    const A: &str = "0x1111111111111111111111111111111111111111";
    const B: &str = "0x2222222222222222222222222222222222222222";

    fn body(bench: Value) -> Value {
        Value::Obj(vec![(crate::amanah::member::BENCH.to_string(), bench)])
    }

    #[test]
    fn the_deadline_is_the_moment_picked_once_chain_time_is_known() {
        use crate::chaintime::ChainNow;
        assert_eq!(deadline_of(Some(1_800_000_000), ChainNow::at(1_790_000_000)), Ok(Some(1_800_000_000)));
        assert_eq!(deadline_of(Some(1_700_000_000), ChainNow::at(1_790_000_000)), Ok(Some(1_700_000_000)), "过去的时刻照交,签时具名拒");
        assert_eq!(deadline_of(Some(1_800_000_000), ChainNow::at(0)), Err(()), "链时未读不立期限");
        assert_eq!(deadline_of(None, ChainNow::at(1_790_000_000)), Ok(None));
        assert_eq!(deadline_of(Some(0), ChainNow::at(1_790_000_000)), Ok(None));
    }

    #[test]
    fn the_bench_reads_as_a_pointer_or_a_list_and_nothing_else() {
        assert_eq!(bench_of(&body(Value::Str("galeed:guild:1:0xg".into()))), Bench::Pointer("galeed:guild:1:0xg".into()));
        assert_eq!(bench_of(&body(Value::Arr(vec![Value::Str(A.into()), Value::Str(B.into())]))), Bench::Own(vec![A.into(), B.into()]));
        assert_eq!(bench_of(&body(Value::Arr(vec![Value::Str("0xshort".into())]))), Bench::Own(vec![]));
        assert_eq!(bench_of(&Value::Obj(vec![])), Bench::None);
        assert_eq!(bench_of(&body(Value::Str("  ".into()))), Bench::None);
    }

    #[test]
    fn a_party_to_the_case_is_never_dispatched_and_the_row_says_why() {
        let bench = Bench::Own(vec![A.into(), B.into()]);
        let list = candidates(&bench, &[B.to_ascii_uppercase()], &[(A.to_string(), 3)]);
        assert_eq!(list.len(), 2, "排除的那一位**照列**,并写明为什么");
        assert!(!list[0].excluded && list[0].in_flight == 3);
        assert!(list[1].excluded, "大小写不同也是同一个地址");
    }

    #[test]
    fn the_three_steps_never_restart_from_the_top() {
        let mut st = Steps::default();
        assert_eq!(st.next(), Some(0));
        st.state[0] = crate::amanah::StepState::Done;
        st.state[1] = crate::amanah::StepState::Done;
        assert_eq!(st.next(), Some(2), "两步成了就从锚接着走");
        assert!(st.unanchored(), "落了账没锚即标黄");
        st.state[2] = crate::amanah::StepState::Failed;
        assert_eq!(st.next(), Some(2), "败了在原地重试");
        st.state[2] = crate::amanah::StepState::Done;
        assert!(st.done() && !st.unanchored());
        assert_eq!(STEPS.len(), 3);
    }
}

#[cfg(test)]
#[path = "../tests/window_desk/dispatching_pairs_tests.rs"]
pub(crate) mod dispatching_pairs_tests;
