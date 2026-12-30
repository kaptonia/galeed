use crate::roster::{self, Draft, Sent};
use galeed::json::{self, Value};
use galeed_cli::names as n;
use std::path::{Path, PathBuf};

pub const BOOK_FILE: &str = galeed_store::places::fixed::COMPLAINTS;
pub mod file;

pub const REMOVALS_MEMBER: &str = "removals";

pub const DISMISS: &str = "dismiss";
pub const WARN: &str = "warn";
pub const REMOVE: &str = "remove";
pub const DISPOSITIONS: [&str; 3] = [WARN, DISMISS, REMOVE];

pub const R_UNKNOWN: &str = "complaint-unknown";
pub const R_DISPOSITION: &str = "complaint-disposition";
pub const R_NOT_REMOVED: &str = "complaint-not-removed";
pub const R_REASON_EMPTY: &str = "removal-reason-empty";
pub const R_NOT_DISPOSED: &str = "complaint-not-disposed";
pub const R_NEED_PROFILE: &str = "complaint-need-profile";
pub const R_OTHER_JUDGE: &str = "complaint-other-judge";
pub const R_NOT_PRESENTED: &str = "complaint-not-presented";
pub const R_PERIOD_UNREAD: &str = "complaint-period-unread";
pub const R_PERIOD_INVERTED: &str = "complaint-period-inverted";
pub const REFUSALS: [&str; 9] = [R_UNKNOWN, R_DISPOSITION, R_NOT_REMOVED, R_NOT_DISPOSED, R_NEED_PROFILE, R_NOT_PRESENTED, R_PERIOD_UNREAD, R_PERIOD_INVERTED, R_NO_DOC];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Period {
    from: u64,
    to: u64,
}

impl Period {
    pub fn from(self) -> u64 {
        self.from
    }

    pub fn to(self) -> u64 {
        self.to
    }
}

pub fn period(from: &str, to: &str) -> Result<Period, &'static str> {
    let read = |x: &str| galeed::json::int_text(x.trim()).ok_or(R_PERIOD_UNREAD);
    let (from, to) = (read(from)?, read(to)?);
    if from > to {
        return Err(R_PERIOD_INVERTED);
    }
    Ok(Period { from, to })
}

pub mod key {
    pub const ROWS: &str = "rows";
    pub const ID: &str = "id";
    pub const AT: &str = "at";
    pub const JUDGE: &str = "judge";
    pub const PRESENTED: &str = "presented";
    pub const CHECK: &str = "check";
    pub const LEDGER: &str = "ledger";
    pub const DISPOSITION: &str = "disposition";
    pub const NOTE: &str = "note";
    pub const HASH: &str = "hash";
    pub const ANCHOR: &str = "anchor";
    pub const DOC: &str = "dispositionDoc";
    pub const OPEN: &str = "complaintsOpen";
    pub const CLOSED: &str = "complaintsClosed";
    pub const FROM: &str = "fromBlock";
    pub const TO: &str = "toBlock";
    pub const DISPATCHES: &str = "dispatches";
    pub const COMMITTED: &str = "committed";
    pub const REASON: &str = "reason";
    pub const COMPLAINT: &str = "complaint";
    pub const CASE: &str = "case";
    pub const COMPLAINANT: &str = "complainant";
    pub const ROLE: &str = "role";
}

fn s(x: &str) -> Value {
    Value::Str(x.to_string())
}

fn obj(m: Vec<(&str, Value)>) -> Value {
    Value::Obj(m.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn str_at<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Complaint {
    pub id: String,
    pub at: u64,
    pub judge: String,
    pub presented: bool,
    pub check: Value,
    pub ledger: Value,
    pub disposition: String,
    pub note: String,
    pub hash: String,
    pub doc: Value,
    pub anchor: String,
    pub case: String,
    pub complainant: String,
    pub role: String,
}

impl Default for Complaint {
    fn default() -> Complaint {
        Complaint { id: String::new(), at: 0, judge: String::new(), presented: false, check: Value::Null, ledger: Value::Null, disposition: String::new(), note: String::new(), hash: String::new(), doc: Value::Null, anchor: String::new(), case: String::new(), complainant: String::new(), role: String::new() }
    }
}

impl Complaint {
    pub fn face(&self) -> Value {
        let mut m = vec![
            (key::ANCHOR, s(&self.anchor)),
            (key::AT, Value::Int(self.at)),
            (key::CHECK, self.check.clone()),
            (key::DISPOSITION, s(&self.disposition)),
            (key::DOC, self.doc.clone()),
            (key::HASH, s(&self.hash)),
            (key::ID, s(&self.id)),
            (key::JUDGE, s(&self.judge)),
            (key::LEDGER, self.ledger.clone()),
            (key::NOTE, s(&self.note)),
            (key::PRESENTED, Value::Bool(self.presented)),
        ];
        if !self.case.is_empty() {
            m.insert(2, (key::CASE, s(&self.case)));
        }
        if !self.complainant.is_empty() {
            m.push((key::COMPLAINANT, s(&self.complainant)));
            m.push((key::ROLE, s(&self.role)));
        }
        m.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
        obj(m)
    }

    fn of(v: &Value) -> Option<Complaint> {
        Some(Complaint {
            id: str_at(v, key::ID)?.to_string(),
            at: match v.get(key::AT) {
                Some(Value::Int(x)) => *x,
                _ => 0,
            },
            judge: str_at(v, key::JUDGE).unwrap_or_default().to_string(),
            presented: v.get(key::PRESENTED) == Some(&Value::Bool(true)),
            check: v.get(key::CHECK).cloned().unwrap_or(Value::Null),
            ledger: v.get(key::LEDGER).cloned().unwrap_or(Value::Null),
            disposition: str_at(v, key::DISPOSITION).unwrap_or_default().to_string(),
            note: str_at(v, key::NOTE).unwrap_or_default().to_string(),
            hash: str_at(v, key::HASH).unwrap_or_default().to_string(),
            doc: v.get(key::DOC).cloned().unwrap_or(Value::Null),
            anchor: str_at(v, key::ANCHOR).unwrap_or_default().to_string(),
            case: str_at(v, key::CASE).unwrap_or_default().to_ascii_lowercase(),
            complainant: str_at(v, key::COMPLAINANT).unwrap_or_default().to_ascii_lowercase(),
            role: str_at(v, key::ROLE).unwrap_or_default().to_string(),
        })
    }
}

fn book_path(data: &Path, guild: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, &roster::written_address(guild)).map(|p| p.join(BOOK_FILE))
}

pub fn book(data: &Path, guild: &str) -> Result<Vec<Complaint>, String> {
    let Some(v) = crate::kept::load(book_path(data, guild).as_deref())? else { return Ok(Vec::new()) };
    Ok(match v.get(key::ROWS) {
        Some(Value::Arr(a)) => a.iter().filter_map(Complaint::of).collect(),
        _ => Vec::new(),
    })
}

fn write_book(data: &Path, guild: &str, rows: &[Complaint]) -> Result<(), String> {
    let path = book_path(data, guild).ok_or_else(|| guild.to_string())?;
    crate::kept::rewrite(&crate::kept::changing(), &path, &obj(vec![(key::ROWS, Value::Arr(rows.iter().map(Complaint::face).collect()))]))
}

pub fn filed_line(data: &Path, guild: &str, bytes: &[u8], first: crate::publish::Wire) -> crate::publish::Wire {
    let set = crate::endpoints::home_chains(data, guild).unwrap_or_default();
    match file::read(bytes).ok().map(|f| f.chain_id) {
        Some(c) if c != first.chain_id && set.len() > 1 && set.contains(&c) => crate::endpoints::chain_line(data, guild, c).unwrap_or(first),
        _ => first,
    }
}

pub fn received_id(bytes: &[u8]) -> String {
    galeed::hexform::encode(&galeed::cryptox::sha256(bytes))
}


pub fn receive(data: &Path, guild: &str, judge: &str, bytes: &[u8], at: u64, presented: bool, case: Option<&str>) -> Result<String, String> {
    let id = received_id(bytes);
    let mut rows = book(data, guild)?;
    let case = case_of(bytes, presented, case);
    match rows.iter().find(|c| c.id == id) {
        Some(c) if c.judge != roster::written_address(judge) => return Err(R_OTHER_JUDGE.to_string()),
        Some(_) => {}
        None => {
            rows.push(Complaint { id: id.clone(), at, judge: roster::written_address(judge), presented, case, ..Complaint::default() });
            write_book(data, guild, &rows)?;
        }
    }
    galeed::marks::mark(galeed::marks::Feature::G10);
    Ok(id)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Received {
    pub id: String,
    pub before: bool,
    pub check: Option<Value>,
    pub check_added: bool,
    pub own_bench: bool,
    pub filed: file::Filed,
}

#[allow(clippy::too_many_arguments)]
pub fn receive_filed(data: &Path, guild: &str, guild_now: &str, bytes: &[u8], net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, registry: &str, at: u64, now: Option<u64>, draft: &Draft) -> Result<Received, String> {
    let f = file::read(bytes)?;
    let pass = f.attached(file::KIND_PASS).map(file::pass_of).transpose()?;
    let audit = f.attached(file::KIND_AUDIT).map(|b| galeed::json::read_open(b).ok_or_else(|| crate::lang::with_detail(file::R_ATTACHMENT, file::KIND_AUDIT))).transpose()?;
    file::on_chain(&f, net, eps, chain, guild_now)?;
    let id = received_id(bytes);
    let judge = roster::written_address(&f.judge);
    let here = |rows: &[Complaint]| match rows.iter().position(|c| c.id == id) {
        Some(i) if rows[i].judge != judge => Err(R_OTHER_JUDGE.to_string()),
        at => Ok(at),
    };
    let before = book(data, guild)?;
    let due = here(&before)?.is_none_or(|i| before[i].check == Value::Null);
    let mut own_bench = false;
    let check = match f.attached(file::KIND_DISPATCH).filter(|_| due) {
        Some(note) => {
            let (own, current) = arrival(Some((net, eps)), chain, note, draft);
            let case = galeed_papers::doc::accept(galeed_papers::doc::Kind::Note, note).ok().and_then(|(v, _)| v.get(key::CASE).cloned());
            let frozen = match (&audit, &case) {
                (Some(a), Some(c)) => galeed::audit::read_input(a).map(|input| galeed_cli::papers::case_bench(net, eps, chain, registry, c, &input)),
                _ => None,
            };
            let bench = match frozen {
                Some(b) if !matches!(b, galeed_papers::door::Bench::Unresolved) => b,
                _ => {
                    own_bench = true;
                    own
                }
            };
            Some(six_checks(note, pass.as_deref(), audit.as_ref(), bench, current, now))
        }
        None => None,
    };
    let _turn = crate::kept::changing();
    let mut rows = book(data, guild)?;
    let kept = here(&rows)?;
    let check_added = kept.is_some() && check.is_some();
    match kept {
        Some(_) if check.is_none() => {}
        Some(i) => {
            let row = &mut rows[i];
            row.presented = true;
            row.check = check.clone().unwrap_or(Value::Null);
            if row.case.is_empty() {
                row.case = case_of(bytes, true, Some(&f.case_id));
            }
            if row.complainant.is_empty() {
                row.complainant = f.complainant.clone();
                row.role = f.role.clone();
            }
            write_book(data, guild, &rows)?;
        }
        None => {
            let presented = f.presented();
            rows.push(Complaint {
                id: id.clone(),
                at,
                judge,
                presented,
                case: case_of(bytes, presented, Some(&f.case_id)),
                complainant: f.complainant.clone(),
                role: f.role.clone(),
                check: check.clone().unwrap_or(Value::Null),
                ..Complaint::default()
            });
            write_book(data, guild, &rows)?;
        }
    }
    galeed::marks::mark(galeed::marks::Feature::G10);
    Ok(Received { id, before: kept.is_some(), check, check_added, own_bench, filed: f })
}

pub fn received_face(r: &Received) -> Vec<(&'static str, Value)> {
    let mut m = vec![
        (n::K_ID, s(&r.id)),
        (key::COMPLAINANT, s(&r.filed.complainant)),
        (key::ROLE, s(&r.filed.role)),
        (key::JUDGE, s(&r.filed.judge)),
        (key::CASE, s(&r.filed.case_id)),
        (RECEIVED_BEFORE, Value::Bool(r.before)),
        (OWN_BENCH, Value::Bool(r.own_bench)),
        (CHECK_ADDED, Value::Bool(r.check_added)),
    ];
    if let Some(c) = &r.check {
        m.push((key::CHECK, c.clone()));
    }
    m
}

pub const RECEIVED_BEFORE: &str = "receivedBefore";
pub const OWN_BENCH: &str = "ownBench";
pub const CHECK_ADDED: &str = "checkAdded";

fn case_of(bytes: &[u8], presented: bool, case: Option<&str>) -> String {
    let given = case.map(str::trim).filter(|c| !c.is_empty()).map(str::to_ascii_lowercase);
    presented.then(|| note_case(bytes)).flatten().or(given).unwrap_or_default()
}


fn note_case(bytes: &[u8]) -> Option<String> {
    let (v, _) = galeed_papers::doc::accept(galeed_papers::doc::Kind::Note, bytes).ok()?;
    v.get(key::CASE).and_then(|c| str_at(c, n::B_ID)).map(str::to_ascii_lowercase)
}

pub fn set_case(data: &Path, guild: &str, id: &str, case: Option<&str>) -> Result<(), String> {
    let _turn = crate::kept::changing();
    let mut rows = book(data, guild)?;
    let row = rows.iter_mut().find(|c| c.id == id).ok_or_else(|| R_UNKNOWN.to_string())?;
    row.case = case.map(str::trim).unwrap_or_default().to_ascii_lowercase();
    write_book(data, guild, &rows)
}

pub fn bench_of(draft: &Draft) -> galeed_papers::door::Bench {
    let mut v: Vec<String> = draft.verifiers.iter().map(|x| roster::written_address(&x.addr)).collect();
    v.sort();
    v.dedup();
    galeed_papers::door::Bench::Resolved(v)
}

pub fn arrival(line: Option<(&galeed_cli::net::Net, &galeed_chain::endpoints::Endpoints)>, chain: u64, note: &[u8], draft: &Draft) -> (galeed_papers::door::Bench, galeed_papers::current::Current) {
    use galeed_papers::current::Current;
    let Some((net, eps)) = line else { return (bench_of(draft), Current::Unresolved) };
    let mut keys: Vec<String> = Vec::new();
    for v in &draft.verifiers {
        match galeed_cli::v4::chain_record_keys(net, eps, chain, &roster::written_address(&v.addr)) {
            Ok(k) => keys.extend(k),
            Err(_) => return (bench_of(draft), Current::Unresolved),
        }
    }
    keys.sort();
    keys.dedup();
    let verifier = galeed_papers::doc::accept(galeed_papers::doc::Kind::Note, note).ok().and_then(|(v, _)| v.get(n::D_VERIFIER).and_then(Value::as_str).map(str::to_string));
    let current = verifier.and_then(|v| galeed_cli::v4::current_of(net, eps, chain, &v).ok()).map_or(Current::Unresolved, Current::Key);
    (galeed_papers::door::Bench::Resolved(keys), current)
}

pub fn six_checks(note: &[u8], pass: Option<&[u8]>, ledger: Option<&Value>, bench: galeed_papers::door::Bench, current: galeed_papers::current::Current, now: Option<u64>) -> Value {
    let ledger = match ledger {
        None => galeed_papers::door::Ledger::Absent,
        Some(v) => galeed::audit::read_input(v).map_or(galeed_papers::door::Ledger::Invalid, galeed_papers::door::Ledger::Given),
    };
    galeed_papers::door::decide(&galeed_papers::door::Inputs { note, pass, now, ledger, bench, current })
}


pub fn keep_check(data: &Path, guild: &str, id: &str, check: Value) -> Result<(), String> {
    let _turn = crate::kept::changing();
    let mut rows = book(data, guild)?;
    let row = rows.iter_mut().find(|c| c.id == id).ok_or_else(|| R_UNKNOWN.to_string())?;
    if !row.presented {
        return Err(R_NOT_PRESENTED.to_string());
    }
    row.check = check;
    write_book(data, guild, &rows)?;
    galeed::marks::mark(galeed::marks::Feature::G10);
    Ok(())
}

pub fn dispatches_in(p: &crate::quality::Profile, from: u64, to: u64) -> Option<u64> {
    let ids: Vec<String> = p.entries().into_iter().filter(|(_, v)| str_at(v, galeed::envelope::KEYS[1]) == Some(galeed_papers::literals::DISPATCH)).map(|(id, _)| id).collect();
    let report = p.case.report.as_ref()?;
    let anchored: &[Value] = match report.get(n::K_ANCHORED) {
        Some(Value::Arr(a)) => a,
        _ => &[],
    };
    Some(anchored
        .iter()
        .filter(|r| str_at(r, n::K_ENTRY_ID).is_some_and(|id| ids.iter().any(|x| x.eq_ignore_ascii_case(id))))
        .filter(|r| match r.get(n::J_ANCHORS) {
            Some(Value::Arr(a)) => a.iter().any(|x| matches!(x.get(n::L_BLOCK_NUMBER), Some(Value::Int(b)) if *b >= from && *b <= to)),
            _ => false,
        })
        .count() as u64)
}


pub fn ledger_compare_on(net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, p: &crate::quality::Profile, period: Period) -> Value {
    let (from, to) = (period.from(), period.to());
    let mut committed: u64 = 0;
    let mut unread = false;
    let here: Vec<&(crate::watch::Item, crate::watch::Seat)> = p.seats.iter().filter(|(i, _)| i.chain_id == chain).collect();
    let cases: Vec<(String, String)> = here.iter().map(|(i, seat)| (seat.venue_at(i).to_string(), seat.case_id.to_ascii_lowercase())).collect();
    let qs: Vec<galeed_venue::read::LogQuery> = cases.iter().map(|(venue, case)| galeed_venue::read::LogQuery { contract: venue, signature: galeed_venue::abi::COMMITTED, first: Some(case), from_block: from, to_block: Some(to), ..galeed_venue::read::LogQuery::default() }).collect();
    galeed_venue::read::events_ahead(&net.wire, eps, chain, &qs.iter().collect::<Vec<_>>());
    for (i, seat) in here {
        let case = seat.case_id.to_ascii_lowercase();
        let q = galeed_venue::read::LogQuery { contract: seat.venue_at(i), signature: galeed_venue::abi::COMMITTED, first: Some(&case), from_block: from, to_block: Some(to), ..galeed_venue::read::LogQuery::default() };
        match galeed_venue::read::events(&net.wire, eps, chain, &q) {
            Ok(logs) if logs.value.not_ours == 0 => committed += logs.value.ours.iter().filter(|l| galeed_venue::read::committed_row(l).is_some()).count() as u64,
            _ => unread = true,
        }
    }
    obj(vec![
        (key::COMMITTED, if unread { Value::Null } else { Value::Int(committed) }),
        (key::DISPATCHES, dispatches_in(p, from, to).map_or(Value::Null, Value::Int)),
        (key::FROM, Value::Int(from)),
        (key::JUDGE, s(&p.final_addr())),
        (key::TO, Value::Int(to)),
    ])
}

pub fn keep_ledger(data: &Path, guild: &str, id: &str, ledger: Value) -> Result<(), String> {
    let _turn = crate::kept::changing();
    let mut rows = book(data, guild)?;
    let row = rows.iter_mut().find(|c| c.id == id).ok_or_else(|| R_UNKNOWN.to_string())?;
    row.ledger = ledger;
    write_book(data, guild, &rows)?;
    galeed::marks::mark(galeed::marks::Feature::G10);
    Ok(())
}

pub fn disposition_ok(d: &str) -> bool {
    DISPOSITIONS.contains(&d)
}


pub fn disposition_doc(c: &Complaint, disposition: &str, note: &str, at: u64) -> Result<(Value, String), &'static str> {
    let doc = obj(vec![(key::AT, Value::Int(at)), (key::DISPOSITION, s(disposition)), (key::ID, s(&c.id)), (key::JUDGE, s(&c.judge)), (key::NOTE, s(note))]);
    let hash = galeed::hexform::encode(&galeed::cryptox::sha256(&json::canonical(&doc).map_err(|t| t.name())?));
    Ok((doc, hash))
}

pub const R_DISPOSED: &str = "complaint-disposed";
pub const R_ANCHORED: &str = "complaint-anchored";

pub fn dispose_refused(c: &Complaint) -> Option<&'static str> {
    (!c.disposition.is_empty()).then_some(R_DISPOSED)
}


pub fn anchor_refused(c: &Complaint) -> Option<&'static str> {
    if c.disposition.is_empty() {
        Some(R_NOT_DISPOSED)
    } else if !c.anchor.is_empty() {
        Some(R_ANCHORED)
    } else {
        None
    }
}


pub fn dispose(data: &Path, guild: &str, id: &str, disposition: &str, note: &str, at: u64) -> Result<Complaint, String> {
    let _turn = crate::kept::changing();
    if !disposition_ok(disposition) {
        return Err(R_DISPOSITION.to_string());
    }
    let mut rows = book(data, guild)?;
    let row = rows.iter_mut().find(|c| c.id == id).ok_or_else(|| R_UNKNOWN.to_string())?;
    if let Some(r) = dispose_refused(row) {
        return Err(r.to_string());
    }
    let (doc, hash) = disposition_doc(row, disposition, note, at)?;
    row.disposition = disposition.to_string();
    row.note = note.to_string();
    row.hash = hash;
    row.doc = doc;
    let out = row.clone();
    write_book(data, guild, &rows)?;
    galeed::marks::mark(galeed::marks::Feature::G10);
    Ok(out)
}

pub fn removals_of(doc: &Value) -> Vec<(String, String, String)> {
    match doc.get(REMOVALS_MEMBER) {
        Some(Value::Obj(m)) => m
            .iter()
            .map(|(a, v)| (a.clone(), v.get(key::COMPLAINT).and_then(Value::as_str).unwrap_or_default().to_string(), v.get(key::REASON).and_then(Value::as_str).unwrap_or_default().to_string()))
            .collect(),
        _ => Vec::new(),
    }
}

pub fn carry_removal(draft: &mut Draft, c: &Complaint, keys_of: &dyn Fn(&str) -> Vec<String>) -> Result<(), String> {
    if c.disposition != REMOVE {
        return Err(R_NOT_REMOVED.to_string());
    }
    if !reason_ok(&c.note) {
        return Err(R_REASON_EMPTY.to_string());
    }
    let judge = roster::written_address(&c.judge);
    let of = |addr: &str| {
        let a = roster::written_address(addr);
        a == judge || keys_of(&a).iter().any(|k| roster::written_address(k) == judge)
    };
    let rows: Vec<String> = draft.judges.iter().map(|j| roster::written_address(&j.addr)).filter(|a| of(a)).collect();
    if rows.is_empty() {
        return Err(crate::tenure::NOT_LISTED.to_string());
    }
    draft.judges.retain(|j| !rows.contains(&roster::written_address(&j.addr)));
    let mut m: Vec<(String, Value)> = match draft.carried.iter().find(|(k, _)| k == REMOVALS_MEMBER).map(|(_, v)| v.clone()) {
        Some(Value::Obj(m)) => m,
        _ => Vec::new(),
    };
    m.retain(|(k, _)| !rows.contains(k));
    for row in &rows {
        m.push((row.clone(), obj(vec![(key::COMPLAINT, s(&c.id)), (key::REASON, s(&c.note))])));
    }
    m.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    draft.carried.retain(|(k, _)| k != REMOVALS_MEMBER);
    draft.carried.push((REMOVALS_MEMBER.to_string(), Value::Obj(m)));
    galeed::marks::mark(galeed::marks::Feature::G10);
    Ok(())
}

pub fn carry(data: &Path, guild: &str, mut draft: Draft, c: &Complaint, keys_of: &dyn Fn(&str) -> Vec<String>) -> Result<Draft, String> {
    carry_removal(&mut draft, c, keys_of)?;
    crate::desk_action::drafts::keep_roster(data, &roster::written_address(guild), &mut draft)?;
    Ok(draft)
}

pub const R_REMOVE_BY_COMPLAINT: &str = "remove-by-complaint";

pub fn removal_for(data: &Path, guild: &str, listed: &str, keys_of: &dyn Fn(&str) -> Result<Vec<String>, String>, published: &dyn Fn() -> Result<Vec<(String, String)>, String>) -> Result<Option<Complaint>, String> {
    let listed = roster::written_address(listed);
    let disposed: Vec<Complaint> = book(data, guild)?.into_iter().filter(|c| c.disposition == REMOVE).collect();
    if disposed.is_empty() {
        return Ok(None);
    }
    let mut out: Option<Vec<(String, String)>> = None;
    let mut out_now = || -> Result<Vec<(String, String)>, String> {
        if out.is_none() {
            out = Some(published()?);
        }
        Ok(out.clone().unwrap_or_default())
    };
    let mine: Vec<Complaint> = disposed.iter().filter(|c| roster::written_address(&c.judge) == listed).cloned().collect();
    if !mine.is_empty() {
        if let Some(c) = last_received(owed(&mine, &out_now()?)) {
            return Ok(Some(c));
        }
    }
    let keys: Vec<String> = keys_of(&listed)?.iter().map(|k| roster::written_address(k)).collect();
    let of_record: Vec<Complaint> = disposed.into_iter().filter(|c| roster::written_address(&c.judge) == listed || keys.contains(&roster::written_address(&c.judge))).collect();
    if of_record.len() == mine.len() {
        return Ok(None);
    }
    Ok(last_received(owed(&of_record, &out_now()?)))
}

pub fn owed(theirs: &[Complaint], out: &[(String, String)]) -> Vec<Complaint> {
    let gone = |c: &Complaint| out.iter().any(|(_, id)| id.eq_ignore_ascii_case(&c.id));
    let last_out = theirs.iter().filter(|c| gone(c)).map(disposed_at).max();
    theirs.iter().filter(|c| !gone(c) && last_out.is_none_or(|t| disposed_at(c) > t)).cloned().collect()
}

fn disposed_at(c: &Complaint) -> u64 {
    match c.doc.get(key::AT) {
        Some(Value::Int(t)) => *t,
        _ => c.at,
    }
}

fn last_received(owed: Vec<Complaint>) -> Option<Complaint> {
    owed.into_iter().max_by_key(|c| c.at)
}


pub fn removal_stands(data: &Path, guild: &str, listed: &str, keys: &[String]) -> bool {
    let listed = roster::written_address(listed);
    let keys: Vec<String> = keys.iter().map(|k| roster::written_address(k)).collect();
    match book(data, guild) {
        Ok(b) => b.iter().any(|c| c.disposition == REMOVE && (roster::written_address(&c.judge) == listed || keys.contains(&roster::written_address(&c.judge)))),
        Err(_) => true,
    }
}

pub fn published_here(shell: &crate::state::Shell, guild: &str) -> Result<Vec<(String, String)>, String> {
    let at = shell.guild_chain().unwrap_or_else(|| guild.to_string());
    match &shell.roster.logs {
        Some(logs) => Ok(crate::roster::published_removals(logs, &at)),
        None => Err(shell.roster.read_says.clone().unwrap_or_else(|| galeed_cli::names::R_READ.to_string())),
    }
}

pub fn keys_here(shell: &crate::state::Shell, listed: &str) -> Vec<String> {
    row_keys(listed, &shell.quality.profiles, &shell.tenure.seen, shell.tenure.logs.as_ref())
}

pub fn row_keys(listed: &str, profiles: &[crate::quality::Profile], seen: &[roster::Seen], logs: Option<&galeed_roster::Logs>) -> Vec<String> {
    let listed = roster::written_address(listed);
    let mut keys = vec![listed.clone()];
    let mut add = |k: &str| {
        let k = roster::written_address(k);
        if !keys.contains(&k) {
            keys.push(k);
        }
    };
    for p in profiles.iter().filter(|p| roster::written_address(&p.listed) == listed) {
        p.keys().iter().for_each(|k| add(k));
    }
    for x in seen.iter().filter(|x| roster::written_address(&x.listed) == listed) {
        x.keys.iter().for_each(|k| add(k));
    }
    if let Some(logs) = logs {
        galeed_roster::record_keys(logs, &listed).iter().for_each(|k| add(k));
    }
    keys
}

fn reason_ok(note: &str) -> bool {
    !note.trim().is_empty()
}



pub fn anchor_bytes(c: &Complaint) -> Option<Vec<u8>> {
    let bytes = json::canonical(&c.doc).ok().filter(|_| c.doc != Value::Null)?;
    (galeed::hexform::encode(&galeed::cryptox::sha256(&bytes)) == c.hash).then_some(bytes)
}


pub const R_NO_DOC: &str = "complaint-doc-missing";

#[allow(clippy::too_many_arguments)]
pub fn anchor(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, line: &crate::publish::Line, chain: u64, registry: &str, id: &str) -> Result<Sent, Value> {
    let row = book(data, guild).map_err(|e| roster::refused(&e))?.into_iter().find(|c| c.id == id).ok_or_else(|| roster::refused(R_UNKNOWN))?;
    if let Some(r) = anchor_refused(&row) {
        return Err(roster::refused(r));
    }
    let bytes = anchor_bytes(&row).ok_or_else(|| roster::refused(R_NO_DOC))?;
    let sent = roster::anchor_carried(data, guild, key, line, chain, registry, bytes)?;
    let at = sent.calls.clone().unwrap_or_else(|| sent.face.get(galeed_cli::names::K_TX_HASH).and_then(Value::as_str).unwrap_or_default().to_string());
    let _turn = crate::kept::changing();
    let mut rows = book(data, guild).map_err(|e| roster::refused(&e))?;
    if let Some(r) = rows.iter_mut().find(|c| c.id == id) {
        r.anchor = at;
    }
    write_book(data, guild, &rows).map_err(|e| roster::refused(&e))?;
    galeed::marks::mark(galeed::marks::Feature::G10);
    Ok(sent)
}

#[derive(Clone, Debug, Default)]
pub struct Desk {
    pub file: crate::deskcore::picked::Picked<String>,
    pub preview: Option<(String, Result<file::Filed, String>)>,
    pub from: String,
    pub to: String,
    pub open: Option<String>,
    pub filled: (String, bool),
    pub disposition: String,
    pub note: String,
    pub confirming: bool,
    pub says: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_removal_reaches_the_row_of_the_judges_record() {
        let (old, new) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000b2");
        let draft = || Draft { judges: vec![roster::Judge { addr: old.into(), ..Default::default() }], ..Default::default() };
        let c = Complaint { id: "0x01".into(), judge: new.into(), disposition: REMOVE.into(), note: "lied".into(), ..Default::default() };
        let mut d = draft();
        assert_eq!(carry_removal(&mut d, &c, &|_| vec![old.to_string()]), Err(crate::tenure::NOT_LISTED.to_string()), "no key of the row's record is the complaint's");
        assert_eq!(d, draft(), "the draft unchanged");
        carry_removal(&mut d, &c, &|_| vec![old.to_string(), new.to_string()]).expect("the row's record holds the new key");
        assert!(d.judges.is_empty(), "the row is removed");
        let removals = d.carried.iter().find(|(k, _)| k == REMOVALS_MEMBER).map(|(_, v)| v.clone()).unwrap();
        assert!(removals.get(old).is_some() && removals.get(new).is_none(), "keyed by the row's own address: {removals:?}");
    }

    #[test]
    fn a_period_end_past_the_integer_bound_is_refused_where_it_is_typed() {
        let max = galeed::json::INT_MAX.to_string();
        assert_eq!(period("0", &max).map(|p| (p.from(), p.to())), Ok((0, galeed::json::INT_MAX)));
        assert_eq!(period("0", "9007199254740992"), Err(R_PERIOD_UNREAD));
        assert_eq!(period("18446744073709551616", "0"), Err(R_PERIOD_UNREAD));
        assert_eq!(period(" 54 ", "x"), Err(R_PERIOD_UNREAD));
        assert_eq!(period("54", "0"), Err(R_PERIOD_INVERTED));
    }

    #[test]
    fn a_complaint_taken_without_a_note_never_gets_a_finding() {
        let data = std::env::temp_dir().join(format!("galeed-complaint-np-{}", std::process::id()));
        let guild = "0x1111111111111111111111111111111111111111";
        let _ = std::fs::remove_dir_all(&data);
        let plain = receive(&data, guild, "0x2222222222222222222222222222222222222222", b"no note", 1, false, Some("0xABC")).expect("收下");
        assert_eq!(book(&data, guild).expect("簿")[0].case, "0xabc");
        assert_eq!(keep_check(&data, guild, &plain, Value::Bool(true)), Err(R_NOT_PRESENTED.to_string()));
        assert_eq!(book(&data, guild).expect("簿")[0].check, Value::Null, "簿里那一件的结论格照旧是空");
        let shown = receive(&data, guild, "0x2222222222222222222222222222222222222222", b"with note", 2, true, None).expect("收下");
        assert_eq!(book(&data, guild).expect("簿")[1].case, "", "出示的不是一份派遣书、也没给案件:不关联");
        assert_eq!(keep_check(&data, guild, &shown, Value::Bool(true)), Ok(()));
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn the_anchor_carries_the_recorded_disposition_document_whole() {
        let doc = Value::Obj(vec![("disposition".into(), Value::Str("upheld".into())), ("note_md".into(), Value::Str("裁定书".into()))]);
        let bytes = json::canonical(&doc).unwrap();
        let c = Complaint { id: "0xid".into(), doc: doc.clone(), hash: galeed::hexform::encode(&galeed::cryptox::sha256(&bytes)), ..Complaint::default() };
        assert_eq!(anchor_bytes(&c), Some(bytes));
        assert_eq!(anchor_bytes(&Complaint { doc: Value::Null, ..c.clone() }), None, "no document kept: nothing carried");
        assert_eq!(anchor_bytes(&Complaint { hash: "0xother".into(), ..c }), None, "a document that is not the recorded one: nothing carried");
    }

    #[test]
    fn only_three_outcomes_and_no_scores() {
        for d in DISPOSITIONS {
            assert!(disposition_ok(d));
        }
        for d in ["score-3", "", "Warn", "5"] {
            assert!(!disposition_ok(d), "{d}");
        }
    }

    #[test]
    fn a_complaint_is_disposed_once_and_anchored_once() {
        let data = std::env::temp_dir().join(format!("galeed-complaint-once-{}", std::process::id()));
        let guild = "0x1111111111111111111111111111111111111111";
        let _ = std::fs::remove_dir_all(&data);
        let id = receive(&data, guild, "0x2222222222222222222222222222222222222222", b"note", 1, false, None).expect("收下");
        let first = book(&data, guild).unwrap()[0].clone();
        assert_eq!(anchor_refused(&first), Some(R_NOT_DISPOSED), "未处置不锚");
        let done = dispose(&data, guild, &id, REMOVE, "理由", 2).expect("处置");
        assert_eq!(dispose(&data, guild, &id, DISPOSITIONS[0], "改", 3), Err(R_DISPOSED.to_string()), "已处置即拒");
        assert_eq!(book(&data, guild).unwrap()[0].hash, done.hash, "簿上那一处置不动");
        assert_eq!(anchor_refused(&done), None);
        assert_eq!(anchor_refused(&Complaint { anchor: "0xtx".into(), ..done }), Some(R_ANCHORED), "已锚即拒");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_removal_is_carried_with_its_reason_and_the_draft_is_kept() {
        let data = std::env::temp_dir().join(format!("galeed-complaint-carry-{}", std::process::id()));
        let (guild, judge) = ("0x1111111111111111111111111111111111111111", "0x2222222222222222222222222222222222222222");
        let _ = std::fs::remove_dir_all(&data);
        let id = receive(&data, guild, judge, b"note", 1, false, None).expect("收下");
        let nothing = |_: &str| -> Result<Vec<String>, String> { panic!("名字相同不问记录") };
        let none_out = || -> Result<Vec<(String, String)>, String> { Ok(Vec::new()) };
        assert_eq!(removal_for(&data, guild, judge, &nothing, &none_out).unwrap(), None, "未处置不算");
        let c = dispose(&data, guild, &id, REMOVE, "理由", 2).expect("处置");
        assert_eq!(removal_for(&data, guild, judge, &nothing, &none_out).unwrap().map(|x| x.id), Some(id.clone()));
        let d = Draft { judges: vec![roster::Judge { addr: judge.into(), since: String::new(), carried: Vec::new() }], ..Draft::default() };
        let kept = carry(&data, guild, d, &c, &|_| Vec::new()).expect("携带");
        assert!(kept.judges.is_empty());
        assert_eq!(Draft::read(&data, guild).map(|d| d.judges.len()), Some(0), "草稿落盘");
        assert!(Draft::read(&data, guild).unwrap().carried.iter().any(|(k, _)| k == REMOVALS_MEMBER), "理由随名录");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_complaint_is_keyed_by_the_bytes_received() {
        assert_ne!(received_id(b"ab"), received_id(b"ba"), "字数相同的两份来文是两件");
        assert_eq!(received_id(b"ab"), received_id(b"ab"));
    }

    #[test]
    fn a_disposed_removal_stops_every_door_by_any_key_of_the_record() {
        let data = std::env::temp_dir().join(format!("galeed-removal-gate-{}", std::process::id()));
        let guild = "0x1111111111111111111111111111111111111111";
        let (former, current, other) = ("0x2222222222222222222222222222222222222222", "0x3333333333333333333333333333333333333333", "0x4444444444444444444444444444444444444444");
        let _ = std::fs::remove_dir_all(&data);
        let id = receive(&data, guild, former, b"note", 1, false, None).expect("收下");
        dispose(&data, guild, &id, REMOVE, "理由", 2).expect("处置");
        let row = |a: &str| roster::Judge { addr: a.into(), since: String::new(), carried: Vec::new() };
        let mut d = Draft { judges: vec![row(current), row(other)], ..Draft::default() };
        d.write(&data, guild).expect("草稿");
        let keys = |l: &str| -> Result<Vec<String>, String> { Ok(if l == current { vec![former.to_string(), current.to_string()] } else { vec![l.to_string()] }) };
        let none_out = || -> Result<Vec<(String, String)>, String> { Ok(Vec::new()) };
        let refused = crate::tenure::remove_listed(&data, guild, &mut d, current, &keys, &none_out).expect_err("投诉点名前钥,现钥那一行照拒");
        assert_eq!(refused, crate::lang::with_detail(R_REMOVE_BY_COMPLAINT, &id));
        assert_eq!(d.judges.len(), 2, "什么都没动");
        assert_eq!(crate::tenure::remove_listed(&data, guild, &mut d, other, &keys, &none_out), Ok(true), "别的行不受牵连");
        let unread = |_: &str| -> Result<Vec<String>, String> { Err("endpoints-none".to_string()) };
        let mut d2 = Draft { judges: vec![row(current)], ..Draft::default() };
        assert_eq!(crate::tenure::remove_listed(&data, guild, &mut d2, current, &unread, &none_out), Err("endpoints-none".to_string()), "读不到记录不放行");
        assert_eq!(d2.judges.len(), 1);
    }

    fn listed_once(tag: &str, guild: &str, judges: &[&str]) -> (std::path::PathBuf, Draft) {
        let data = std::env::temp_dir().join(format!("galeed-removal-life-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let mut d = Draft { judges: judges.iter().map(|a| roster::Judge { addr: a.to_string(), since: String::new(), carried: Vec::new() }).collect(), ..Draft::default() };
        d.write(&data, guild).expect("草稿");
        (data, d)
    }

    fn removed_by(data: &std::path::Path, guild: &str, judge: &str, text: &[u8], at: u64) -> String {
        let id = receive(data, guild, judge, text, at, false, None).expect("收下");
        dispose(data, guild, &id, REMOVE, "理由", at + 1).expect("处置");
        id
    }

    fn history_of(guild: &str, docs: &[&[u8]]) -> galeed_roster::Logs {
        galeed_roster::Logs { publications: docs.iter().enumerate().map(|(i, d)| galeed_roster::Publication::of(guild, 10 + i as u64, 0, d)).collect(), ..galeed_roster::Logs::default() }
    }

    #[test]
    fn a_removal_carried_out_by_a_published_roster_stops_no_bare_removal() {
        let (guild, judge) = ("0x1111111111111111111111111111111111111111", "0x2222222222222222222222222222222222222222");
        let row = |a: &str| roster::Judge { addr: a.into(), since: String::new(), carried: Vec::new() };
        let mine = |l: &str| -> Result<Vec<String>, String> { Ok(vec![l.to_string()]) };
        let (data, mut d) = listed_once("2", guild, &[judge]);
        let old = removed_by(&data, guild, judge, b"old", 1);
        let out = || -> Result<Vec<(String, String)>, String> { Ok(vec![(judge.to_string(), old.clone())]) };
        assert_eq!(crate::tenure::remove_listed(&data, guild, &mut d, judge, &mine, &out), Ok(true), "执行过的旧张不拦");
        let (data, mut d) = listed_once("1", guild, &[judge]);
        let old = removed_by(&data, guild, judge, b"old", 1);
        let new = removed_by(&data, guild, judge, b"new", 5);
        let out = || -> Result<Vec<(String, String)>, String> { Ok(vec![(judge.to_string(), old.clone())]) };
        assert_eq!(crate::tenure::remove_listed(&data, guild, &mut d, judge, &mine, &out), Err(crate::lang::with_detail(R_REMOVE_BY_COMPLAINT, &new)), "新张拦,点新号");
        let (data, mut d) = listed_once("3", guild, &[judge]);
        let id = removed_by(&data, guild, judge, b"once", 1);
        let c = book(&data, guild).unwrap().into_iter().find(|c| c.id == id).unwrap();
        let carried = carry(&data, guild, d.clone(), &c, &|_| Vec::new()).expect("带入");
        assert!(carried.judges.is_empty());
        d.write(&data, guild).expect("草稿回到已发布的形");
        let nothing_out = || -> Result<Vec<(String, String)>, String> { Ok(Vec::new()) };
        assert_eq!(crate::tenure::remove_listed(&data, guild, &mut d, judge, &mine, &nothing_out), Err(crate::lang::with_detail(R_REMOVE_BY_COMPLAINT, &id)), "没发布仍欠着");
        let (former, current) = ("0x3333333333333333333333333333333333333333", "0x4444444444444444444444444444444444444444");
        let (data, mut d) = listed_once("5", guild, &[current]);
        let keys = |l: &str| -> Result<Vec<String>, String> { Ok(if l == current { vec![former.to_string(), current.to_string()] } else { vec![l.to_string()] }) };
        let old = removed_by(&data, guild, former, b"old", 1);
        let out = || -> Result<Vec<(String, String)>, String> { Ok(vec![(former.to_string(), old.clone())]) };
        assert_eq!(crate::tenure::remove_listed(&data, guild, &mut d, current, &keys, &out), Ok(true), "前钥那张已执行");
        let (data, mut d) = listed_once("5b", guild, &[current, judge]);
        let old = removed_by(&data, guild, former, b"old", 1);
        let new = removed_by(&data, guild, former, b"new", 5);
        let out = || -> Result<Vec<(String, String)>, String> { Ok(vec![(former.to_string(), old.clone())]) };
        assert_eq!(crate::tenure::remove_listed(&data, guild, &mut d, current, &keys, &out), Err(crate::lang::with_detail(R_REMOVE_BY_COMPLAINT, &new)), "前钥的新张照拦");
        assert_eq!(d.judges.len(), 2, "什么都没动");
        let _ = row;
    }

    #[test]
    fn a_removal_disposed_before_the_one_carried_out_went_out_with_it() {
        let (guild, judge) = ("0x1111111111111111111111111111111111111111", "0x2222222222222222222222222222222222222222");
        let mine = |l: &str| -> Result<Vec<String>, String> { Ok(vec![l.to_string()]) };
        let (data, mut d) = listed_once("two", guild, &[judge]);
        let first = removed_by(&data, guild, judge, b"first", 1);
        let carried = removed_by(&data, guild, judge, b"carried", 3);
        let out = || -> Result<Vec<(String, String)>, String> { Ok(vec![(judge.to_string(), carried.clone())]) };
        assert_eq!(crate::tenure::remove_listed(&data, guild, &mut d, judge, &mine, &out), Ok(true), "处置不晚于被带入那张的一并算执行过");
        let _ = first;
        let (data, mut d) = listed_once("later", guild, &[judge]);
        let carried = removed_by(&data, guild, judge, b"carried", 1);
        let later = removed_by(&data, guild, judge, b"later", 3);
        let out = || -> Result<Vec<(String, String)>, String> { Ok(vec![(judge.to_string(), carried.clone())]) };
        assert_eq!(crate::tenure::remove_listed(&data, guild, &mut d, judge, &mine, &out), Err(crate::lang::with_detail(R_REMOVE_BY_COMPLAINT, &later)), "晚于它的仍欠着");
    }

    #[test]
    fn a_guild_written_before_the_change_is_judged_by_the_roster_it_published() {
        let (guild, judge) = ("0x1111111111111111111111111111111111111111", "0x2222222222222222222222222222222222222222");
        let (data, mut d) = listed_once("old", guild, &[judge]);
        let old = removed_by(&data, guild, judge, b"old", 1);
        let draft_bytes = std::fs::read(Draft::path(&data, guild).unwrap()).unwrap();
        assert!(!String::from_utf8_lossy(&draft_bytes).contains(REMOVALS_MEMBER));
        let published = format!("{{\"chainId\":11155111,\"guild\":\"{guild}\",\"issued\":1700000000,\"judges\":[],\"kind\":\"galeed.roster/1\",\"removals\":{{\"{judge}\":{{\"complaint\":\"{old}\",\"reason\":\"理由\"}}}}}}");
        let relisted = format!("{{\"chainId\":11155111,\"guild\":\"{guild}\",\"issued\":1700000100,\"judges\":[\"{judge}\"],\"kind\":\"galeed.roster/1\"}}");
        let logs = history_of(guild, &[published.as_bytes(), relisted.as_bytes()]);
        let out = roster::published_removals(&logs, guild);
        assert_eq!(out, vec![(judge.to_string(), old.clone())], "名录史里那一版点了旧张");
        let mine = |l: &str| -> Result<Vec<String>, String> { Ok(vec![l.to_string()]) };
        assert_eq!(crate::tenure::remove_listed(&data, guild, &mut d, judge, &mine, &|| Ok(out.clone())), Ok(true));
    }

    #[test]
    fn a_row_listed_again_goes_out_without_its_old_removal() {
        let (guild, back, still) = ("0x1111111111111111111111111111111111111111", "0x2222222222222222222222222222222222222222", "0x3333333333333333333333333333333333333333");
        let why = |id: &str| Value::Obj(vec![(key::COMPLAINT.to_string(), s(id)), (key::REASON.to_string(), s("理由"))]);
        let carried = vec![(REMOVALS_MEMBER.to_string(), Value::Obj(vec![(back.to_string(), why("0xaa")), (still.to_string(), why("0xbb"))]))];
        let row = |a: &str| roster::Judge { addr: a.into(), since: String::new(), carried: Vec::new() };
        let d = Draft { judges: vec![row(back)], carried: carried.clone(), ..Draft::default() };
        let out = removals_of(&d.doc(guild, 1, 1));
        assert_eq!(out, vec![(still.to_string(), "0xbb".to_string(), "理由".to_string())], "再入的那一行不带旧条目");
        let d = Draft { judges: vec![row(back), row(still)], carried: carried.clone(), ..Draft::default() };
        assert!(d.doc(guild, 1, 1).get(REMOVALS_MEMBER).is_none(), "无行在外即无 removals");
        let data = std::env::temp_dir().join(format!("galeed-removal-relisted-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let mut d = Draft { judges: vec![row(back)], carried, ..Draft::default() };
        d.write(&data, guild).expect("草稿");
        let mut kept = Draft::read(&data, guild).unwrap();
        kept.judges.clear();
        assert_eq!(removals_of(&kept.doc(guild, 1, 1)), vec![(still.to_string(), "0xbb".to_string(), "理由".to_string())], "其后裸除名不把旧理由带出门");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_remove_key_with_no_history_held_reads_it_and_the_removal_waits_for_it() {
        let judge = "0x2222222222222222222222222222222222222222";
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0u8; 16], "judge");
        let mut s = crate::state::Shell::new(d.clone());
        s.opened();
        s.set_current(&me).unwrap();
        let row = roster::Judge { addr: judge.into(), since: String::new(), carried: Vec::new() };
        let mut draft = Draft { judges: vec![row], ..Draft::default() };
        draft.write(&d, &me).expect("草稿");
        s.roster.draft = Some(draft.clone());
        let id = removed_by(&d, &me, judge, b"old", 1);
        let due = || roster::RemoveDue::Roster { guild: me.clone(), listed: judge.to_string() };
        let wait = crate::window::desk::roster::removal_waits;
        assert!(wait(&mut s, due()), "史没读即等");
        let run = s.reader.in_flight_serial(crate::state::READ_ROSTER);
        assert!(run.is_some(), "这一下起了一趟名录史读");
        assert!(wait(&mut s, due()), "读着时再按仍等");
        assert_eq!(s.reader.in_flight_serial(crate::state::READ_ROSTER), run, "只一趟读");
        let listed = |s: &crate::state::Shell| s.roster.draft.as_ref().map_or(0, |d| d.judges.len());
        s.roster.logs = Some(history_of(&me, &[]));
        crate::window::desk::roster::removal_landed(&mut s);
        assert_eq!(s.refusal.as_ref().map(|r| r.name()), Some(crate::lang::with_detail(R_REMOVE_BY_COMPLAINT, &id)));
        assert_eq!((listed(&s), s.roster.remove_due.clone()), (1, None), "行不动,等的那一件取走了");
        s.roster.logs = None;
        s.roster.read_says = Some("endpoints-none".to_string());
        s.roster.remove_due = Some(due());
        crate::window::desk::roster::removal_landed(&mut s);
        assert_eq!(s.refusal.as_ref().map(|r| r.name()).as_deref(), Some("endpoints-none"), "史读不成说那一趟读的话");
        assert_eq!(listed(&s), 1);
        let published = format!("{{\"chainId\":11155111,\"guild\":\"{me}\",\"issued\":1700000000,\"judges\":[],\"kind\":\"galeed.roster/1\",\"removals\":{{\"{judge}\":{{\"complaint\":\"{id}\",\"reason\":\"理由\"}}}}}}");
        s.roster.logs = Some(history_of(&me, &[published.as_bytes()]));
        s.roster.read_says = None;
        s.roster.remove_due = Some(due());
        crate::window::desk::roster::removal_landed(&mut s);
        assert_eq!(listed(&s), 0, "已执行的不拦,行拿掉");
    }

    #[test]
    fn the_window_removes_a_judge_listed_again_after_its_removal_went_out() {
        let _turn = crate::desk_port::bench::turn();
        let (guild, judge) = ("0x1111111111111111111111111111111111111111", "0x2222222222222222222222222222222222222222");
        let (data, d) = listed_once("window", guild, &[judge]);
        let id = removed_by(&data, guild, judge, b"old", 1);
        let c = book(&data, guild).unwrap().into_iter().find(|c| c.id == id).unwrap();
        let carried = carry(&data, guild, d, &c, &|_| Vec::new()).expect("带入");
        let doc = galeed::json::canonical(&carried.doc(guild, 11155111, 1700000000)).unwrap();
        let mut again = carried.clone();
        again.judges.push(roster::Judge { addr: judge.into(), since: String::new(), carried: Vec::new() });
        let mut s = crate::state::Shell::new(data.clone());
        let unread = crate::desk_action::remove_listed(&mut s, guild.to_string(), again.clone(), judge.to_string());
        assert!(unread.is_err(), "史未读不放行: {unread:?}");
        s.roster.logs = Some(history_of(guild, &[&doc]));
        let got = crate::desk_action::remove_listed(&mut s, guild.to_string(), again, judge.to_string());
        assert_eq!(got.map(|(d, gone)| (d.judges.len(), gone)), Ok((0, true)), "带入发布再入之后按除名键,不被旧投诉拦");
    }
}
