use super::*;

#[derive(Clone, Debug)]
pub struct MemberLedger {
    pub root: String,
    pub basis: Value,
    pub report: Value,
    pub entries: Vec<Vec<u8>>,
    pub lineage: std::collections::BTreeSet<String>,
}

pub fn member_basis(logs: &ro::Logs, chain: u64, registry: &str, listed: &str, id: &ro::Identity) -> (String, Vec<Value>) {
    let keys = member_keys(logs, listed, id);
    match bound_document(logs, &id.final_addr) {
        Some(document) => (document.root.clone(), vec![crate::basisgen::reader_window(chain, registry, &keys, 0), document.basis.clone()]),
        None => (record_root(logs, listed), home_parts(chain, registry, &keys)),
    }
}

pub fn home_parts(chain: u64, registry: &str, keys: &[String]) -> Vec<Value> {
    let kept = crate::net::acting_now().map(|(d, a)| crate::net::home_kept_at(&d, &a)).unwrap_or_default();
    let mut parts = vec![crate::basisgen::reader_window(chain, registry, keys, 0)];
    for row in crate::net::reader_rows().into_iter().filter(|r| r.chain != chain) {
        let reg = kept.iter().find(|c| c.chain_id == row.chain).map_or_else(|| lower(registry), |c| hexform::encode(&c.registry));
        parts.push(crate::basisgen::reader_window(row.chain, &reg, keys, 0));
    }
    parts
}

fn record_root(logs: &ro::Logs, listed: &str) -> String {
    ro::record_keys(logs, &lower(listed)).into_iter().next().map_or_else(|| lower(listed), |k| lower(&k))
}

pub fn member_keys(logs: &ro::Logs, listed: &str, id: &ro::Identity) -> Vec<String> {
    let mut keys: Vec<String> = ro::record_keys(logs, &lower(listed));
    for k in id.trail.iter().chain([&id.final_addr]).map(|k| lower(k)).chain([lower(listed)]) {
        if !keys.contains(&k) {
            keys.push(k);
        }
    }
    keys
}

pub fn bound_document(logs: &ro::Logs, at: &str) -> Option<ro::JudgeDoc> {
    let ro::JudgeReading::Judge { document, .. } = ro::judge_of(logs, at) else { return None };
    let p = logs.candidate_of(&lower(at), ro::Kind::Judge)?;
    (ro::current_at(logs, &document.judge, (p.block_number, p.log_index)) == document.judge).then(|| (*document).clone())
}


pub type Seen = (String, Value, ledger::Scanned, ReaderChains);

pub fn reader_scan(net: &Net, logs: &ro::Logs, chain: u64, registry: &str, listed: &str, id: &ro::Identity) -> Result<Result<Seen, Value>, Misuse> {
    reader_scan_seen(net, logs, chain, registry, listed, id, member_basis(logs, chain, registry, listed, id))
}

#[allow(clippy::too_many_arguments)]
pub fn reader_scan_from(net: &Net, logs: &ro::Logs, chain: u64, registry: &str, listed: &str, id: &ro::Identity, first: (String, Vec<Value>)) -> Result<Result<(String, Value, ledger::Scanned), Value>, Misuse> {
    Ok(reader_scan_seen(net, logs, chain, registry, listed, id, first)?.map(|(root, basis, scanned, _)| (root, basis, scanned)))
}

#[allow(clippy::too_many_arguments)]
pub fn reader_scan_seen(net: &Net, logs: &ro::Logs, chain: u64, registry: &str, listed: &str, id: &ro::Identity, first: (String, Vec<Value>)) -> Result<Result<Seen, Value>, Misuse> {
    let (root, parts) = first;
    let (first, seen) = scan_at(net, &root, &parts)?;
    let own = record_root(logs, listed);
    if let Ok((_, _, ledger::Scanned::Input { value, .. })) = &first {
        let keys = member_keys(logs, listed, id);
        let retired = bound_document(logs, &id.final_addr).is_some_and(|d| audit::read_input(value).is_some_and(|i| galeed::audit::has_retirement(&audit::Input { root: lower(&root), ..i }, &d.judge)));
        if root != own && (retired || !holds_a_key(value, &root, &keys)) {
            let (got, seen) = scan_at(net, &own, &home_parts(chain, registry, &keys))?;
            return Ok(got.map(|(r, b, s)| (r, b, s, seen)));
        }
    }
    Ok(first.map(|(r, b, s)| (r, b, s, seen)))
}

fn holds_a_key(value: &Value, root: &str, keys: &[String]) -> bool {
    if keys.iter().any(|k| k.eq_ignore_ascii_case(root)) {
        return true;
    }
    let Some(input) = audit::read_input(value) else { return false };
    let input = audit::Input { root: lower(root), ..input };
    let lineage = galeed::audit::lineage_of(&input);
    keys.iter().any(|k| lineage.iter().any(|l| l.eq_ignore_ascii_case(k)))
}


type Scan = Result<(String, Value, ledger::Scanned), Value>;

fn scan_at(net: &Net, root: &str, parts: &[Value]) -> Result<(Scan, ReaderChains), Misuse> {
    let asked = crate::basisgen::chain_ids_of(parts);
    let more = crate::net::reader_rows();
    let _ = crate::basisgen::narrowed_take();
    let wide = (asked.len() > 1 && !more.is_empty()).then(|| Net::of_rows(&more)).transpose()?;
    let over = wide.as_ref().unwrap_or(net);
    let got = scan_lifted(over, root, parts)?;
    let said = crate::basisgen::narrowed_take();
    let mut seen = ReaderChains::default();
    if let Ok((_, basis, scanned, stopped)) = &got {
        seen.read = crate::basisgen::chain_ids_of(std::slice::from_ref(basis)).into_iter().collect();
        if let ledger::Scanned::Failed(face) = scanned {
            for (c, why) in missed_on(over, root, basis, face, *stopped)? {
                seen.read.remove(&c);
                seen.unread.insert(c, why);
            }
        }
    }
    for c in asked.iter().filter(|c| !seen.read.contains(c)) {
        seen.unread.entry(*c).or_insert_with(|| said.iter().find(|(x, _)| x == c).map_or_else(|| galeed_chain::consensus::SOURCING_UNAVAILABLE.to_string(), |(_, w)| w.clone()));
    }
    if asked.len() > 1 {
        reader_chains_put(seen.clone());
    }
    Ok((got.map(|(root, basis, scanned, _)| (root, basis, scanned)), seen))
}

fn missed_on(net: &Net, root: &str, basis: &Value, face: &Value, stopped: Option<u64>) -> Result<Vec<(u64, String)>, Misuse> {
    let why = |face: &Value| crate::codes::said_by(face).unwrap_or_else(|| galeed_chain::consensus::SOURCING_UNAVAILABLE.to_string());
    let mut missed = Vec::new();
    for c in crate::basisgen::chain_ids_of(std::slice::from_ref(basis)) {
        if stopped.is_none_or(|at| at == c) {
            missed.push((c, why(face)));
        } else if let ledger::Scanned::Failed(own) = ledger::scan_input(net, &crate::basisgen::only_chains(basis, &[c]), root)? {
            missed.push((c, why(&own)));
        }
    }
    Ok(missed)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReaderChains {
    pub read: std::collections::BTreeSet<u64>,
    pub unread: std::collections::BTreeMap<u64, String>,
}

impl ReaderChains {
    pub fn asked(&self) -> usize {
        self.read.len() + self.unread.len()
    }

    pub fn merge(&mut self, got: ReaderChains) {
        self.read.extend(got.read.iter().copied());
        for (c, why) in got.unread {
            self.unread.entry(c).or_insert(why);
        }
        let unread: Vec<u64> = self.unread.keys().copied().collect();
        self.read.retain(|c| !unread.contains(c));
    }

    pub fn of_face(v: &Value) -> Option<ReaderChains> {
        let read = arr_at(v, n::K_READ).iter().filter_map(|c| if let Value::Int(x) = c { Some(*x) } else { None }).collect();
        let unread = arr_at(v, n::K_UNREAD_ON).iter().filter_map(|r| Some((int_at(r, n::K_CHAIN)?, str_at(r, n::K_WHY).unwrap_or_default().to_string()))).collect();
        matches!(v, Value::Obj(_)).then_some(ReaderChains { read, unread })
    }

    pub fn face(&self) -> Value {
        let unread = self.unread.iter().map(|(c, why)| Value::Obj(vec![(n::K_CHAIN.to_string(), Value::Int(*c)), (n::K_WHY.to_string(), cmd::s(why))])).collect();
        Value::Obj(vec![(n::K_READ.to_string(), Value::Arr(self.read.iter().map(|c| Value::Int(*c)).collect())), (n::K_UNREAD_ON.to_string(), Value::Arr(unread))])
    }
}

thread_local! {
    static READER_CHAINS: std::cell::RefCell<Option<ReaderChains>> = const { std::cell::RefCell::new(None) };
}

pub fn reader_chains_put(got: ReaderChains) {
    READER_CHAINS.with(|r| {
        r.borrow_mut().get_or_insert_with(ReaderChains::default).merge(got);
    });
}

pub fn reader_chains_take() -> Option<ReaderChains> {
    READER_CHAINS.with(|r| r.borrow_mut().take())
}

fn scan_lifted(net: &Net, root: &str, parts: &[Value]) -> Result<Result<(String, Value, ledger::Scanned, Option<u64>), Value>, Misuse> {
    let basis = match crate::basisgen::heads_narrowed(net, parts)? {
        Ok(b) => b,
        Err(face) => return Ok(Err(face)),
    };
    let (scanned, stopped) = ledger::scan_input_stopped(net, &basis, root)?;
    Ok(Ok((root.to_string(), basis, scanned, stopped)))
}

pub fn member_ledger(net: &Net, logs: &ro::Logs, chain: u64, registry: &str, listed: &str, id: &ro::Identity, by: Whole) -> Result<Result<MemberLedger, Value>, Misuse> {
    let _ = by;
    Ok(member_read(net, logs, chain, registry, listed, id)?.map(|(m, _)| m))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whole {
    Audit,
    Typed,
    Own,
    Served,
}

fn member_read(net: &Net, logs: &ro::Logs, chain: u64, registry: &str, listed: &str, id: &ro::Identity) -> Result<Result<(MemberLedger, audit::Input), Value>, Misuse> {
    let (root, basis, scanned, seen) = match reader_scan(net, logs, chain, registry, listed, id)? {
        Ok(x) => x,
        Err(face) => return Ok(Err(face)),
    };
    Ok(match scanned {
        ledger::Scanned::Failed(face) => Err(face),
        ledger::Scanned::Input { value, .. } => match (ledger::carried_ledger(&value), audit::read_input(&value)) {
            (Some((report, _)), Some(input)) => match member_entries(&input, &root) {
                Some(entries) => {
                    let lineage = audit::lineage_of(&input);
                    Ok((MemberLedger { root, basis, report, entries, lineage }, input))
                }
                None => Err(lineage_missed(listed, &seen)),
            },
            _ => Err(audit::no_label()),
        },
    })
}

fn member_entries(input: &audit::Input, root: &str) -> Option<Vec<Vec<u8>>> {
    ledger::of_member(&ledger::by_seq(audit::kept_carried(input).into_iter().map(<[u8]>::to_vec).collect()), root)
}

pub type Wants = std::rc::Rc<dyn Fn(&str, Option<&[u8]>) -> bool>;

#[derive(Clone, Debug)]
pub struct MemberFast {
    pub ledger: MemberLedger,
    pub untested: Vec<galeed_scan::scan::Candidate>,
}

impl MemberFast {
    pub fn seen(&self) -> Vec<Vec<u8>> {
        let mut all = self.ledger.entries.clone();
        for c in &self.untested {
            let Some(b) = &c.bytes else { continue };
            let Some(s) = audit::signed_of(b) else { continue };
            if self.ledger.lineage.iter().any(|k| k.eq_ignore_ascii_case(&s.judge)) && !all.contains(b) {
                all.push(b.clone());
            }
        }
        all
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Read,
    Prove(std::collections::BTreeSet<String>),
}

pub fn settle_member(f: &audit::Input, untested: &[galeed_scan::fast::Untested], wants: &dyn Fn(&str, Option<&[u8]>) -> bool) -> Step {
    let set = |it: &mut dyn Iterator<Item = &galeed_scan::fast::Untested>| -> std::collections::BTreeSet<String> { it.map(|u| u.hash.clone()).collect() };
    let left = set(&mut untested.iter().filter(|u| u.bytes.as_deref().is_some_and(galeed_scan::fast::always) || wants(&u.hash, u.bytes.as_deref())));
    if !left.is_empty() {
        return Step::Prove(left);
    }
    if let galeed_scan::fast::Structure::Prove(h) = galeed_scan::fast::structure(f, untested) {
        return Step::Prove(h);
    }
    let carried: std::collections::BTreeSet<String> = galeed::audit::carried(f).iter().map(|b| hexform::encode(&cryptox::sha256(b))).collect();
    let bare = set(&mut untested.iter().filter(|u| u.bytes.is_none() && carried.contains(&u.hash.to_ascii_lowercase())));
    if !bare.is_empty() {
        return Step::Prove(bare);
    }
    Step::Read
}

fn undecided_face(listed: &str) -> Value {
    cmd::refused(crate::codes::Reason::Scan, vec![(n::K_TOKEN, cmd::s(n::EXCLUDE_UNDECIDED)), (n::R_LISTED, cmd::s(listed))])
}

pub fn undecided(face: &Value) -> bool {
    face.get(n::K_TOKEN).and_then(Value::as_str) == Some(n::EXCLUDE_UNDECIDED)
}

pub fn read_fast<T>(net: &Net, wants: Wants, mut read: impl FnMut() -> T, input_of: impl Fn(&T) -> Option<&audit::Input>) -> Option<(T, Vec<galeed_scan::scan::Candidate>)> {
    let mut more: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    loop {
        let (w, m) = (wants.clone(), more.clone());
        net.picking(Some(std::rc::Rc::new(move |hash: &str, bytes: Option<&[u8]>| m.contains(hash) || bytes.is_some_and(galeed_scan::fast::always) || w(hash, bytes))));
        let t = read();
        let untested = net.untested();
        net.picking(None);
        let Some(f) = input_of(&t) else { return Some((t, untested)) };
        let left: Vec<galeed_scan::fast::Untested> = untested.iter().map(galeed_scan::scan::Candidate::untested).collect();
        let (w, m) = (wants.clone(), more.clone());
        match settle_member(f, &left, &move |hash: &str, bytes: Option<&[u8]>| m.contains(hash) || w(hash, bytes)) {
            Step::Read => return Some((t, untested)),
            Step::Prove(h) => {
                let before = more.len();
                more.extend(h);
                if more.len() == before {
                    return proof_stopped(t, untested);
                }
            }
        }
    }
}

fn proof_stopped<T, U>(t: T, untested: U) -> Option<(T, U)> {
    let _ = (t, untested);
    None
}


pub fn member_fast(net: &Net, logs: &ro::Logs, chain: u64, registry: &str, listed: &str, id: &ro::Identity, wants: Wants) -> Result<Result<MemberFast, Value>, Misuse> {
    fn input_of(g: &Result<Result<(MemberLedger, audit::Input), Value>, Misuse>) -> Option<&audit::Input> {
        match g {
            Ok(Ok((_, i))) => Some(i),
            _ => None,
        }
    }
    match read_fast(net, wants, || member_read(net, logs, chain, registry, listed, id), input_of) {
        None => Ok(Err(undecided_face(listed))),
        Some((got, untested)) => Ok(got?.map(|(ledger, _)| MemberFast { ledger, untested })),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Latest {
    Read(Option<u64>),
    Test(String),
}

pub fn latest_anchor(report: &Value) -> Option<u64> {
    arr_at(report, n::K_ANCHORED).iter().flat_map(|r| arr_at(r, n::J_ANCHORS).iter().filter_map(|a| a.get(n::L_BLOCK_TIMESTAMP).and_then(|v| if let Value::Int(x) = v { Some(*x) } else { None }))).max()
}

fn latest_block(report: &Value, chain: u64) -> Option<u64> {
    let on = |a: &Value| match a.get("chainId") {
        Some(Value::Int(c)) => *c == chain,
        _ => true,
    };
    arr_at(report, n::K_ANCHORED).iter().flat_map(|r| arr_at(r, n::J_ANCHORS).iter().filter(|a| on(a)).filter_map(|a| a.get("blockNumber").and_then(|v| if let Value::Int(x) = v { Some(*x) } else { None }))).max()
}

pub fn latest_next(report: &Value, lineage: &std::collections::BTreeSet<String>, entries: &[Vec<u8>], untested: &[galeed_scan::scan::Candidate], tested: &std::collections::BTreeSet<String>) -> Latest {
    let signed_by_lineage = |b: &[u8]| audit::signed_of(b).is_some_and(|s| lineage.iter().any(|k| k.eq_ignore_ascii_case(&s.judge)));
    let mut ours: std::collections::BTreeSet<String> = entries.iter().map(|b| hexform::encode(&cryptox::sha256(b))).collect();
    ours.extend(untested.iter().filter(|c| c.bytes.as_deref().is_some_and(signed_by_lineage)).map(|c| c.hash.to_ascii_lowercase()));
    let mut newest: Vec<&galeed_scan::scan::Candidate> = untested.iter().filter(|c| ours.contains(&c.hash.to_ascii_lowercase())).collect();
    newest.sort_by(|a, b| a.chain_id.cmp(&b.chain_id).then_with(|| b.block_number.cmp(&a.block_number)).then_with(|| b.tx.cmp(&a.tx)));
    let mut chains: Vec<u64> = newest.iter().map(|c| c.chain_id).collect();
    chains.dedup();
    for chain in chains {
        let on: Vec<&&galeed_scan::scan::Candidate> = newest.iter().filter(|c| c.chain_id == chain).collect();
        let Some(top) = on.first().map(|c| c.block_number) else { continue };
        if latest_block(report, chain).is_some_and(|b| b >= top) {
            continue;
        }
        if let Some(c) = on.into_iter().find(|c| !tested.contains(&c.hash.to_ascii_lowercase())) {
            return Latest::Test(c.hash.to_ascii_lowercase());
        }
    }
    Latest::Read(latest_anchor(report))
}

pub fn member_latest(net: &Net, logs: &ro::Logs, chain: u64, registry: &str, listed: &str, id: &ro::Identity, f: &MemberFast) -> Result<Result<Option<u64>, Value>, Misuse> {
    let mut tested: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut at = f.clone();
    loop {
        match latest_next(&at.ledger.report, &at.ledger.lineage, &at.ledger.entries, &at.untested, &tested) {
            Latest::Read(t) => return Ok(Ok(t)),
            Latest::Test(h) => {
                tested.insert(h);
                let t = tested.clone();
                at = match member_fast(net, logs, chain, registry, listed, id, std::rc::Rc::new(move |hash: &str, _: Option<&[u8]>| t.contains(&hash.to_ascii_lowercase())))? {
                    Ok(x) => x,
                    Err(face) => return Ok(Err(face)),
                };
            }
        }
    }
}

pub fn all_read(seen: &ReaderChains) -> bool {
    seen.unread.is_empty()
}

fn lineage_missed(listed: &str, seen: &ReaderChains) -> Value {
    if all_read(seen) {
        return no_lineage_face(listed);
    }
    cmd::with(undecided_face(listed), n::K_READER_CHAINS, seen.face())
}

fn no_lineage_face(listed: &str) -> Value {
    cmd::refused(crate::codes::Reason::Scan, vec![(n::K_TOKEN, cmd::s(n::EXCLUDE_NO_LINEAGE)), (n::R_LISTED, cmd::s(listed))])
}

pub fn no_lineage(face: &Value) -> bool {
    face.get(n::K_TOKEN).and_then(Value::as_str) == Some(n::EXCLUDE_NO_LINEAGE)
}

pub(super) fn pool_entry(pile: &[Vec<u8>], report: &Value, of_guild: &dyn Fn(&str) -> bool, sha: &str) -> Value {
    let anchored = |id: &str| arr_at(report, n::K_ANCHORED).iter().any(|r| str_at(r, n::K_ENTRY_ID) == Some(id) && !arr_at(r, n::J_ANCHORS).is_empty());
    match pool_entries(pile, of_guild, sha).into_iter().find(|(id, _)| anchored(id)) {
        Some((id, ver)) => track_face(n::GT_ANCHORED_CURRENT, Some(&id), ver),
        None => track_face(n::GT_NOT_MINTED, None, Value::Null),
    }
}

pub fn pile_of(v: &Value) -> Option<Vec<Vec<u8>>> {
    let list = match v.get(n::I_PILE) {
        Some(Value::Arr(a)) => a,
        _ => match v {
            Value::Arr(a) => a,
            _ => return None,
        },
    };
    list.iter().map(|x| x.as_str().and_then(deployment::code_bytes)).collect()
}

pub fn member_amanah(pile: &[Vec<u8>]) -> Value {
    member_body(pile, None)
}

pub fn guild_track_latest(pile: &[Vec<u8>], pointer: &str) -> Option<(u64, String)> {
    guild_track_latest_where(pile, &|p: &str| p == pointer)
}

pub fn guild_track_latest_where(pile: &[Vec<u8>], of_guild: &dyn Fn(&str) -> bool) -> Option<(u64, String)> {
    pile.iter()
        .filter_map(|b| envelope::accept(b).ok())
        .filter_map(|e| {
            let seq = int_at(&e.value, envelope::KEYS[3]).unwrap_or(0);
            let body = e.body_of_type(galeed::body::AMANAH)?;
            let track = body.get(n::B_TRACK)?;
            (str_at(track, n::T_KIND) == Some(n::TRACK_GUILD) && str_at(track, n::T_POINTER).is_some_and(of_guild)).then(|| {
                let version = int_at(body, n::B_VERSION).unwrap_or(0);
                let sha = str_at(body, n::B_TEXT_MD).map(|t| hexform::encode(&cryptox::sha256(t.as_bytes()))).unwrap_or_default();
                (seq, (version, sha))
            })
        })
        .max_by_key(|(seq, _)| *seq)
        .map(|(_, x)| x)
}

pub fn by_seq(pile: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    ledger::by_seq(pile)
}

pub fn has_guild_track(pile: &[Vec<u8>], pointer: &str) -> bool {
    has_guild_track_where(pile, &|p: &str| p == pointer)
}

pub fn has_guild_track_where(pile: &[Vec<u8>], of_guild: &dyn Fn(&str) -> bool) -> bool {
    guild_pointers(pile).iter().any(|p| of_guild(p))
}

pub fn guild_pointers(pile: &[Vec<u8>]) -> Vec<String> {
    pile.iter()
        .filter_map(|b| envelope::accept(b).ok())
        .filter_map(|e| {
            let track = e.body_of_type(galeed::body::AMANAH)?.get(n::B_TRACK)?.clone();
            if str_at(&track, n::T_KIND) != Some(n::TRACK_GUILD) {
                return None;
            }
            str_at(&track, n::T_POINTER).map(str::to_string)
        })
        .collect()
}

pub(super) fn pool_entries(pile: &[Vec<u8>], of_guild: &dyn Fn(&str) -> bool, sha: &str) -> Vec<(String, Value)> {
    pile.iter()
        .filter_map(|b| envelope::accept(b).ok())
        .filter_map(|e| {
            let body = e.body_of_type(galeed::body::AMANAH)?;
            let track = body.get(n::B_TRACK)?;
            let guild_track = str_at(track, n::T_KIND) == Some(n::TRACK_GUILD) && str_at(track, n::T_POINTER).is_some_and(of_guild);
            let pool_text = str_at(body, n::B_TEXT_MD).is_some_and(|t| hexform::encode(&cryptox::sha256(t.as_bytes())) == sha);
            (guild_track && pool_text).then(|| (hexform::encode(&e.entry_id), body.get(n::B_VERSION).cloned().unwrap_or(Value::Null)))
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Copied {
    Yes,
    No,
    Unread { seen: ReaderChains, failed: bool },
}

static COPIED: std::sync::Mutex<std::collections::BTreeSet<(String, String, String)>> = std::sync::Mutex::new(std::collections::BTreeSet::new());

fn places_of(parts: &[Value]) -> Vec<(u64, String)> {
    let mut out: Vec<(u64, String)> = Vec::new();
    for w in parts.iter().flat_map(|p| arr_at(p, n::I_CHAINS)) {
        let Some(chain) = int_at(w, galeed_scan::venue::KEY_CHAIN_ID) else { continue };
        for at in arr_at(w, n::I_REGISTRIES).iter().filter_map(Value::as_str).map(lower) {
            if !out.contains(&(chain, at.clone())) {
                out.push((chain, at));
            }
        }
    }
    out
}

pub fn carries_copy(entry: &[u8], keys: &[String], of_guild: &dyn Fn(&str) -> bool, sha: &str) -> bool {
    let signed = |e: &galeed::envelope::Entry| {
        str_at(&e.value, envelope::KEYS[2]).is_some_and(|judge| keys.iter().any(|k| k.eq_ignore_ascii_case(judge)))
    };
    envelope::accept(entry).is_ok_and(|e| signed(&e)) && !pool_entries(&[entry.to_vec()], of_guild, sha).is_empty()
}

pub fn copy_on_chain(net: &Net, keys: &[String], parts: &[Value], first: u64, of_guild: &dyn Fn(&str) -> bool, guild: &str, sha: &str) -> Result<Copied, Misuse> {
    let known = (guild.to_ascii_lowercase(), sha.to_ascii_lowercase(), keys.join(","));
    let live = !net.taped_or_replayed();
    let copied = || COPIED.lock().unwrap_or_else(|e| e.into_inner());
    if live && copied().contains(&known) {
        return Ok(Copied::Yes);
    }
    let mut places = places_of(parts);
    places.sort_by_key(|(c, _)| *c != first);
    let mut chains: Vec<u64> = places.iter().map(|(c, _)| *c).collect();
    chains.dedup();
    let more = crate::net::reader_rows();
    let wide = (chains.len() > 1 && !more.is_empty()).then(|| Net::of_rows(&more)).transpose()?;
    let over = wide.as_ref().unwrap_or(net);
    let served = over.served(&chains);
    let topics: Vec<String> = keys.iter().map(|k| n::address_topic(&lower(k))).collect();
    let mut seen = ReaderChains::default();
    let mut failed = false;
    for (chain, registry) in &places {
        if !served.contains(chain) {
            seen.unread.insert(*chain, galeed_chain::consensus::SOURCING_UNAVAILABLE.to_string());
            continue;
        }
        let eps = over.endpoints(&[*chain])?;
        let q = read::LogQuery { firsts: &topics, ..read::LogQuery::of(registry, galeed_venue::abi::ANCHORED, None, eps.start(*chain)) };
        match read::events(&over.wire, &eps, *chain, &q) {
            Ok(logs) => {
                if logs.value.ours.iter().filter_map(read::anchored_row).filter_map(|(_, entry)| entry).any(|entry| carries_copy(&entry, keys, of_guild, sha)) {
                    if live {
                        copied().insert(known);
                    }
                    return Ok(Copied::Yes);
                }
                seen.read.insert(*chain);
            }
            Err(e) => {
                let why = crate::codes::said_by(&cmd::read_refused(crate::codes::Reason::Scan, &e, vec![])).unwrap_or_else(|| galeed_chain::consensus::SOURCING_UNAVAILABLE.to_string());
                failed = true;
                seen.unread.insert(*chain, why);
            }
        }
    }
    Ok(if all_read(&seen) { Copied::No } else { Copied::Unread { seen, failed } })
}

pub(super) fn track_face(state: &str, entry_id: Option<&String>, version: Value) -> Value {
    cmd::obj(vec![(n::K_ENTRY_ID, entry_id.map_or(Value::Null, |i| cmd::s(i))), (n::K_STATE, cmd::s(state)), (n::J_VERSION, version)])
}

pub fn guild_pointer_test<'a>(chains: Vec<u64>, logs: &'a ro::Logs, guild: &'a str) -> impl Fn(&str) -> bool + 'a {
    move |p: &str| ro::pointer(p).is_some_and(|(c, a)| chains.contains(&c) && { let id = ro::resolve_identity(logs, a); id.final_addr == guild })
}


pub fn engagements_of(path: &OsString) -> Result<Result<Vec<Value>, Value>, Misuse> {
    let p = cmd::path(path)?;
    if !galeed_store::local::exists(&p) {
        return Ok(Ok(Vec::new()));
    }
    let v = json::read_open(&cmd::read(path)?);
    Ok(match v.as_ref().map(|v| v.get(n::K_ENGAGEMENTS)) {
        Some(Some(Value::Arr(rows))) => Ok(rows.clone()),
        _ => Err(cmd::refused(crate::codes::Reason::EngagementsUnreadable, vec![])),
    })
}

pub(super) fn record_engagement(path: &OsString, row: Value) -> Result<Result<u64, Value>, Misuse> {
    let _turn = galeed_store::local::changing();
    let mut rows = match engagements_of(path)? {
        Ok(rows) => rows,
        Err(refusal) => return Ok(Err(refusal)),
    };
    rows.push(row);
    let count = rows.len() as u64;
    cmd::write(path, &cmd::canon(&cmd::obj(vec![(n::K_ENGAGEMENTS, Value::Arr(rows))]))?)?;
    Ok(Ok(count))
}



#[cfg(test)]
mod port_tests {
    use super::*;

    const A: &str = "0x00000000000000000000000000000000000000a1";
    const B: &str = "0x00000000000000000000000000000000000000b2";
    const C: &str = "0x00000000000000000000000000000000000000c3";
    const REG: &str = "0x00000000000000000000000000000000000000f5";
    const CHAIN: u64 = 31337;

    fn published(from: &str, document: Vec<u8>, at: u64) -> ro::Publication {
        let word = hexform::encode(&cryptox::keccak256(&document));
        ro::Publication { emitter: from.into(), block_number: at, log_index: 0, document, word }
    }

    fn succeeded(from: &str, to: &str, at: u64) -> ro::Logs {
        ro::Logs {
            declarations: vec![ro::Declaration { emitter: from.into(), block_number: at, log_index: 0, to: to.into() }],
            accessions: vec![ro::Accession { emitter: to.into(), block_number: at, log_index: 1, holder: from.into(), root: from.into() }],
            ..ro::Logs::default()
        }
    }

    #[test]
    fn a_member_with_no_document_is_read_at_its_records_root() {
        let logs = succeeded(A, B, 3);
        let id = ro::resolve_identity(&logs, B);
        assert_eq!(member_basis(&logs, CHAIN, REG, B, &id).0, A, "名册列继任钥 B、无文书:根是记录之根 A");
        let none = ro::Logs::default();
        assert_eq!(member_basis(&none, CHAIN, REG, C, &ro::resolve_identity(&none, C)).0, C, "簿上无记录:即列名之址");
    }

    #[test]
    fn a_member_is_read_at_its_document_root_through_every_key_of_its_record() {
        let doc = crate::v3::judge_doc(B, 5, &format!("0x{}", "22".repeat(32)), A, crate::basisgen::reader_window(CHAIN, REG, &[A.to_string()], 9), &crate::v3::Card::default()).unwrap();
        let logs = ro::Logs { publications: vec![published(B, doc, 4)], ..succeeded(A, B, 3) };
        let id = ro::resolve_identity(&logs, A);
        let (root, parts) = member_basis(&logs, CHAIN, REG, A, &id);
        assert_eq!(root, A);
        let window = json::canonical_text(&parts[0]);
        assert!(window.contains(A) && window.contains(B), "读者窗含名册行与继任钥:{window}");
    }

    #[test]
    fn a_ledger_whose_lineage_holds_no_key_of_the_member_is_a_stranger_s() {
        let m = Privkey::from_bytes(&[7u8; 32]).unwrap();
        let k = Privkey::from_bytes(&[8u8; 32]).unwrap();
        let (ma, ka) = (hexform::encode(&m.address()), hexform::encode(&k.address()));
        let sign = |b: &[u8]| galeed::sign::sign_as(&m, b, galeed::literals::SEAT_JUDGE, galeed::LAW).map(|s| hexform::encode(&s.sig));
        let genesis = envelope::assemble(&ma, galeed::body::GENESIS, 0, None, Value::Obj(vec![("statement_md".into(), Value::Str("席".into()))]), sign).unwrap().unwrap();
        let prev = hexform::encode(&cryptox::sha256(&genesis));
        let body = Value::Obj(vec![("effective".into(), Value::Int(1)), ("kind".into(), Value::Str("keyrotation".into())), ("statement_md".into(), Value::Str("换钥".into())), ("to".into(), Value::Str(ka.clone()))]);
        let succession = envelope::assemble(&ma, galeed::body::SUCCESSION, 1, Some(&prev), body, sign).unwrap().unwrap();
        let input = |entries: &[&Vec<u8>]| {
            let anchors: Vec<Value> = entries.iter().enumerate().map(|(i, e)| Value::Obj(vec![
                ("blockNumber".into(), Value::Int(i as u64 + 1)), ("blockTimestamp".into(), Value::Int(1)), ("chainId".into(), Value::Int(CHAIN)),
                ("entry".into(), Value::Str(hexform::encode(e))), ("hash".into(), Value::Str(hexform::encode(&cryptox::sha256(e)))),
                ("sender".into(), Value::Str(ma.clone())), ("tx".into(), Value::Str(format!("0x{:064x}", i + 1))), ("verdict".into(), Value::Str("counted".into())),
            ])).collect();
            let basis = crate::basisgen::reader_window(CHAIN, REG, &[ma.clone()], 9);
            Value::Obj(vec![("anchors".into(), Value::Arr(anchors)), ("basis".into(), basis), ("root".into(), Value::Str(ma.clone()))])
        };
        let only_genesis = input(&[&genesis]);
        assert!(holds_a_key(&only_genesis, &ma, &[ma.clone()]), "根即本人");
        assert!(!holds_a_key(&only_genesis, &ma, &[A.to_string(), ka.clone()]), "世系里没有成员的钥:陌生人的名片");
        assert!(holds_a_key(&input(&[&genesis, &succession]), &ma, &[ka.clone()]), "继任到达成员的钥即本人的账本");
    }

    #[test]
    fn a_member_whose_genesis_anchor_is_void_still_has_a_lineage() {
        let m = Privkey::from_bytes(&[9u8; 32]).unwrap();
        let ma = hexform::encode(&m.address());
        let sign = |b: &[u8]| galeed::sign::sign_as(&m, b, galeed::literals::SEAT_JUDGE, galeed::LAW).map(|s| hexform::encode(&s.sig));
        let genesis = envelope::assemble(&ma, galeed::body::GENESIS, 0, None, Value::Obj(vec![("statement_md".into(), Value::Str("席".into()))]), sign).unwrap().unwrap();
        let gid = hexform::encode(&cryptox::sha256(&genesis));
        let note = envelope::assemble(&ma, galeed::body::ANNOTATION, 1, Some(&gid), Value::Obj(vec![("note_md".into(), Value::Str("注".into())), ("subject".into(), Value::Str(gid.clone()))]), sign).unwrap().unwrap();
        let record = |entry: &[u8], block: u64, verdict: audit::Verdict| audit::Record { chain_id: CHAIN, block_number: block, block_timestamp: block, tx: format!("0x{block:064x}"), sender: ma.clone(), hash: hexform::encode(&cryptox::sha256(entry)), verdict, entry: Some(entry.to_vec()) };
        let input = audit::Input { root: ma.clone(), anchors: vec![record(&genesis, 9, audit::Verdict::Void), record(&note, 13, audit::Verdict::Counted)], basis: Value::Null };
        let entries = super::member_entries(&input, &ma).expect("the genesis is carried, so the lineage stands");
        assert_eq!(entries, vec![genesis, note], "an entry whose only anchor is VOID is still the member's ledger (galeed/1 §7.4: whatever the record's verdict)");
    }

    #[test]
    fn an_entry_the_retired_key_signs_and_carries_after_retiring_is_not_the_member_s() {
        let m = Privkey::from_bytes(&[9u8; 32]).unwrap();
        let ma = hexform::encode(&m.address());
        let mb = hexform::encode(&Privkey::from_bytes(&[10u8; 32]).unwrap().address());
        let sign = |b: &[u8]| galeed::sign::sign_as(&m, b, galeed::literals::SEAT_JUDGE, galeed::LAW).map(|s| hexform::encode(&s.sig));
        let genesis = envelope::assemble(&ma, galeed::body::GENESIS, 0, None, Value::Obj(vec![("statement_md".into(), Value::Str("席".into()))]), sign).unwrap().unwrap();
        let note = |seq: u64, prev: &[u8], text: &str| {
            let pid = hexform::encode(&cryptox::sha256(prev));
            envelope::assemble(&ma, galeed::body::ANNOTATION, seq, Some(&pid), Value::Obj(vec![("note_md".into(), Value::Str(text.into())), ("subject".into(), Value::Str(pid.clone()))]), sign).unwrap().unwrap()
        };
        let before = note(1, &genesis, "before");
        let hand = {
            let pid = hexform::encode(&cryptox::sha256(&before));
            let body = galeed::json::read_open(format!(r#"{{"to":"{mb}","kind":"keyrotation","effective":0,"statement_md":""}}"#).as_bytes()).unwrap();
            envelope::assemble(&ma, galeed::body::SUCCESSION, 2, Some(&pid), body, sign).unwrap().unwrap()
        };
        let after = note(3, &hand, "after");
        let record = |entry: &[u8], at: u64, verdict: audit::Verdict| audit::Record { chain_id: CHAIN, block_number: at, block_timestamp: at, tx: format!("0x{:064x}", at * 10 + entry.len() as u64), sender: ma.clone(), hash: hexform::encode(&cryptox::sha256(entry)), verdict, entry: Some(entry.to_vec()) };
        let counted = audit::Verdict::Counted;
        for (form, before_at, hand_at, after_at, want) in [
            ("signed and carried a slot after the hand-off", 20, 30, 31, vec![genesis.clone(), before.clone(), hand.clone()]),
            ("carried in the hand-off's second, past the retiring seq", 20, 30, 30, vec![genesis.clone(), before.clone(), hand.clone()]),
            ("carried in the hand-off's second, below the retiring seq", 30, 30, 31, vec![genesis.clone(), before.clone(), hand.clone()]),
        ] {
            let input = audit::Input { root: ma.clone(), anchors: vec![record(&genesis, 10, counted), record(&before, before_at, counted), record(&hand, hand_at, counted), record(&after, after_at, counted)], basis: Value::Null };
            assert_eq!(super::member_entries(&input, &ma).as_ref(), Some(&want), "{form}");
            let report = audit::audit(&input);
            assert_eq!(report.get("entries"), Some(&Value::Int(want.len() as u64)), "{form}: the audit counts the same entries");
        }
        let input = audit::Input { root: ma.clone(), anchors: vec![record(&genesis, 10, audit::Verdict::Void), record(&before, 20, counted), record(&hand, 30, counted), record(&after, 31, counted)], basis: Value::Null };
        assert_eq!(super::member_entries(&input, &ma), Some(vec![genesis.clone(), before.clone(), hand.clone()]), "a void genesis still stands while the retired key's later entry falls away");
    }

    #[test]
    fn a_member_is_in_by_the_one_anchor_that_carries_the_copy_and_by_nothing_else() {
        let (m, x) = (Privkey::from_bytes(&[7u8; 32]).unwrap(), Privkey::from_bytes(&[8u8; 32]).unwrap());
        let of = |k: &Privkey| hexform::encode(&k.address());
        let (ma, xa) = (of(&m), of(&x));
        let copy = |k: &Privkey, seq: u64, text: &str, kind: &str, guild: &str| {
            let sign = |b: &[u8]| galeed::sign::sign_as(k, b, galeed::literals::SEAT_JUDGE, galeed::LAW).map(|s| hexform::encode(&s.sig));
            let track = Value::Obj(vec![(n::T_KIND.into(), Value::Str(kind.into())), (n::T_POINTER.into(), Value::Str(ro::pointer_string(CHAIN, guild)))]);
            let body = Value::Obj(vec![(n::B_TEXT_MD.into(), Value::Str(text.into())), (n::B_TRACK.into(), track), (n::B_VERSION.into(), Value::Int(1))]);
            envelope::assemble(&of(k), galeed::body::AMANAH, seq, Some(&format!("0x{}", "11".repeat(32))), body, sign).unwrap().unwrap()
        };
        let none = ro::Logs::default();
        let of_guild = guild_pointer_test(vec![CHAIN], &none, A);
        let sha = hexform::encode(&cryptox::sha256("约法".as_bytes()));
        let keys = [ma.clone()];
        let held = |e: &[u8], keys: &[String]| carries_copy(e, keys, &of_guild, &sha);
        let own = copy(&m, 1, "约法", n::TRACK_GUILD, A);
        assert!(held(&own, &keys), "his own copy of this version, on this guild's track");
        assert!(held(&copy(&m, 6, "约法", n::TRACK_GUILD, A), &keys), "the same copy signed again further on, or beside another at the same place, is still his");
        assert!(held(&own, &[xa.clone(), ma.clone()]), "signed with any key of his record");
        for (what, e) in [("an older version", copy(&m, 1, "旧约法", n::TRACK_GUILD, A)), ("another guild's", copy(&m, 1, "约法", n::TRACK_GUILD, C)), ("a covenant of his own", copy(&m, 1, "约法", "own", A)), ("a stranger's", copy(&x, 1, "约法", n::TRACK_GUILD, A))] {
            assert!(!held(&e, &keys), "victim: a party whose seat goes to a judge who never took this covenant: {what}");
        }
        let mut broken = own.clone();
        let at = broken.iter().rposition(|b| b.is_ascii_digit()).unwrap();
        broken[at] = if broken[at] == b'1' { b'2' } else { b'1' };
        assert!(!held(&broken, &keys), "a copy whose signature does not stand");
    }

    #[test]
    fn one_pointer_test_takes_the_guilds_chain_set() {
        let logs = succeeded(A, B, 3);
        let of_guild = guild_pointer_test(vec![CHAIN, 1], &logs, B);
        assert!(of_guild(&ro::pointer_string(1, A)) && of_guild(&ro::pointer_string(CHAIN, B)), "集合里的两条链都认");
        assert!(!of_guild(&ro::pointer_string(42, B)), "集合外的链不认");
    }

    #[test]
    fn a_pool_copy_made_before_a_hand_over_is_the_guild_s() {
        let logs = succeeded(A, B, 3);
        let of_guild = guild_pointer_test(vec![CHAIN], &logs, B);
        assert!(of_guild(&ro::pointer_string(CHAIN, A)), "交接前的指针");
        assert!(of_guild(&ro::pointer_string(CHAIN, B)));
        assert!(!of_guild(&ro::pointer_string(CHAIN, C)));
        assert!(!of_guild(&ro::pointer_string(1, A)), "他链");
    }


    #[test]
    fn a_covenant_naming_another_guild_or_chain_is_kept_back() {
        let doc = covenant_doc(B, CHAIN, 1, 1, "约法", Vec::new(), None).unwrap();
        assert_eq!(covenant_refusal(&doc, B, CHAIN), None);
        assert_eq!(covenant_refusal(&doc, C, CHAIN), Some(ro::E_GUILDAMANAH_GUILD_MISMATCH));
        assert_eq!(covenant_refusal(&doc, B, 1), Some(ro::E_GUILDAMANAH_CHAIN_MISMATCH));
    }

    #[test]
    fn a_republish_carries_back_what_other_tools_wrote() {
        let base = Value::Obj(vec![
            ("judges".into(), Value::Arr(vec![Value::Obj(vec![("addr".into(), Value::Str(A.into())), ("x-note".into(), Value::Str("n".into()))])])),
            ("x-tool".into(), Value::Int(1)),
        ]);
        let edited = Value::Obj(vec![("judges".into(), Value::Arr(vec![Value::Str(A.into()), Value::Str(C.into())]))]);
        let got = carried_back(Some(&base), &edited);
        assert_eq!(got.get("x-tool"), Some(&Value::Int(1)));
        let judges = json::canonical_text(got.get("judges").unwrap());
        assert!(judges.contains("x-note") && judges.contains(C), "{judges}");
    }
}

#[cfg(test)]
mod latest_by_chain_tests {
    use super::*;

    fn cand(chain: u64, block: u64, hash: &str) -> galeed_scan::scan::Candidate {
        galeed_scan::scan::Candidate { chain_id: chain, block_number: block, tx: String::new(), log_index: None, sender: String::new(), hash: hash.into(), bytes: None }
    }

    fn report(anchors: &[(u64, u64)]) -> Value {
        Value::Obj(vec![(n::K_ANCHORED.to_string(), Value::Arr(vec![Value::Obj(vec![(n::J_ANCHORS.to_string(), Value::Arr(anchors.iter().map(|(c, b)| Value::Obj(vec![("blockNumber".to_string(), Value::Int(*b)), ("chainId".to_string(), Value::Int(*c))])).collect()))])]))])
    }

    #[test]
    fn a_block_on_one_chain_is_never_weighed_against_a_block_on_another() {
        let lineage = std::collections::BTreeSet::new();
        let ours = |h: &str| galeed::hexform::encode(&galeed::cryptox::sha256(h.as_bytes()));
        let entries: Vec<Vec<u8>> = vec![b"a".to_vec(), b"b".to_vec()];
        let untested = vec![cand(1, 50, &ours("a")), cand(10, 900, &ours("b"))];
        let r = report(&[(1, 60), (10, 800)]);
        assert_eq!(latest_next(&r, &lineage, &entries, &untested, &Default::default()), Latest::Test(ours("b")), "chain 10's own newest is past chain 10's anchor");
        let r = report(&[(1, 60), (10, 900)]);
        assert!(matches!(latest_next(&r, &lineage, &entries, &untested, &Default::default()), Latest::Read(_)), "each chain is read to its own top");
        let one = vec![cand(1, 50, &ours("a"))];
        assert_eq!(latest_next(&report(&[(1, 40)]), &lineage, &entries, &one, &Default::default()), Latest::Test(ours("a")), "a ledger on one chain answers as before");
    }
}

#[cfg(test)]
mod reader_chains_tests {
    use super::*;

    #[test]
    fn reads_on_several_chains_merge_and_a_chain_missed_by_any_read_stays_named() {
        let _ = reader_chains_take();
        reader_chains_put(ReaderChains { read: [1].into_iter().collect(), unread: [(10, "sourcing.unavailable".to_string())].into_iter().collect() });
        reader_chains_put(ReaderChains { read: [1, 10].into_iter().collect(), unread: Default::default() });
        reader_chains_put(ReaderChains { read: [1].into_iter().collect(), unread: [(42, "x".to_string())].into_iter().collect() });
        let got = reader_chains_take().expect("recorded");
        assert_eq!(got.read.iter().copied().collect::<Vec<_>>(), vec![1], "链 10 有一本账没读到,不算读了");
        assert_eq!(got.unread.keys().copied().collect::<Vec<_>>(), vec![10, 42]);
        assert_eq!(reader_chains_take(), None, "taken once");
        let face = got.face();
        assert_eq!(face.get(n::K_READ), Some(&Value::Arr(vec![Value::Int(1)])));
        assert_eq!(galeed::json::canonical_text(face.get(n::K_UNREAD_ON).unwrap()), r#"[{"chain":10,"why":"sourcing.unavailable"},{"chain":42,"why":"x"}]"#);
    }

    fn counting_node(chain: u64, head: u64, seen: std::sync::Arc<std::sync::Mutex<Vec<(u64, u64)>>>) -> String {
        node(chain, head, seen, true)
    }

    fn node(chain: u64, head: u64, seen: std::sync::Arc<std::sync::Mutex<Vec<(u64, u64)>>>, gives_logs: bool) -> String {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let url = format!("http://{}/", l.local_addr().expect("addr"));
        std::thread::spawn(move || {
            for st in l.incoming().flatten() {
                let seen = seen.clone();
                std::thread::spawn(move || {
                    let mut st = st;
                    let mut raw = Vec::new();
                    let mut buf = [0u8; 65536];
                    let body = loop {
                        match st.read(&mut buf) {
                            Ok(0) | Err(_) => return,
                            Ok(n) => raw.extend_from_slice(&buf[..n]),
                        }
                        let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
                        let head_text = String::from_utf8_lossy(&raw[..i]).to_string();
                        let len: usize = head_text.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
                        if raw.len() >= i + 4 + len {
                            break raw[i + 4..i + 4 + len].to_vec();
                        }
                    };
                    let answer = |q: &Value| -> Value {
                        let id = q.get("id").cloned().unwrap_or(Value::Null);
                        let hex = |n: u64| Value::Str(format!("0x{n:x}"));
                        if !gives_logs && q.get("method").and_then(Value::as_str) == Some("eth_getLogs") {
                            let error = Value::Obj(vec![("code".into(), Value::Int(4444)), ("message".into(), Value::Str("logs are not served".into()))]);
                            return Value::Obj(vec![("error".into(), error), ("id".into(), id), ("jsonrpc".into(), Value::Str("2.0".into()))]);
                        }
                        let result = match q.get("method").and_then(Value::as_str).unwrap_or_default() {
                            "eth_chainId" => hex(chain),
                            "eth_blockNumber" => hex(head),
                            "eth_getBlockByNumber" => Value::Obj(vec![("hash".into(), Value::Str(format!("0x{}", "ab".repeat(32)))), ("number".into(), hex(head)), ("timestamp".into(), hex(1_700_000_000))]),
                            "eth_getLogs" => {
                                let from = q.get("params").and_then(|p| match p {
                                    Value::Arr(a) => a.first().and_then(|f| f.get("fromBlock")).and_then(Value::as_str).and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok()),
                                    _ => None,
                                });
                                seen.lock().unwrap().push((chain, from.unwrap_or(0)));
                                Value::Arr(Vec::new())
                            }
                            _ => Value::Null,
                        };
                        Value::Obj(vec![("id".into(), id), ("jsonrpc".into(), Value::Str("2.0".into())), ("result".into(), result)])
                    };
                    let out = match json::read_open(&body) {
                        Some(Value::Arr(qs)) => Value::Arr(qs.iter().map(answer).collect()),
                        Some(q) => answer(&q),
                        None => Value::Null,
                    };
                    let text = json::canonical_text(&out);
                    let _ = st.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len()).as_bytes());
                });
            }
        });
        url
    }

    #[test]
    fn a_wide_read_over_two_chains_asks_no_log_below_each_chains_own_start_block() {
        let _ = reader_chains_take();
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let (one, ten) = (counting_node(424_281, 5_000, seen.clone()), counting_node(424_282, 9_000, seen.clone()));
        let rows = vec![crate::net::Row { chain: 424_281, nodes: vec![one.clone()], start: Some(4_000) }, crate::net::Row { chain: 424_282, nodes: vec![ten.clone()], start: Some(8_500) }];
        let wide = Net::of_rows(&rows).unwrap();
        let eps = wide.endpoints(&[424_281, 424_282]).unwrap();
        assert_eq!((eps.start(424_281), eps.start(424_282)), (4_000, 8_500), "each chain's own start block, not one for all");
        let _reader = crate::net::reader_rows_in(rows);
        let key = "0x00000000000000000000000000000000000000bb".to_string();
        let reg = "0x00000000000000000000000000000000000000aa";
        let parts = [crate::basisgen::reader_window(424_281, reg, std::slice::from_ref(&key), 0), crate::basisgen::reader_window(424_282, reg, std::slice::from_ref(&key), 0)];
        let first = Net::of_rows(&[crate::net::Row { chain: 424_281, nodes: vec![one], start: Some(4_000) }]).unwrap();
        let _ = scan_at(&first, &key, &parts).map(|(g, _)| g);
        let asked = seen.lock().unwrap().clone();
        assert!(asked.iter().any(|(c, _)| *c == 424_281) && asked.iter().any(|(c, _)| *c == 424_282), "both chains' logs were asked: {asked:?}");
        for (c, from) in &asked {
            let start = if *c == 424_281 { 4_000 } else { 8_500 };
            assert!(*from >= start, "chain {c} asked from {from}, below its start {start}: {asked:?}");
        }
    }

    #[test]
    fn a_chain_that_gives_its_head_and_refuses_its_logs_is_not_read_and_the_others_are() {
        let reg = "0x00000000000000000000000000000000000000aa";
        let key = "0x00000000000000000000000000000000000000bb".to_string();
        let mut chain = 424_300u64;
        for (first, second) in [(true, true), (true, false), (false, true), (false, false)] {
            let _ = reader_chains_take();
            chain += 2;
            let gives = [(chain, first), (chain + 1, second)];
            let rows: Vec<crate::net::Row> = gives.iter().map(|(c, g)| crate::net::Row { chain: *c, nodes: vec![node(*c, 5_000, Default::default(), *g)], start: Some(4_000) }).collect();
            let _reader = crate::net::reader_rows_in(rows.clone());
            let parts: Vec<Value> = gives.iter().map(|(c, _)| crate::basisgen::reader_window(*c, reg, std::slice::from_ref(&key), 0)).collect();
            let net = Net::of_rows(&rows[..1]).unwrap();
            let (got, seen) = scan_at(&net, &key, &parts).ok().expect("scanned");
            let on = |g: bool| gives.iter().filter(|(_, x)| *x == g).map(|(c, _)| *c).collect::<Vec<_>>();
            assert_eq!((seen.read.iter().copied().collect::<Vec<_>>(), seen.unread.keys().copied().collect::<Vec<_>>()), (on(true), on(false)), "victim: a guild that takes every chain as read: {seen:?}");
            assert!(seen.unread.values().all(|w| w.contains("what=logs")), "each with what was not read on it: {seen:?}");
            assert_eq!(reader_chains_take(), Some(seen), "the whole answer carries the same record");
            assert_eq!(matches!(got, Ok((_, _, ledger::Scanned::Input { .. }))), first && second);
            let (_, alone) = scan_at(&net, &key, &parts[..1]).ok().expect("scanned");
            assert_eq!((alone.asked(), reader_chains_take()), (1, None), "one chain asked: the answer keeps its shape");
        }
    }

    #[test]
    fn a_member_whose_copy_did_not_read_is_told_from_one_on_a_chain_this_home_has_no_node_for() {
        let reg = "0x00000000000000000000000000000000000000aa";
        let key = "0x00000000000000000000000000000000000000bb".to_string();
        for (i, (nodes, want)) in [(2, false), (1, true), (0, false)].into_iter().enumerate() {
            let chain = 424_500u64 + 2 * i as u64;
            let mut rows = vec![crate::net::Row { chain, nodes: vec![node(chain, 5_000, Default::default(), true)], start: Some(4_000) }];
            if nodes > 0 {
                rows.push(crate::net::Row { chain: chain + 1, nodes: vec![node(chain + 1, 5_000, Default::default(), nodes == 2)], start: Some(4_000) });
            }
            let _reader = crate::net::reader_rows_in(rows.clone());
            let parts: Vec<Value> = [chain, chain + 1].iter().map(|c| crate::basisgen::reader_window(*c, reg, std::slice::from_ref(&key), 0)).collect();
            let net = Net::of_rows(&rows[..1]).unwrap();
            let got = copy_on_chain(&net, std::slice::from_ref(&key), &parts, chain, &|_| true, "0x01", "0x02").ok().expect("asked");
            match got {
                Copied::Unread { seen, failed } => assert_eq!((nodes < 2, failed, seen.unread.contains_key(&(chain + 1))), (true, want, true), "{nodes}: victim: a guild whose member is left out of a paid engagement because one question went unanswered"),
                Copied::No => assert_eq!(nodes, 2, "both read: no copy anywhere"),
                Copied::Yes => panic!("no copy was laid"),
            }
        }
    }

    #[test]
    fn a_scan_asking_two_chains_names_each_chain_it_could_not_read_and_one_chain_leaves_no_record() {
        let _ = reader_chains_take();
        let net = Net::of_rows(&[crate::net::Row { chain: 1, nodes: vec!["http://127.0.0.1:9/".to_string()], start: None }]).unwrap();
        let key = "0x00000000000000000000000000000000000000bb".to_string();
        let one = crate::basisgen::reader_window(1, "0x00000000000000000000000000000000000000aa", std::slice::from_ref(&key), 0);
        let _ = scan_at(&net, &key, std::slice::from_ref(&one)).map(|(g, _)| g);
        assert_eq!(reader_chains_take(), None, "one chain asked: the answer keeps its shape");
        let ten = crate::basisgen::reader_window(10, "0x00000000000000000000000000000000000000aa", std::slice::from_ref(&key), 0);
        let _ = scan_at(&net, &key, &[one, ten]).map(|(g, _)| g);
        let got = reader_chains_take().expect("two chains asked: recorded");
        assert!(got.read.is_empty(), "{got:?}");
        assert_eq!(got.unread.keys().copied().collect::<Vec<_>>(), vec![1, 10], "{got:?}");
    }
}

#[cfg(test)]
mod t51_tests {
    use super::*;

    const M: &str = "0x00000000000000000000000000000000000000a1";
    const REG: &str = "0x00000000000000000000000000000000000000f5";

    #[test]
    fn a_member_with_no_document_is_read_over_every_chain_of_the_readers_home() {
        let logs = ro::Logs::default();
        let id = ro::resolve_identity(&logs, M);
        let rows = vec![crate::net::Row { chain: 1, nodes: vec!["http://127.0.0.1:9/".into()], start: None }, crate::net::Row { chain: 10, nodes: vec!["http://127.0.0.1:8/".into()], start: None }];
        let _reader = crate::net::reader_rows_in(rows);
        let (_, parts) = member_basis(&logs, 10, REG, M, &id);
        assert_eq!(crate::basisgen::chain_ids_of(&parts), vec![1, 10], "承接在第二条链,创世条在首链:读窗要并上读者家的各链");
    }

    #[test]
    fn a_member_s_lineage_is_absent_only_when_every_chain_asked_was_read() {
        let all = ReaderChains { read: [1, 10].into_iter().collect(), unread: Default::default() };
        assert!(no_lineage(&lineage_missed(M, &all)), "各链都读成而没有创世条:无血统");
        let short = ReaderChains { read: [10].into_iter().collect(), unread: [(1, galeed_chain::consensus::SOURCING_UNAVAILABLE.to_string())].into_iter().collect() };
        let face = lineage_missed(M, &short);
        assert!(undecided(&face) && !no_lineage(&face), "有一条链没读到:未读全,不判无血统");
        assert_eq!(json::canonical_text(face.get(n::K_READER_CHAINS).unwrap()), r#"{"read":[10],"unreadOn":[{"chain":1,"why":"unavailable"}]}"#, "点名没读到的链与缘由");
        assert_eq!(ReaderChains::of_face(face.get(n::K_READER_CHAINS).unwrap()), Some(short), "读得回");
    }
}

#[cfg(test)]
mod landed_block_tests {
    use super::*;

    #[test]
    fn an_engagement_recorded_with_its_receipt_reads_back_at_the_block_it_landed_in() {
        let dir = std::env::temp_dir().join(format!("gl-landed-block-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        let file: OsString = dir.join("engagements.json").into_os_string();
        let receipt = json::read_open(br#"{"blockNumber":"0x6b4a2c","status":"0x1","transactionHash":"0x01"}"#).expect("a receipt as a node gives it");
        let row = |block: Value| cmd::obj(vec![(n::K_BLOCK, block), (n::K_KIND, cmd::s(n::ENGAGEMENT_ENGAGE))]);
        record_engagement(&file, row(landed_block(Some(&receipt)))).expect("recorded").expect("rows");
        record_engagement(&file, row(landed_block(None))).expect("recorded").expect("rows");
        let rows = engagements_of(&file).expect("the file reads").expect("rows");
        assert_eq!(row_block(&rows[0]), Some(0x6b4a2c), "victim: a guild whose first draw scans the whole chain from its start because the block the engagement landed in did not read");
        assert!(landed_row(&rows[0]));
        assert_eq!((row_block(&rows[1]), landed_row(&rows[1])), (None, false), "an engagement sent with no receipt has no block");
        let kept = json::read_open(br#"{"block":"0x12","kind":"engage"}"#).expect("a row as homes hold it");
        assert_eq!(row_block(&kept), Some(0x12), "a row already on disk reads as written");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
