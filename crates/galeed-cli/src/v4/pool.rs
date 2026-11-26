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
    let mut parts = vec![crate::basisgen::reader_window(chain, registry, &keys, 0)];
    let root = match bound_document(logs, &id.final_addr) {
        Some(document) => {
            parts.push(document.basis.clone());
            document.root.clone()
        }
        None => record_root(logs, listed),
    };
    (root, parts)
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


pub fn reader_scan(net: &Net, logs: &ro::Logs, chain: u64, registry: &str, listed: &str, id: &ro::Identity) -> Result<Result<(String, Value, ledger::Scanned), Value>, Misuse> {
    reader_scan_from(net, logs, chain, registry, listed, id, member_basis(logs, chain, registry, listed, id))
}

#[allow(clippy::too_many_arguments)]
pub fn reader_scan_from(net: &Net, logs: &ro::Logs, chain: u64, registry: &str, listed: &str, id: &ro::Identity, first: (String, Vec<Value>)) -> Result<Result<(String, Value, ledger::Scanned), Value>, Misuse> {
    let (root, parts) = first;
    let first = scan_at(net, &root, &parts)?;
    let own = record_root(logs, listed);
    if let Ok((_, _, ledger::Scanned::Input { value, .. })) = &first {
        let keys = member_keys(logs, listed, id);
        let retired = bound_document(logs, &id.final_addr).is_some_and(|d| audit::read_input(value).is_some_and(|i| galeed::audit::has_retirement(&audit::Input { root: lower(&root), ..i }, &d.judge)));
        if root != own && (retired || !holds_a_key(value, &root, &keys)) {
            return scan_at(net, &own, &[crate::basisgen::reader_window(chain, registry, &keys, 0)]);
        }
    }
    Ok(first)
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


fn scan_at(net: &Net, root: &str, parts: &[Value]) -> Result<Result<(String, Value, ledger::Scanned), Value>, Misuse> {
    let basis = match crate::basisgen::with_heads(net, parts)? {
        Ok(b) => b,
        Err(face) => return Ok(Err(face)),
    };
    let scanned = ledger::scan_input(net, &basis, root)?;
    Ok(Ok((root.to_string(), basis, scanned)))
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
    let (root, basis, scanned) = match reader_scan(net, logs, chain, registry, listed, id)? {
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
                None => Err(no_lineage_face(listed)),
            },
            _ => Err(audit::no_label()),
        },
    })
}

fn member_entries(input: &audit::Input, root: &str) -> Option<Vec<Vec<u8>>> {
    ledger::of_member(&ledger::by_seq(audit::carried(input).into_iter().map(<[u8]>::to_vec).collect()), root)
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

fn latest_block(report: &Value) -> Option<u64> {
    arr_at(report, n::K_ANCHORED).iter().flat_map(|r| arr_at(r, n::J_ANCHORS).iter().filter_map(|a| a.get("blockNumber").and_then(|v| if let Value::Int(x) = v { Some(*x) } else { None }))).max()
}

pub fn latest_next(report: &Value, lineage: &std::collections::BTreeSet<String>, entries: &[Vec<u8>], untested: &[galeed_scan::scan::Candidate], tested: &std::collections::BTreeSet<String>) -> Latest {
    let signed_by_lineage = |b: &[u8]| audit::signed_of(b).is_some_and(|s| lineage.iter().any(|k| k.eq_ignore_ascii_case(&s.judge)));
    let mut ours: std::collections::BTreeSet<String> = entries.iter().map(|b| hexform::encode(&cryptox::sha256(b))).collect();
    ours.extend(untested.iter().filter(|c| c.bytes.as_deref().is_some_and(signed_by_lineage)).map(|c| c.hash.to_ascii_lowercase()));
    let mut newest: Vec<&galeed_scan::scan::Candidate> = untested.iter().filter(|c| ours.contains(&c.hash.to_ascii_lowercase())).collect();
    newest.sort_by(|a, b| b.block_number.cmp(&a.block_number).then_with(|| b.tx.cmp(&a.tx)));
    let Some(top) = newest.first().map(|c| c.block_number) else { return Latest::Read(latest_anchor(report)) };
    if latest_block(report).is_some_and(|b| b >= top) {
        return Latest::Read(latest_anchor(report));
    }
    match newest.into_iter().find(|c| !tested.contains(&c.hash.to_ascii_lowercase())) {
        Some(c) => Latest::Test(c.hash.to_ascii_lowercase()),
        None => Latest::Read(latest_anchor(report)),
    }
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

pub(super) fn track_face(state: &str, entry_id: Option<&String>, version: Value) -> Value {
    cmd::obj(vec![(n::K_ENTRY_ID, entry_id.map_or(Value::Null, |i| cmd::s(i))), (n::K_STATE, cmd::s(state)), (n::J_VERSION, version)])
}

pub fn guild_pointer_test<'a>(chain: u64, logs: &'a ro::Logs, guild: &'a str) -> impl Fn(&str) -> bool + 'a {
    move |p: &str| ro::pointer(p).is_some_and(|(c, a)| c == chain && { let id = ro::resolve_identity(logs, a); id.final_addr == guild })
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

pub(super) fn record_engagement(path: &OsString, mut rows: Vec<Value>, row: Value) -> Result<u64, Misuse> {
    rows.push(row);
    cmd::write(path, &cmd::canon(&cmd::obj(vec![(n::K_ENGAGEMENTS, Value::Arr(rows))]))?)?;
    Ok(engagements_of(path)?.map_or(0, |r| r.len() as u64))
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
    fn a_ledger_with_no_genesis_is_left_out_of_the_pool() {
        let m = Privkey::from_bytes(&[7u8; 32]).unwrap();
        let ma = hexform::encode(&m.address());
        let sign = |b: &[u8]| galeed::sign::sign_as(&m, b, galeed::literals::SEAT_JUDGE, galeed::LAW).map(|s| hexform::encode(&s.sig));
        let genesis = envelope::assemble(&ma, galeed::body::GENESIS, 0, None, Value::Obj(vec![("statement_md".into(), Value::Str("席".into()))]), sign).unwrap().unwrap();
        let text = "约法";
        let track = Value::Obj(vec![(n::T_KIND.into(), Value::Str(n::TRACK_GUILD.into())), (n::T_POINTER.into(), Value::Str(ro::pointer_string(CHAIN, A)))]);
        let body = Value::Obj(vec![(n::B_TEXT_MD.into(), Value::Str(text.into())), (n::B_TRACK.into(), track), (n::B_VERSION.into(), Value::Int(1))]);
        let pool_copy = envelope::assemble(&ma, galeed::body::AMANAH, 1, Some(&hexform::encode(&cryptox::sha256(&genesis))), body, sign).unwrap().unwrap();
        let sha = hexform::encode(&cryptox::sha256(text.as_bytes()));
        let anchored = |es: &[&Vec<u8>]| {
            let rows = es.iter().map(|e| Value::Obj(vec![(n::J_ANCHORS.into(), Value::Arr(vec![Value::Int(1)])), (n::K_ENTRY_ID.into(), Value::Str(hexform::encode(&cryptox::sha256(e))))])).collect();
            Value::Obj(vec![(n::K_ANCHORED.into(), Value::Arr(rows))])
        };
        let none = ro::Logs::default();
        let of_guild = guild_pointer_test(CHAIN, &none, A);
        let lone = [pool_copy.clone()];
        let why = super::seat_why(&lone, &anchored(&[&pool_copy]), &ma, &of_guild, &sha);
        assert_eq!(why.map(|(w, (k, said))| (w, k, said)), Some((n::EXCLUDE_NO_LINEAGE, n::R_LISTED, Value::Str(ma.clone()))), "无创世:立不起世系,具名排除");
        let whole = [genesis.clone(), pool_copy.clone()];
        assert_eq!(super::seat_why(&whole, &anchored(&[&genesis, &pool_copy]), &ma, &of_guild, &sha), None, "有创世、池副本锚过:进池");
    }

    #[test]
    fn a_pool_copy_made_before_a_hand_over_is_the_guild_s() {
        let logs = succeeded(A, B, 3);
        let of_guild = guild_pointer_test(CHAIN, &logs, B);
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
