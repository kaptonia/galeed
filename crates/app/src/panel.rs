use crate::publish::Line;
use crate::roster::{self, Judge, Sent};
use galeed::json::{self, Value};
use galeed_cli::names as n;
use galeed_cli::v4;
use galeed_roster as ro;
use std::path::{Path, PathBuf};

pub const SUBS_FILE: &str = galeed_store::places::fixed::VERIFIER_SUBS;
pub const NOTES_DIR: &str = galeed_store::places::fixed::VERIFIER_NOTES;
pub const REPORTS_DIR: &str = galeed_store::places::fixed::VERIFIER_REPORTS;
pub const CLAIMS_FILE: &str = galeed_store::places::fixed::VERIFIER_CLAIMS;
pub const REPORT_READS_FILE: &str = galeed_store::places::fixed::VERIFIER_REPORT_READS;
pub const ENGAGEMENTS_FILE: &str = galeed_store::places::fixed::ENGAGEMENTS;
const DAY: u64 = 86_400;
const DEFAULT_DAYS: u64 = 365;

pub fn default_expires(now: u64) -> u64 {
    (now / DAY).saturating_add(DEFAULT_DAYS).saturating_mul(DAY)
}
pub const SUB_INVITED: &str = "invited";
pub const SUB_LISTED: &str = "listed";
pub const SUB_WITHDRAWN: &str = "withdrawn";
pub const SUB_RELEASED: &str = "released";
pub const SUB_UNREAD: &str = "unread";
pub const SUB_MISMATCH: &str = "mismatch";
pub const SUB_STATES: [&str; 6] = [SUB_INVITED, SUB_LISTED, SUB_WITHDRAWN, SUB_RELEASED, SUB_UNREAD, SUB_MISMATCH];
pub const CLAIM_OPEN: &str = "open";
pub const CLAIM_CLOSED: &str = "closed";
pub const R_EXPIRES: &str = "panel-expires";
pub const R_POOL_EMPTY: &str = "pool-empty";
pub const R_NO_BOOK: &str = "no-panel-book";
pub const R_PAPER: &str = "paper";
pub const REFUSALS: [&str; 3] = [R_EXPIRES, R_POOL_EMPTY, R_NO_BOOK];

pub mod key {
    pub const ROWS: &str = "rows";
    pub const ADDR: &str = "addr";
    pub const SINCE: &str = "since";
    pub const RELEASED: &str = "released";
    pub const READ: &str = "read";
    pub const ON: &str = "on";
    pub const SAID: &str = "said";
    pub const NAMES_ME: &str = "namesMe";
    pub const AT: &str = "at";
    pub const EVER_LISTED: &str = "everListed";
    pub const SOURCING: &str = "sourcing";
    pub const STATE: &str = "state";
    pub const VERIFIER: &str = "verifier";
    pub const IN_FLIGHT: &str = "inFlight";
    pub const DUE: &str = "due";
    pub const ON_TIME: &str = "onTime";
    pub const CLAIMS: &str = "claims";
    pub const NOTE: &str = "note";
    pub const MEMO: &str = "memo";
    pub const OPENED: &str = "opened";
    pub const TARGET: &str = "target";
    pub const KIND: &str = "kind";
    pub const MEMBERS: &str = "members";
    pub const EXPIRES: &str = "expires";
    pub const ROUTER: &str = "router";
    pub const ID: &str = "id";
    pub const KEYS: &str = "keys";
    pub const CURRENT: &str = "current";
    pub const ROSTER: &str = "rosterHash";
    pub const TX: &str = "txHash";
}

fn s(x: &str) -> Value {
    Value::Str(x.to_string())
}

fn canon(a: &str) -> String {
    crate::amanah::canon_addr(a)
}

pub(crate) fn hex20(a: &str) -> Option<[u8; 20]> {
    let a = canon(a);
    galeed::hexform::is_hex20(&a).then(|| galeed::hexform::decode_form(&a).try_into().ok()).flatten()
}

fn asked_expires(given: &str) -> Option<Option<u64>> {
    match given.trim() {
        "" => Some(None),
        t if galeed_cli::cmd::shape_ok(galeed_cli::cmd::Shape::Int, t) => t.parse().ok().map(Some),
        _ => None,
    }
}

pub(crate) fn hex32(w: &str) -> Option<[u8; 32]> {
    let w = w.trim().to_lowercase();
    galeed::hexform::is_hex32(&w).then(|| galeed::hexform::decode_form(&w).try_into().ok()).flatten()
}

pub(crate) fn papers(data: &Path, guild: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, &canon(guild))
}

fn read_json(path: Option<PathBuf>) -> Result<Option<Value>, String> {
    crate::kept::load(path.as_deref())
}

fn write_json(path: Option<PathBuf>, v: &Value) -> Result<(), String> {
    let path = path.ok_or_else(|| R_PAPER.to_string())?;
    crate::kept::rewrite(&crate::kept::changing(), &path, v)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sub {
    pub addr: String,
    pub since: u64,
    pub released: Option<u64>,
    pub read: Option<Read>,
    pub ever_listed: bool,
    pub on: Vec<(u64, Read)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    pub said: crate::served::Said,
    pub names_me: bool,
    pub at: u64,
    pub sourcing: String,
}

pub fn subs(data: &Path, guild: &str) -> Result<Vec<Sub>, String> {
    Ok(match read_json(papers(data, guild).map(|p| p.join(SUBS_FILE)))?.and_then(|v| v.get(key::ROWS).cloned()) {
        Some(Value::Arr(a)) => a
            .iter()
            .filter_map(|r| {
                let int = |k: &str| match r.get(k) {
                    Some(Value::Int(x)) => Some(*x),
                    _ => None,
                };
                let read_of = |x: &Value| {
                    Some(Read {
                        said: crate::served::Said::of_face(x.get(key::SAID)?)?,
                        names_me: x.get(key::NAMES_ME) == Some(&Value::Bool(true)),
                        at: match x.get(key::AT) {
                            Some(Value::Int(t)) => *t,
                            _ => 0,
                        },
                        sourcing: x.get(key::SOURCING).and_then(Value::as_str).unwrap_or_default().to_string(),
                    })
                };
                let read = r.get(key::READ).and_then(read_of);
                let on = match r.get(key::ON) {
                    Some(Value::Obj(m)) => m.iter().filter_map(|(c, x)| Some((c.parse::<u64>().ok()?, read_of(x)?))).collect(),
                    _ => Vec::new(),
                };
                Some(Sub { addr: r.get(key::ADDR)?.as_str()?.to_string(), since: int(key::SINCE).unwrap_or(0), released: int(key::RELEASED), read, ever_listed: r.get(key::EVER_LISTED) == Some(&Value::Bool(true)), on })
            })
            .collect(),
        _ => Vec::new(),
    })
}

fn write_subs(data: &Path, guild: &str, rows: &[Sub]) -> Result<(), String> {
    let rows: Vec<Value> = rows
        .iter()
        .map(|r| {
            let face = |x: &Read| Value::Obj(vec![(key::AT.to_string(), Value::Int(x.at)), (key::NAMES_ME.to_string(), Value::Bool(x.names_me)), (key::SAID.to_string(), x.said.face()), (key::SOURCING.to_string(), Value::Str(x.sourcing.clone()))]);
            let mut o = vec![(key::ADDR.to_string(), s(&r.addr)), (key::EVER_LISTED.to_string(), Value::Bool(r.ever_listed))];
            if !r.on.is_empty() {
                let mut on: Vec<(String, Value)> = r.on.iter().map(|(c, x)| (c.to_string(), face(x))).collect();
                on.sort_by(|a, b| a.0.cmp(&b.0));
                o.insert(1, (key::ON.to_string(), Value::Obj(on)));
            }
            if let Some(x) = &r.read {
                o.push((key::READ.to_string(), face(x)));
            }
            o.push((key::RELEASED.to_string(), r.released.map_or(Value::Null, Value::Int)));
            o.push((key::SINCE.to_string(), Value::Int(r.since)));
            Value::Obj(o)
        })
        .collect();
    write_json(papers(data, guild).map(|p| p.join(SUBS_FILE)), &Value::Obj(vec![(key::ROWS.to_string(), Value::Arr(rows))]))
}

fn row_for(rows: &mut Vec<Sub>, v: &str, now: u64) {
    if !rows.iter().any(|r| r.addr == v && r.released.is_none()) {
        rows.push(Sub { addr: v.to_string(), since: now, released: None, read: None, ever_listed: false, on: Vec::new() });
        galeed::marks::mark(galeed::marks::Feature::G11);
    }
}

pub fn release(data: &Path, guild: &str, verifier: &str, now: u64) -> Result<(), String> {
    let _turn = crate::kept::changing();
    let v = canon(verifier);
    let mut rows = subs(data, guild)?;
    let mut hit = false;
    for r in rows.iter_mut().filter(|r| r.addr == v && r.released.is_none()) {
        r.released = Some(now);
        hit = true;
    }
    if hit {
        write_subs(data, guild, &rows)?;
        galeed::marks::mark(galeed::marks::Feature::G11);
    }
    Ok(())
}

pub fn invite(data: &Path, me: &str, seat: &str, verifier: &str, dir: &Path, now: u64) -> Result<PathBuf, String> {
    let v = canon(verifier);
    if subs(data, me)?.iter().any(|r| r.addr == v && sub_state(r) == SUB_LISTED) {
        return Err(R_ALREADY_LISTED.to_string());
    }
    let from = if seat == galeed::literals::SEAT_GUILD { crate::company::acting_read(data, me)? } else { me.to_string() };
    let inv = crate::served::invitation(&from, seat, &v, now)?;
    std::fs::create_dir_all(dir).map_err(|_| R_INVITATION_UNWRITTEN.to_string())?;
    let bytes = inv.bytes().map_err(|t| t.name().to_string())?;
    let path = crate::served::invitation_at(dir, &v, &bytes);
    crate::actions::land_export(&path, &bytes)?;
    let _turn = crate::kept::changing();
    let recorded = subs(data, me).and_then(|mut rows| {
        row_for(&mut rows, &v, now);
        write_subs(data, me, &rows)
    });
    if let Err(e) = recorded {
        let _ = std::fs::remove_file(&path);
        return Err(e);
    }
    Ok(path)
}

pub const R_ALREADY_LISTED: &str = "subscription-already-listed";
pub const R_INVITATION_UNWRITTEN: &str = galeed_glue::pack::R_UNWRITABLE;

#[allow(clippy::too_many_arguments)]
pub fn refresh(data: &Path, me: &str, mine: &[String], line: &crate::publish::Line, chain: u64, registry: &str, now: u64) -> Result<usize, String> {
    let rows = subs(data, me)?;
    let got = read_subs(&rows, mine, line, chain, registry, now)?;
    keep_reads(data, me, &[(chain, got.0.clone())], chain)?;
    galeed::marks::mark(galeed::marks::Feature::G11);
    match got.1 {
        Some(why) if got.0.is_empty() => Err(why),
        _ => Ok(got.0.len()),
    }
}

impl Sub {
    pub fn read_on(&self, chain: u64, first: u64) -> Option<&Read> {
        if chain == first { self.read.as_ref() } else { self.on.iter().find(|(c, _)| *c == chain).map(|(_, r)| r) }
    }
}

pub fn home_lines(data: &Path, acct: &str, wire: &crate::publish::Wire) -> Vec<(u64, crate::publish::Wire)> {
    let set = crate::endpoints::home_chains(data, acct).unwrap_or_default();
    if set.len() < 2 {
        return Vec::new();
    }
    set.iter().map(|c| (*c, if *c == wire.chain_id { wire.clone() } else { crate::endpoints::read_line(data, acct, *c) })).collect()
}

pub fn refresh_home(data: &Path, me: &str, mine: &[String], wire: &crate::publish::Wire, lines: Vec<(u64, crate::publish::Wire)>, now: u64) -> Result<usize, String> {
    if lines.is_empty() {
        return refresh(data, me, mine, &crate::publish::Line::Wire(wire), wire.chain_id, &wire.registry, now);
    }
    refresh_each(data, me, mine, lines, wire.chain_id, now)
}

type Reads = (Vec<(String, Read)>, Option<String>);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EachRead {
    pub count: usize,
    pub on: Vec<u64>,
    pub unread: Vec<(u64, String)>,
}

pub fn refresh_each(data: &Path, me: &str, mine: &[String], lines: Vec<(u64, crate::publish::Wire)>, first: u64, now: u64) -> Result<usize, String> {
    let got = read_each(data, me, mine, lines, first, now)?;
    if got.unread.is_empty() { Ok(got.count) } else { Err(got.unread.iter().map(|(c, why)| crate::lang::with_detail(why, &c.to_string())).collect::<Vec<_>>().join(" ")) }
}

pub fn read_each(data: &Path, me: &str, mine: &[String], lines: Vec<(u64, crate::publish::Wire)>, first: u64, now: u64) -> Result<EachRead, String> {
    let rows = subs(data, me)?;
    let (r, m) = (rows.clone(), mine.to_vec());
    let got = crate::endpoints::together(lines, move |chain, w: crate::publish::Wire| read_subs(&r, &m, &crate::publish::Line::Wire(&w), chain, &w.registry, now));
    let mut kept: Vec<(u64, Vec<(String, Read)>)> = Vec::new();
    let mut unread: Vec<(u64, String)> = Vec::new();
    for (c, g) in got {
        match g {
            crate::endpoints::Got::Read((list, why)) => {
                if let Some(w) = why {
                    unread.push((c, w));
                }
                kept.push((c, list));
            }
            other => unread.push((c, crate::endpoints::said_of(&other).unwrap_or_default())),
        }
    }
    keep_reads(data, me, &kept, first)?;
    galeed::marks::mark(galeed::marks::Feature::G11);
    let on = kept.iter().filter(|(c, l)| !l.is_empty() || !unread.iter().any(|(x, _)| x == c)).map(|(c, _)| *c).collect();
    Ok(EachRead { count: kept.iter().map(|(_, l)| l.len()).sum(), on, unread })
}

fn keep_reads(data: &Path, me: &str, got: &[(u64, Vec<(String, Read)>)], first: u64) -> Result<(), String> {
    let _turn = crate::kept::changing();
    let mut rows = subs(data, me)?;
    for r in rows.iter_mut().filter(|r| r.released.is_none()) {
        for (c, list) in got {
            if let Some((_, x)) = list.iter().find(|(a, _)| a.eq_ignore_ascii_case(&r.addr)) {
                r.ever_listed |= x.names_me;
                if *c == first {
                    r.read = Some(x.clone());
                } else {
                    r.on.retain(|(k, _)| k != c);
                    r.on.push((*c, x.clone()));
                    r.on.sort_by_key(|(k, _)| *k);
                }
            }
        }
    }
    write_subs(data, me, &rows)
}

fn read_subs(rows: &[Sub], mine: &[String], line: &crate::publish::Line, chain: u64, registry: &str, now: u64) -> Result<Reads, String> {
    let (net, eps) = line.open(chain)?;
    let mut failed = None;
    let mut got: Vec<(String, Read)> = Vec::new();
    galeed_cli::v4::currents_ahead(&net, &eps, chain, &rows.iter().filter(|r| r.released.is_none()).map(|r| r.addr.clone()).collect::<Vec<String>>());
    let unread = |face: &Value| galeed_cli::codes::said_by(face).unwrap_or_else(|| crate::served::R_CHAIN_UNREAD.to_string());
    let mut currents: Vec<(String, String)> = Vec::new();
    for r in rows.iter().filter(|r| r.released.is_none()) {
        match galeed_cli::v4::current_of(&net, &eps, chain, &r.addr) {
            Ok(c) => currents.push((r.addr.clone(), c)),
            Err(face) => failed = Some(unread(&face)),
        }
    }
    let keys: Vec<String> = currents.iter().map(|(_, c)| c.clone()).collect();
    let readings: Vec<Result<(galeed_papers::service::Reading, &'static str), Value>> = match galeed_cli::service::readings(&net, &eps, chain, registry, &keys) {
        Ok((list, sourcing)) => list.into_iter().map(|r| Ok((r, sourcing))).collect(),
        Err(_) => keys.iter().map(|c| galeed_cli::service::reading(&net, &eps, chain, registry, c).map(|(r, _, s)| (r, s))).collect(),
    };
    let mut every: Vec<String> = readings.iter().filter_map(|r| r.as_ref().ok()).flat_map(|(r, _)| crate::served::Said::of(r).serves().to_vec()).collect();
    every.sort();
    every.dedup();
    let resolved_by = galeed_cli::service::closure(&net, &eps, chain, registry, &every).ok().map(|(logs, _)| logs);
    for ((addr, _), reading) in currents.iter().zip(readings) {
        match reading {
            Ok((reading, sourcing)) => {
                let said = crate::served::Said::of(&reading);
                let serves = said.serves().to_vec();
                let resolved = resolved_by.as_ref().map(|logs| galeed_papers::served::served_addresses(&serves, logs)).unwrap_or_else(|| serves.clone());
                let names_me = resolved.iter().any(|a| mine.iter().any(|m| m.eq_ignore_ascii_case(a)));
                got.push((addr.clone(), Read { said, names_me, at: now, sourcing: sourcing.to_string() }));
            }
            Err(face) => failed = Some(unread(&face)),
        }
    }
    Ok((got, failed))
}

pub fn sub_state(sub: &Sub) -> &'static str {
    use crate::served::Said;
    match (&sub.released, &sub.read) {
        (Some(_), _) => SUB_RELEASED,
        (None, None) => SUB_INVITED,
        (None, Some(r)) => match &r.said {
            Said::Unread { .. } => SUB_UNREAD,
            Said::Mismatch => SUB_MISMATCH,
            _ if r.names_me => SUB_LISTED,
            _ if sub.ever_listed => SUB_WITHDRAWN,
            _ => SUB_INVITED,
        },
    }
}


pub fn bench_from(rows: &[Sub]) -> Vec<String> {
    rows.iter().filter(|r| sub_state(r) == SUB_LISTED).map(|r| r.addr.clone()).collect()
}


pub fn bench_into(draft: &mut roster::Draft, rows: &[Sub]) -> (usize, usize) {
    let keep = bench_from(rows);
    let before = draft.verifiers.len();
    draft.verifiers.retain(|v| keep.contains(&canon(&v.addr)));
    let removed = before - draft.verifiers.len();
    let mut added = 0;
    for a in keep {
        if !draft.verifiers.iter().any(|v| canon(&v.addr) == a) {
            draft.verifiers.push(roster::Verifier { addr: a, ..roster::Verifier::default() });
            added += 1;
        }
    }
    (added, removed)
}

pub fn bench_list_into(list: &mut Vec<String>, rows: &[Sub]) -> (usize, usize) {
    let keep = bench_from(rows);
    let before = list.len();
    list.retain(|v| keep.contains(&canon(v)));
    let removed = before - list.len();
    let mut added = 0;
    for a in keep {
        if !list.iter().any(|v| canon(v) == a) {
            list.push(a);
            added += 1;
        }
    }
    (added, removed)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportRead {
    pub current: String,
    pub keys: Vec<String>,
}

pub fn arrival(data: &Path, guild: &str, named: &crate::endpoints::Named, raw: &[u8]) -> Result<Option<ReportRead>, String> {
    let w = crate::endpoints::account_line(data, guild, named)?;
    Ok(crate::publish::Line::Wire(&w).open(w.chain_id).ok().and_then(|(net, eps)| report_read(Some((&net, &eps)), w.chain_id, raw)))
}

pub fn report_read(line: Option<(&galeed_cli::net::Net, &galeed_chain::endpoints::Endpoints)>, chain: u64, raw: &[u8]) -> Option<ReportRead> {
    let (net, eps) = line?;
    let (v, _) = galeed_papers::doc::accept(galeed_papers::doc::Kind::Report, raw).ok()?;
    let verifier = v.get(key::VERIFIER).and_then(Value::as_str)?.to_ascii_lowercase();
    let current = galeed_cli::v4::current_of(net, eps, chain, &verifier).ok()?;
    let keys = galeed_cli::v4::chain_record_keys(net, eps, chain, &verifier).ok()?;
    Some(ReportRead { current, keys })
}

pub fn import_paper(data: &Path, guild: &str, report: bool, from: &Path, read: Option<ReportRead>) -> Result<String, String> {
    let raw = std::fs::read(from).map_err(|e| e.to_string())?;
    let kind = if report { galeed_papers::doc::Kind::Report } else { galeed_papers::doc::Kind::Note };
    let (_, id) = galeed_papers::doc::accept(kind, &raw).map_err(|r| r.token.name().to_string())?;
    let id = galeed::hexform::encode(&id);
    let dir = papers(data, guild).ok_or_else(|| guild.to_string())?.join(if report { REPORTS_DIR } else { NOTES_DIR });
    galeed_store::local::create_dir_all(&dir).map_err(|e| e.to_string())?;
    galeed_store::local::write(&dir.join(roster::leaf(id.trim_start_matches("0x"))), &raw).map_err(|e| e.to_string())?;
    if let (true, Some(r)) = (report, read) {
        keep_report_read(data, guild, &id, &r)?;
    }
    galeed::marks::mark(galeed::marks::Feature::G11);
    Ok(id)
}

pub fn report_reads(data: &Path, guild: &str) -> Result<Vec<(String, ReportRead)>, String> {
    let rows = match read_json(papers(data, guild).map(|p| p.join(REPORT_READS_FILE)))?.and_then(|v| v.get(key::ROWS).cloned()) {
        Some(Value::Arr(a)) => a,
        _ => Vec::new(),
    };
    Ok(rows
        .iter()
        .filter_map(|r| {
            let keys = match r.get(key::KEYS) {
                Some(Value::Arr(k)) => k.iter().filter_map(Value::as_str).map(str::to_string).collect(),
                _ => Vec::new(),
            };
            Some((r.get(key::ID).and_then(Value::as_str)?.to_string(), ReportRead { current: r.get(key::CURRENT).and_then(Value::as_str)?.to_string(), keys }))
        })
        .collect())
}

fn keep_report_read(data: &Path, guild: &str, id: &str, r: &ReportRead) -> Result<(), String> {
    let _turn = crate::kept::changing();
    let mut rows: Vec<Value> = report_reads(data, guild)?
        .into_iter()
        .filter(|(x, _)| x != id)
        .map(|(x, r)| read_row(&x, &r))
        .collect();
    rows.push(read_row(id, r));
    let path = papers(data, guild).map(|p| p.join(REPORT_READS_FILE)).ok_or_else(|| guild.to_string())?;
    write_json(Some(path), &Value::Obj(vec![(key::ROWS.to_string(), Value::Arr(rows))]))
}

fn read_row(id: &str, r: &ReportRead) -> Value {
    Value::Obj(vec![(key::CURRENT.to_string(), s(&r.current)), (key::ID.to_string(), s(id)), (key::KEYS.to_string(), Value::Arr(r.keys.iter().map(|k| s(k)).collect()))])
}

fn papers_in(data: &Path, guild: &str, dir: &str) -> Vec<Vec<u8>> {
    let Some(d) = papers(data, guild).map(|p| p.join(dir)) else { return Vec::new() };
    let mut files: Vec<PathBuf> = galeed_store::local::list(&d).map(|it| it.into_iter().filter(|c| !c.dir && !c.raw).map(|c| d.join(c.name)).collect()).unwrap_or_default();
    files.sort();
    files.into_iter().filter_map(|p| galeed_store::local::read(&p).ok()).collect()
}

pub fn claims(data: &Path, guild: &str) -> Result<Vec<Value>, String> {
    Ok(match read_json(papers(data, guild).map(|p| p.join(CLAIMS_FILE)))?.and_then(|v| v.get(key::ROWS).cloned()) {
        Some(Value::Arr(a)) => a,
        _ => Vec::new(),
    })
}

pub fn claim(data: &Path, guild: &str, verifier: &str, note: &str, memo: &str, now: u64, close: bool) -> Result<(), String> {
    let _turn = crate::kept::changing();
    let mut rows = claims(data, guild)?;
    if close {
        for r in rows.iter_mut() {
            if r.get(key::VERIFIER).and_then(Value::as_str) == Some(canon(verifier).as_str()) && r.get(key::NOTE).and_then(Value::as_str) == Some(note) {
                if let Value::Obj(m) = r {
                    m.retain(|(k, _)| k != key::STATE);
                    m.push((key::STATE.to_string(), s(CLAIM_CLOSED)));
                    m.sort_by(|a, b| a.0.cmp(&b.0));
                }
            }
        }
    } else {
        rows.push(Value::Obj(vec![
            (key::MEMO.to_string(), s(memo)),
            (key::NOTE.to_string(), s(note)),
            (key::OPENED.to_string(), Value::Int(now)),
            (key::STATE.to_string(), s(CLAIM_OPEN)),
            (key::VERIFIER.to_string(), s(&canon(verifier))),
        ]));
    }
    write_json(papers(data, guild).map(|p| p.join(CLAIMS_FILE)), &Value::Obj(vec![(key::ROWS.to_string(), Value::Arr(rows))]))?;
    galeed::marks::mark(galeed::marks::Feature::G11);
    Ok(())
}

#[derive(Default)]
struct Dispatched {
    notes: Vec<String>,
    judges: Vec<String>,
}

fn dispatched(data: &Path, guild: &str, judges: &[Judge]) -> Dispatched {
    let mut out = Dispatched::default();
    let add = |out: &mut Dispatched, k: String| {
        if !out.judges.contains(&k) {
            out.judges.push(k);
        }
    };
    for j in judges {
        add(&mut out, canon(&j.addr));
        let Some(pile) = roster::member_pile(data, guild, &j.addr) else { continue };
        for k in galeed_cli::ledger::family_of(&pile) {
            add(&mut out, canon(&k));
        }
        for e in pile.iter().filter_map(|b| galeed::envelope::accept(b).ok()) {
            if let Some(h) = e.body_of_type(galeed_papers::literals::DISPATCH).and_then(|b| b.get(n::D_NOTE_HASH)).and_then(Value::as_str) {
                out.notes.push(h.to_lowercase());
            }
        }
    }
    out
}

pub fn unaudited(data: &Path, guild: &str, judges: &[Judge]) -> usize {
    judges.iter().filter(|j| roster::member_pile(data, guild, &j.addr).is_none()).count()
}

pub fn ledger_rows(data: &Path, guild: &str, judges: &[Judge], now: u64) -> Result<Vec<Value>, String> {
    let sent = dispatched(data, guild, judges);
    rows_of(data, guild, now, &|note: &Value, id: &str| counts(&sent, note.get(n::J_JUDGE).and_then(Value::as_str), id))
}

fn counts(sent: &Dispatched, judge: Option<&str>, id: &str) -> bool {
    let id = id.to_lowercase();
    sent.notes.contains(&id) && judge.map(canon).is_some_and(|j| sent.judges.contains(&j))
}


fn record_of(reads: &[(String, ReportRead)], v: &str) -> (String, Vec<String>) {
    let v = canon(v);
    let mut keys = vec![v.clone()];
    let mut current = v.clone();
    for (_, r) in reads.iter().filter(|(_, r)| r.keys.iter().any(|k| canon(k) == v)) {
        for k in &r.keys {
            let k = canon(k);
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
        current = canon(&r.current);
    }
    (current, keys)
}

pub fn verifier_keys(data: &Path, guild: &str, addr: &str) -> Result<Vec<String>, String> {
    Ok(record_of(&report_reads(data, guild)?, addr).1)
}

fn rows_of(data: &Path, guild: &str, now: u64, ours: &dyn Fn(&Value, &str) -> bool) -> Result<Vec<Value>, String> {
    let reports = papers_in(data, guild, REPORTS_DIR);
    let reads = report_reads(data, guild)?;
    let current_for = |note_verifier: &str, report: &[u8]| {
        let id = galeed::hexform::encode(&galeed_papers::doc::doc_id(report));
        reads
            .iter()
            .find(|(x, _)| x.eq_ignore_ascii_case(&id))
            .filter(|(_, r)| r.keys.iter().any(|k| k.eq_ignore_ascii_case(note_verifier)))
            .map_or(galeed_papers::current::Current::Unresolved, |(_, r)| galeed_papers::current::Current::Key(r.current.to_ascii_lowercase()))
    };
    let record_of = |v: &str| record_of(&reads, v);
    let mut rows: Vec<(String, Vec<String>, u64, u64, u64)> = Vec::new();
    for raw in papers_in(data, guild, NOTES_DIR) {
        let Ok((note, id)) = galeed_papers::doc::accept(galeed_papers::doc::Kind::Note, &raw) else { continue };
        let id = galeed::hexform::encode(&id);
        if !ours(&note, &id) {
            continue;
        }
        let verifier = note.get(key::VERIFIER).and_then(Value::as_str).map(canon).unwrap_or_default();
        let deadline = match note.get("deadline") {
            Some(Value::Int(d)) => *d,
            _ => 0,
        };
        let delivered: Option<u64> = reports.iter().find_map(|r| {
            (galeed_papers::pair::pair(&raw, r, &current_for(&verifier, r)) == galeed_papers::pair::Verdict::Paired).then(|| json::read_open(r).and_then(|v| match v.get("at") {
                Some(Value::Int(t)) => Some(*t),
                _ => None,
            })).flatten()
        });
        let row = match rows.iter().position(|(_, keys, ..)| keys.contains(&verifier)) {
            Some(i) => &mut rows[i],
            None => {
                let (shown, keys) = record_of(&verifier);
                rows.push((shown, keys, 0, 0, 0));
                rows.last_mut().expect("刚推进去的那一行")
            }
        };
        match delivered {
            Some(at) => {
                row.3 += 1;
                if at <= deadline {
                    row.4 += 1;
                }
            }
            None if deadline > now => row.2 += 1,
            None => row.3 += 1,
        }
    }
    let claims = claims(data, guild)?;
    for c in &claims {
        if let Some(v) = c.get(key::VERIFIER).and_then(Value::as_str).map(canon) {
            if !rows.iter().any(|(_, keys, ..)| keys.contains(&v)) {
                let (shown, keys) = record_of(&v);
                rows.push((shown, keys, 0, 0, 0));
            }
        }
    }
    galeed::marks::mark(galeed::marks::Feature::G11);
    Ok(rows
        .into_iter()
        .map(|(v, keys, inflight, due, ontime)| {
            let open = claims
                .iter()
                .filter(|c| c.get(key::VERIFIER).and_then(Value::as_str).is_some_and(|x| keys.contains(&canon(x))) && c.get(key::STATE).and_then(Value::as_str) == Some(CLAIM_OPEN))
                .count() as u64;
            Value::Obj(vec![
                (key::CLAIMS.to_string(), Value::Int(open)),
                (key::DUE.to_string(), Value::Int(due)),
                (key::IN_FLIGHT.to_string(), Value::Int(inflight)),
                (key::ON_TIME.to_string(), Value::Int(ontime)),
                (key::VERIFIER.to_string(), s(&v)),
            ])
        })
        .collect())
}

pub fn panel_expires(typed: Option<u64>, now: u64) -> Option<u64> {
    let e = typed.unwrap_or_else(|| default_expires(now));
    (e > now).then_some(e)
}


#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EngageForm {
    pub book: bool,
    pub venue: String,
    pub venue_code_hash: String,
    pub panel_book: String,
    pub standard_code_hash: String,
    pub router: String,
    pub expires: String,
    pub chains: Vec<u64>,
}

pub fn covenant_word(logs: &ro::Logs, chain: u64, guild: &str) -> Option<String> {
    roster::covenant_in(logs, chain, guild).map(|c| c.sha256)
}

fn engage_now(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, w: &crate::publish::Wire, form: &EngageForm, now: u64, ask: crate::company::Ask) -> Result<Sent, Value> {
    in_time(&ENGAGE_READS, |turn| engage_within(data, guild, key, w, form, now, ask, turn)).unwrap_or_else(|| {
        let why = if at_step() == Step::Roster { R_LATE_ROSTER } else { R_LATE_CHECK };
        Err(crate::roster::refused(&crate::lang::with_detail(why, format!("{}={}", n::K_CHAIN, w.chain_id))))
    })
}

fn in_time<T, E>(reads: &[std::time::Duration], run: impl Fn(&Turn) -> Result<T, E>) -> Option<Result<T, E>> {
    reads.iter().find_map(|within| {
        let _own = galeed_chain::action::open_again();
        let turn = Turn::begin(*within);
        let got = run(&turn);
        (got.is_ok() || !turn.late()).then_some(got)
    })
}

pub fn late_said(said: &str) -> Option<(&'static str, u64)> {
    let mut parts = said.split(crate::lang::DETAIL_JOIN).map(str::trim);
    let head = parts.next()?;
    let why = [R_LATE_ROSTER, R_LATE_CHECK].into_iter().find(|w| *w == head)?;
    parts.find_map(|d| d.split_once('=').filter(|(k, _)| *k == n::K_CHAIN)?.1.parse().ok()).map(|c| (why, c))
}

#[allow(clippy::too_many_arguments)]
fn engage_within(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, w: &crate::publish::Wire, form: &EngageForm, now: u64, ask: crate::company::Ask, turn: &Turn) -> Result<Sent, Value> {
    step(Step::Roster);
    let Some(draft) = crate::roster::Draft::read(data, guild) else { return Err(crate::roster::refused(crate::cli_app::R_NO_DRAFT)) };
    let line = Line::Wire(w);
    let logs = pool_logs(data, guild, Some(key), &line, w.chain_id, &w.registry, &draft.judges).map_err(|e| crate::roster::refused(&e))?;
    step(Step::Check);
    engage_told(data, guild, key, &line, w.chain_id, &logs, &draft.judges, form, now, ask, Some(turn.before_send()))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub at: String,
    pub standard: Option<String>,
}

impl Target {
    pub fn on_book(book: &str, standard: &str) -> Target {
        Target { at: canon(book), standard: Some(standard.trim().to_ascii_lowercase()) }
    }

    pub fn of_form(form: &EngageForm) -> Target {
        if form.book { Target::on_book(&form.panel_book, &form.standard_code_hash) } else { Target { at: canon(&form.venue), standard: None } }
    }

    pub(crate) fn of_row(r: &Value) -> Target {
        let text = |k: &str| r.get(k).and_then(Value::as_str);
        match text(n::K_VENUE) {
            Some(v) => Target { at: canon(v), standard: None },
            None => Target::on_book(text(n::K_BOOK).unwrap_or_default(), text(n::K_TERMS_HASH).unwrap_or_default()),
        }
    }

    pub fn key(&self) -> String {
        match self.standard.as_deref().filter(|h| !h.is_empty()) {
            Some(h) => format!("{}{}{h}", self.at, crate::amanah::KEY_SEP),
            None => self.at.clone(),
        }
    }

    pub fn named(rows: &[Value], key: &str) -> Option<Target> {
        let all: Vec<Target> = engaged_targets(rows).into_iter().map(|(t, _)| t).collect();
        all.iter().find(|t| t.key().eq_ignore_ascii_case(key)).or_else(|| all.iter().find(|t| t.at.eq_ignore_ascii_case(key))).cloned()
    }
}

pub fn target_on(form: &EngageForm, w: &crate::publish::Wire) -> Result<bool, String> {
    let at = Target::of_form(form).at;
    let code = crate::publish::venue_code_at(w, &at)?;
    let want = if form.book { "" } else { form.venue_code_hash.trim() };
    Ok(code.is_some_and(|c| want.is_empty() || c.eq_ignore_ascii_case(want)))
}

pub fn lacking_on(data: &Path, guild: &str, form: &EngageForm, chains: &[u64]) -> Vec<(u64, String)> {
    let lines: Vec<(u64, Option<crate::publish::Wire>)> = chains.iter().map(|c| (*c, crate::endpoints::chain_line(data, guild, *c))).collect();
    let f = form.clone();
    crate::endpoints::together(lines, move |_, w: Option<crate::publish::Wire>| {
        let w = w.ok_or_else(|| crate::align::R_NO_NODE.to_string())?;
        target_on(&f, &w)
    })
    .into_iter()
    .filter_map(|(c, g)| match g {
        crate::endpoints::Got::Read(true) => None,
        crate::endpoints::Got::Read(false) => Some((c, R_NO_TARGET.to_string())),
        other => Some((c, crate::endpoints::said_of(&other).unwrap_or_default())),
    })
    .collect()
}

pub const R_NO_TARGET: &str = "panel-target-absent";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Engaging {
    pub chain: u64,
    pub at: usize,
    pub of: usize,
    pub step: Step,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Roster,
    Check,
    Send,
}

pub const ENGAGE_READS: [std::time::Duration; 2] = [std::time::Duration::from_secs(30), std::time::Duration::from_secs(60)];
pub const R_LATE_ROSTER: &str = "engage-late-roster";
pub const R_LATE_CHECK: &str = "engage-late-check";

type BeforeSend = std::sync::Arc<dyn Fn() -> bool + Send + Sync>;

const READING: u8 = 0;
const SENDING: u8 = 1;
const LATE: u8 = 2;

struct Turn(std::sync::Arc<std::sync::atomic::AtomicU8>);

impl Turn {
    fn begin(within: std::time::Duration) -> Turn {
        let at = std::sync::Arc::new(std::sync::atomic::AtomicU8::new(READING));
        let (until, held) = (std::time::Instant::now() + within, at.clone());
        galeed_chain::action::unwanted_when(std::sync::Arc::new(move || {
            if std::time::Instant::now() >= until {
                let _ = held.compare_exchange(READING, LATE, std::sync::atomic::Ordering::SeqCst, std::sync::atomic::Ordering::SeqCst);
            }
            held.load(std::sync::atomic::Ordering::SeqCst) == LATE
        }));
        Turn(at)
    }

    fn late(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::SeqCst) == LATE
    }

    fn before_send(&self) -> BeforeSend {
        let at = self.0.clone();
        std::sync::Arc::new(move || {
            let goes = at.compare_exchange(READING, SENDING, std::sync::atomic::Ordering::SeqCst, std::sync::atomic::Ordering::SeqCst).is_ok();
            if goes {
                step(Step::Send);
            }
            goes
        })
    }
}

static ENGAGING: std::sync::Mutex<Option<Engaging>> = std::sync::Mutex::new(None);

pub fn engaging_now() -> Option<Engaging> {
    *ENGAGING.lock().unwrap_or_else(|e| e.into_inner())
}

fn engaging(now: Option<Engaging>) {
    *ENGAGING.lock().unwrap_or_else(|e| e.into_inner()) = now;
}

fn step(to: Step) {
    engaging(engaging_now().map(|e| Engaging { step: to, ..e }));
}

fn at_step() -> Step {
    engaging_now().map_or(Step::Roster, |e| e.step)
}

struct Engaged;

impl Drop for Engaged {
    fn drop(&mut self) {
        engaging(None);
    }
}

pub fn engage_each(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, w: &crate::publish::Wire, form: &EngageForm, now: u64, ask: crate::company::Ask) -> Result<Sent, Value> {
    let others: Vec<u64> = form.chains.iter().copied().filter(|c| *c != w.chain_id).collect();
    let _done = Engaged;
    let of = others.len() + 1;
    engaging(Some(Engaging { chain: w.chain_id, at: 1, of, step: Step::Roster }));
    let mut head = engage_now(data, guild, key, w, form, now, ask)?;
    if others.is_empty() {
        return Ok(head);
    }
    let lacking = lacking_on(data, guild, form, &others);
    let mut rows = vec![landed_on(w.chain_id, &head.face)];
    for (i, c) in others.into_iter().enumerate() {
        engaging(Some(Engaging { chain: c, at: i + 2, of, step: Step::Roster }));
        if let Some((_, why)) = lacking.iter().find(|(x, _)| *x == c) {
            rows.push(if why == R_NO_TARGET { chain_row(c, "absent", Some(why)) } else { unread_row(c, why) });
            continue;
        }
        let Some(line) = crate::endpoints::chain_line(data, guild, c) else {
            rows.push(unread_row(c, crate::align::R_NO_NODE));
            continue;
        };
        match engage_now(data, guild, key, &line, form, now, ask) {
            Ok(sent) => rows.push(landed_on(c, &sent.face)),
            Err(face) => rows.push(owed_row(c, &face)),
        }
    }
    if let Value::Obj(m) = &mut head.face {
        m.push((n::K_CHAINS.to_string(), Value::Arr(rows)));
        m.sort_by(|a, b| a.0.cmp(&b.0));
    }
    Ok(head)
}

fn landed_on(chain: u64, face: &Value) -> Value {
    let mut row = chain_row(chain, "landed", None);
    if let (true, Value::Obj(m)) = (v4::already_said(face), &mut row) {
        m.push((v4::K_ALREADY.to_string(), Value::Bool(true)));
        m.sort_by(|a, b| a.0.cmp(&b.0));
    }
    row
}

fn owed_row(chain: u64, face: &Value) -> Value {
    let mut row = chain_row(chain, "owed", Some(&roster::reason_of(face)));
    if let Value::Obj(m) = &mut row {
        for k in [n::K_ERROR, n::K_EXCLUDED, n::K_MEMBER_ROOTS] {
            if let Some(v) = face.get(k) {
                m.push((k.to_string(), v.clone()));
            }
        }
        m.sort_by(|a, b| a.0.cmp(&b.0));
    }
    row
}

fn unread_row(chain: u64, why: &str) -> Value {
    let mut row = chain_row(chain, "owed", Some(why));
    if let Value::Obj(m) = &mut row {
        m.push((n::K_ERROR.to_string(), s(why)));
        m.sort_by(|a, b| a.0.cmp(&b.0));
    }
    row
}

fn chain_row(chain: u64, state: &str, why: Option<&str>) -> Value {
    let mut m = vec![(n::K_CHAIN, Value::Int(chain)), ("state", s(state))];
    if let Some(w) = why {
        m.push((n::K_WHY, s(w)));
    }
    json_obj(m)
}

pub fn pool_logs(data: &Path, guild: &str, signer: Option<&galeed::cryptox::Privkey>, line: &Line, chain: u64, registry: &str, judges: &[Judge]) -> Result<ro::Logs, String> {
    let mut who = judges.to_vec();
    who.extend(pool_pointer_addrs(data, guild, chain, judges));
    logs_for(line, chain, registry, &crate::roster::on_chain(data, guild, signer)?, &who)
}

pub fn logs_for(line: &Line, chain: u64, registry: &str, guild: &str, judges: &[Judge]) -> Result<ro::Logs, String> {
    let mut who: Vec<Judge> = vec![Judge { addr: canon(guild), since: String::new(), carried: Vec::new() }];
    who.extend(judges.iter().cloned());
    crate::tenure::successions_on(line, chain, registry, &who)
}

pub(crate) fn record_rows(data: &Path, logs: &ro::Logs, at: &str) -> Vec<Value> {
    ro::record_keys(logs, &canon(at))
        .iter()
        .filter(|k| canon(k) != canon(at))
        .filter_map(|k| papers(data, &canon(k)).map(|p| p.join(ENGAGEMENTS_FILE)))
        .filter_map(|f| v4::engagements_of(&f.into_os_string()).ok().and_then(Result::ok))
        .flatten()
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn prepared(data: &Path, guild: &str, key: Option<&galeed::cryptox::Privkey>, line: &Line, chain: u64, logs: &ro::Logs, judges: &[Judge], form: &EngageForm, now: u64, book_file: PathBuf, before_send: Option<BeforeSend>) -> Result<(Option<crate::company::Setting>, galeed_cli::net::Net, galeed_chain::endpoints::Endpoints, v4::EngageIn), Value> {
    let cm = crate::company::mode_read(data, &guild).map_err(|e| roster::refused(&e))?;
    if !pool_open(judges.len()) {
        return Err(roster::refused(R_POOL_EMPTY));
    }
    let asked = asked_expires(&form.expires).ok_or_else(|| roster::refused(R_EXPIRES))?;
    let expires = panel_expires(asked, now).ok_or_else(|| roster::refused(R_EXPIRES))?;
    let (net, eps) = line.open(chain).map_err(|e| roster::refused(&e))?;
    let registry = match line {
        Line::Wire(w) if !w.registry.trim().is_empty() => w.registry.clone(),
        _ => crate::endpoints::registry_read(data, &guild).map_err(|e| roster::refused(&e))?.map(|(_, a)| a).unwrap_or_default(),
    };
    let target = target_of(form)?;
    let router = match form.router.trim() {
        "" => [0u8; 20],
        r => hex20(r).ok_or_else(|| roster::refused(crate::publish::SHAPE))?,
    };
    let drafted = match &cm {
        Some(c) => crate::company::with_draft(logs, &c.company, &crate::company::draft(data, &guild).map_err(|e| roster::refused(&e))?),
        None => logs.clone(),
    };
    let at = match (&cm, key) {
        (Some(c), _) => c.company.clone(),
        (None, Some(key)) => roster::signed_from(key),
        (None, None) => roster::on_chain(data, guild, None).map_err(|e| roster::refused(&e))?,
    };
    let Some(word) = covenant_word(&drafted, chain, &at).and_then(|w| hex32(&w)) else {
        return Err(galeed_cli::cmd::refused(galeed_cli::codes::Reason::NoCovenant, vec![(n::K_GUILD, Value::Str(at))]));
    };
    let terms = record_key(form, word)?;
    let record_rows = record_rows(data, &drafted, &at);
    let a = v4::EngageIn {
        target,
        standard: (form.book && !form.standard_code_hash.trim().is_empty()).then(|| form.standard_code_hash.trim().to_lowercase()),
        router,
        terms_hex: galeed::hexform::encode(&terms),
        terms,
        expires,
        now,
        guild: at.clone(),
        logs: drafted,
        chain,
        first: apart(data, &guild, chain).unwrap_or(chain),
        chains: guild_chains(data, &guild, chain),
        registry,
        book_file: book_file.into_os_string(),
        record_rows,
        before_send,
    };
    Ok((cm, net, eps, a))
}

pub struct Figured {
    pub set: Vec<u64>,
    pub lacking: Vec<(u64, String)>,
    pub on: Vec<u64>,
}

pub fn figured_on(data: &Path, guild: &str, w: &crate::publish::Wire, form: &EngageForm) -> Figured {
    let set = crate::endpoints::home_chains(data, guild).unwrap_or_default();
    let others: Vec<u64> = set.iter().copied().filter(|c| *c != w.chain_id).collect();
    let lacking = if others.is_empty() { Vec::new() } else { lacking_on(data, guild, form, &others) };
    let on = std::iter::once(w.chain_id).chain(others.into_iter().filter(|c| !lacking.iter().any(|(x, why)| x == c && why == R_NO_TARGET))).collect();
    Figured { set, lacking, on }
}

pub struct Estimated {
    pub sends: u64,
    pub wei: u128,
    pub fell_back: bool,
    pub unread: Vec<(u64, String)>,
}

pub fn engage_estimate(data: &Path, guild: &str, w: &crate::publish::Wire, form: &EngageForm, now: u64) -> Result<Estimated, String> {
    let first = engage_estimate_on(data, guild, w, form, now)?;
    let on: Vec<u64> = figured_on(data, guild, w, form).on.into_iter().filter(|c| *c != w.chain_id).collect();
    let mut out = Estimated { sends: 0, wei: 0, fell_back: false, unread: Vec::new() };
    for (chain, got) in std::iter::once((w.chain_id, crate::endpoints::Got::Read(first))).chain(engage_estimates(data, guild, w, form, now, &on)) {
        match got {
            crate::endpoints::Got::Read(Some((_, wei, fell))) => (out.sends, out.wei, out.fell_back) = (out.sends + 1, out.wei.saturating_add(wei), out.fell_back || fell),
            crate::endpoints::Got::Read(None) => {}
            other => out.unread.push((chain, crate::endpoints::said_of(&other).unwrap_or_default())),
        }
    }
    Ok(out)
}

fn engage_estimate_on(data: &Path, guild: &str, w: &crate::publish::Wire, form: &EngageForm, now: u64) -> Result<Option<(u64, u128, bool)>, String> {
    in_time(&ENGAGE_READS, |_| engage_estimate_read(data, guild, w, form, now)).unwrap_or_else(|| Err(crate::publish::CHAIN_UNREAD.to_string()))
}

fn engage_estimate_read(data: &Path, guild: &str, w: &crate::publish::Wire, form: &EngageForm, now: u64) -> Result<Option<(u64, u128, bool)>, String> {
    let unread = || crate::publish::CHAIN_UNREAD.to_string();
    let guild = canon(guild);
    let Some(draft) = crate::roster::Draft::read(data, &guild) else { return Err(crate::cli_app::R_NO_DRAFT.to_string()) };
    let line = Line::Wire(w);
    let logs = pool_logs(data, &guild, None, &line, w.chain_id, &w.registry, &draft.judges).map_err(|_| unread())?;
    let real = papers(data, &guild).map(|p| p.join(ENGAGEMENTS_FILE)).ok_or_else(unread)?;
    let dir = std::env::temp_dir().join(format!("galeed-engage-fee-{}-{}", std::process::id(), FEE_RUN.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    galeed_store::local::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let copy = dir.join(ENGAGEMENTS_FILE);
    if galeed_store::local::exists(&real) {
        galeed_store::local::write(&copy, &galeed_store::local::read(&real).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    }
    let got = gathered_call(data, &guild, &line, w.chain_id, &logs, &draft.judges, form, now, copy);
    let _ = std::fs::remove_dir_all(&dir);
    let Some((from, to, call)) = got? else { return Ok(None) };
    let sender = galeed::hexform::decode_form(&from).try_into().map_err(|_| unread())?;
    roster::estimate_call(w, &sender, &to, &call).map(Some).map_err(str::to_string)
}

type Estimate = Option<(u64, u128, bool)>;

fn engage_estimates(data: &Path, guild: &str, w: &crate::publish::Wire, form: &EngageForm, now: u64, chains: &[u64]) -> Vec<(u64, crate::endpoints::Got<Estimate>)> {
    let lines = chains.iter().map(|c| (*c, if *c == w.chain_id { Some(w.clone()) } else { crate::endpoints::chain_line(data, guild, *c) })).collect();
    let (d, g, f) = (data.to_path_buf(), guild.to_string(), form.clone());
    crate::endpoints::together(lines, move |_, w: Option<crate::publish::Wire>| engage_estimate_on(&d, &g, &w.ok_or_else(|| crate::align::R_NO_NODE.to_string())?, &f, now))
}

pub fn engage_estimate_each(data: &Path, guild: &str, w: &crate::publish::Wire, form: &EngageForm, now: u64, chains: &[u64]) -> Result<((u64, u128, bool), Vec<u64>), String> {
    let got = engage_estimates(data, guild, w, form, now, chains);
    got.into_iter().try_fold(((0u64, 0u128, false), Vec::new()), |(sum, mut there), (chain, one)| match one {
        crate::endpoints::Got::Read(Some((n, wei, fell))) => Ok(((sum.0.saturating_add(n), sum.1.saturating_add(wei), sum.2 || fell), there)),
        crate::endpoints::Got::Read(None) => {
            there.push(chain);
            Ok((sum, there))
        }
        other => Err(crate::endpoints::said_of(&other).unwrap_or_default()),
    })
}

pub fn chain_states(face: &Value) -> Vec<(u64, Option<String>)> {
    let Some(Value::Arr(rows)) = face.get(n::K_CHAINS) else { return Vec::new() };
    let said = |r: &Value, k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let owed = |r: &Value| (said(r, "state") != "landed" && !(said(r, "state") == "absent" && said(r, n::K_WHY) == R_NO_TARGET)).then(|| said(r, n::K_WHY));
    rows.iter().filter_map(|r| Some((r.get(n::K_CHAIN).and_then(Value::as_int)?, owed(r)))).collect()
}

pub fn not_engaged_on(face: &Value) -> Vec<u64> {
    chain_states(face).into_iter().filter(|(_, why)| why.is_some()).map(|(c, _)| c).collect()
}

static FEE_RUN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[allow(clippy::too_many_arguments)]
fn gathered_call(data: &Path, guild: &str, line: &Line, chain: u64, logs: &ro::Logs, judges: &[Judge], form: &EngageForm, now: u64, book_file: PathBuf) -> Result<Option<(String, [u8; 20], Vec<u8>)>, String> {
    let (_, net, eps, a) = prepared(data, guild, None, line, chain, logs, judges, form, now, book_file, None).map_err(|f| crate::roster::reason_of(&f))?;
    let c = v4::Collect::new(None);
    let face = v4::engage_run(&v4::Signer::Company(&c), &mut v4::Conn::Held(&net, &eps), &a, &mut |_| Ok(())).map_err(|m| m.text())?;
    if face.get(n::K_OK) == Some(&Value::Bool(false)) || face.get(n::K_SENT).and_then(|x| x.get(n::K_OK)) == Some(&Value::Bool(false)) {
        return Err(crate::roster::reason_of(&face));
    }
    if v4::already_said(&face) {
        return Ok(None);
    }
    let (to, call) = c.take().into_iter().next().ok_or_else(|| crate::publish::CHAIN_UNREAD.to_string())?;
    Ok(Some((a.guild.clone(), to, call)))
}

#[allow(clippy::too_many_arguments)]
pub fn engage(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, line: &Line, chain: u64, logs: &ro::Logs, judges: &[Judge], form: &EngageForm, now: u64, ask: crate::company::Ask) -> Result<Sent, Value> {
    engage_told(data, guild, key, line, chain, logs, judges, form, now, ask, None)
}

#[allow(clippy::too_many_arguments)]
fn engage_told(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, line: &Line, chain: u64, logs: &ro::Logs, judges: &[Judge], form: &EngageForm, now: u64, ask: crate::company::Ask, before_send: Option<BeforeSend>) -> Result<Sent, Value> {
    let guild = canon(guild);
    let book_file = papers(data, &guild).map(|p| p.join(ENGAGEMENTS_FILE)).ok_or_else(|| roster::refused(&guild))?;
    if let Some(parent) = book_file.parent() {
        galeed_store::local::create_dir_all(parent).map_err(|e| roster::refused(&e.to_string()))?;
    }
    let (cm, net, eps, a) = prepared(data, &guild, Some(key), line, chain, logs, judges, form, now, book_file, before_send)?;
    if let Some(cm) = cm {
        let c = v4::Collect::new(Some(key));
        let face = v4::engage_run(&v4::Signer::Company(&c), &mut v4::Conn::Held(&net, &eps), &a, &mut |_| Ok(())).map_err(|m| roster::refused(&m.text()))?;
        if v4::already_said(&face) {
            return Ok(Sent { face, calls: None });
        }
        let part = v4::engage_part(&face, &c.take(), &a)?;
        galeed::marks::mark(galeed::marks::Feature::G11);
        let face = crate::company::export(data, &guild, &cm, Some(key), &net, &eps, chain, part, ask, now);
        if face.get(n::K_OK) == Some(&Value::Bool(true)) {
            c.record_after().map_err(|m| roster::refused(&m.text()))?;
        }
        return roster::company_sent(face);
    }
    let mut calls: Vec<Value> = Vec::new();
    let face = v4::engage_run(&v4::Signer::Key(Some(key)), &mut v4::Conn::Held(&net, &eps), &a, &mut |c: &[Value]| {
        calls.extend_from_slice(c);
        Ok(())
    })
    .map_err(|m| roster::refused(&m.text()))?;
    let refused = face.get(n::K_OK) == Some(&Value::Bool(false)) || face.get(n::K_SENT).and_then(|x| x.get(n::K_OK)) == Some(&Value::Bool(false));
    if refused {
        return Err(face);
    }
    let calls = if calls.is_empty() { None } else { Some(roster::write_calls(data, &guild, &a.terms_hex, &calls)?) };
    galeed::marks::mark(galeed::marks::Feature::G11);
    Ok(Sent { face, calls })
}

pub const R_BOOK_KEY: &str = "panel-book-key";

pub fn record_key(form: &EngageForm, word: [u8; 32]) -> Result<[u8; 32], Value> {
    v4::record_key(form.book, form.standard_code_hash.trim(), word).ok_or_else(|| roster::refused(R_BOOK_KEY))
}

fn target_of(form: &EngageForm) -> Result<v4::Target, Value> {
    if !form.book {
        return Ok(v4::Target::Venue { contract: canon(&form.venue), code_hash: form.venue_code_hash.trim().to_lowercase() });
    }
    match form.panel_book.trim() {
        "" => Err(roster::refused(R_NO_BOOK)),
        b => hex20(b).map(|_| v4::Target::Book { book: canon(b) }).ok_or_else(|| roster::refused(crate::publish::SHAPE)),
    }
}

pub fn pool_open(ready: usize) -> bool {
    ready > 0
}


pub fn pool_names(judges: &[Judge]) -> Vec<String> {
    judges.iter().map(|j| canon(&j.addr)).collect()
}

pub fn pool_ready(desk: &Desk, data: &Path, guild: &str, chain: u64, judges: &[Judge]) -> Option<Result<Vec<(String, roster::Standing)>, String>> {
    let _ = (data, guild);
    pool_seats_of(desk, chain, judges).map(|got| got.as_ref().map(seat_standings).map_err(Clone::clone))
}

pub fn seat_standings(seats: &v4::Seats) -> Vec<(String, roster::Standing)> {
    let of = |why: Option<&str>| match why {
        None => roster::Standing::Confirmed,
        Some(w) if w == galeed_cli::names::EXCLUDE_NO_LINEAGE || w == galeed_cli::names::EXCLUDE_UNDECIDED => roster::Standing::Unread,
        Some(_) => roster::Standing::Pending,
    };
    seats.rows.iter().map(|r| (canon(&r.listed), of(r.why))).collect()
}

pub fn seat_reasons(seats: &v4::Seats) -> Vec<(String, String, &'static str)> {
    seats.rows.iter().filter_map(|r| r.why.map(|w| (canon(&r.listed), canon(&r.final_addr), w))).collect()
}

pub fn forget_pool(desk: &mut Desk) {
    desk.pool.clear();
    desk.seats.clear();
}

pub const R_NO_ROSTER: &str = "roster-not-published";

pub fn pool_judged(data: &Path, guild: &str, line: &Line, chain: u64, registry: &str, logs: &ro::Logs) -> Result<v4::Seats, String> {
    let at = crate::roster::on_chain(data, guild, None)?;
    let g = ro::guild_of(logs, chain, &at).map_err(|e| if e == ro::Refusal::NoDocument { R_NO_ROSTER.to_string() } else { crate::lang::with_detail(galeed_cli::names::R_ROSTER_UNREAD, e.name()) })?;
    let sha = g.current_covenant().map(|c| c.sha256.clone()).ok_or_else(|| galeed_cli::names::R_NO_COVENANT.to_string())?;
    let (net, _) = line.open(chain)?;
    let got = v4::pool_seats(&net, logs, chain, &guild_chains(data, guild, chain), registry, &g, &sha);
    match got {
        Ok(Ok(seats)) => Ok(seats),
        Ok(Err(face)) => Err(crate::publish::says_of(&face)),
        Err(m) => Err(m.text()),
    }
}

pub fn read_pool(data: &Path, guild: &str, line: &Line, chain: u64, registry: &str, judges: &[Judge]) -> (Result<ro::Logs, String>, Result<v4::Seats, String>) {
    let read = pool_logs(data, guild, None, line, chain, registry, judges);
    let seats = read.as_ref().map_err(Clone::clone).and_then(|logs| pool_judged(data, guild, line, chain, registry, logs));
    (read, seats)
}

pub fn keep_pool(desk: &mut Desk, chain: u64, judges: &[Judge], read: (Result<ro::Logs, String>, Result<v4::Seats, String>)) {
    let names = pool_names(judges);
    desk.pool.retain(|(_, c, _)| *c != chain);
    desk.seats.retain(|(_, c, _)| *c != chain);
    desk.pool.push((names.clone(), chain, read.0));
    desk.seats.push((names, chain, read.1));
}

pub fn pool_seats_of<'a>(desk: &'a Desk, chain: u64, judges: &[Judge]) -> Option<&'a Result<v4::Seats, String>> {
    let names = pool_names(judges);
    desk.seats.iter().find(|(for_names, for_chain, _)| *for_names == names && *for_chain == chain).map(|(_, _, got)| got)
}


pub fn pool_histories<'a>(desk: &'a Desk, chain: u64, judges: &[Judge]) -> Option<&'a Result<ro::Logs, String>> {
    let names = pool_names(judges);
    desk.pool.iter().find(|(for_names, for_chain, _)| *for_names == names && *for_chain == chain).map(|(_, _, got)| got)
}

pub fn judged_over<'a>(desk: &'a Desk, chain: u64, judges: &[Judge]) -> &'a ro::Logs {
    static EMPTY: std::sync::OnceLock<ro::Logs> = std::sync::OnceLock::new();
    match pool_histories(desk, chain, judges) {
        Some(Ok(logs)) => logs,
        _ => EMPTY.get_or_init(ro::Logs::default),
    }
}

pub fn ready_of(standings: &[(String, roster::Standing)]) -> Vec<String> {
    standings.iter().filter(|(_, st)| *st == roster::Standing::Confirmed).map(|(a, _)| a.clone()).collect()
}

fn pool_pointer_addrs(data: &Path, guild: &str, chain: u64, judges: &[Judge]) -> Vec<Judge> {
    let mut out: Vec<Judge> = Vec::new();
    for p in judges.iter().filter_map(|j| roster::member_copies(data, guild, &j.addr)).flat_map(|pile| v4::guild_pointers(&pile)) {
        if let Some((c, a)) = ro::pointer(&p) {
            if c == chain && !out.iter().any(|j| j.addr == a) {
                out.push(Judge { addr: a.to_string(), since: String::new(), carried: Vec::new() });
            }
        }
    }
    out
}

pub fn engaged_in(calls: &[([u8; 20], Vec<u8>)]) -> Vec<(String, String, u64)> {
    let engage = galeed_venue::abi::selector(galeed_venue::abi::ENGAGE);
    calls
        .iter()
        .filter(|(_, data)| data.get(..4) == Some(&engage[..]))
        .filter_map(|(to, data)| {
            let word = |i: usize| data.get(4 + 32 * i..4 + 32 * (i + 1));
            let terms = galeed::hexform::encode(word(0)?);
            let expires = u64::from_be_bytes(word(4)?.get(24..32)?.try_into().ok()?);
            Some((galeed::hexform::encode(to), terms, expires))
        })
        .collect()
}

pub fn with_landed(rows: &mut [Value], landed: &[(String, String, u64)]) -> bool {
    let mut changed = false;
    for r in rows.iter_mut() {
        let text = |k: &str| r.get(k).and_then(Value::as_str).map(str::to_ascii_lowercase);
        let target = text(n::K_VENUE).or_else(|| text(n::K_BOOK));
        let expires = match r.get(n::R_EXPIRES) {
            Some(Value::Int(e)) => Some(*e),
            _ => None,
        };
        let hit = landed.iter().any(|(t, terms, e)| target.as_deref() == Some(t.as_str()) && text(n::K_TERMS_HASH).as_deref() == Some(terms.as_str()) && expires == Some(*e));
        if hit && !v4::landed_row(r) && text(n::K_KIND).as_deref() == Some(n::ENGAGEMENT_ENGAGE) {
            if let Value::Obj(m) = r {
                m.push((n::K_LANDED.to_string(), Value::Bool(true)));
                m.sort_by(|a, b| a.0.cmp(&b.0));
                changed = true;
            }
        }
    }
    changed
}

pub fn mark_landed(data: &Path, guild: &str, landed: &[(String, String, u64)]) -> Result<(), String> {
    let _turn = crate::kept::changing();
    if landed.is_empty() {
        return Ok(());
    }
    let Some(path) = papers(data, guild).map(|p| p.join(ENGAGEMENTS_FILE)) else { return Ok(()) };
    let mut rows = engagements(data, guild)?;
    if !with_landed(&mut rows, landed) {
        return Ok(());
    }
    let bytes = json::canonical(&Value::Obj(vec![(n::K_ENGAGEMENTS.to_string(), Value::Arr(rows))])).map_err(|t| t.name().to_string())?;
    galeed_store::local::write(&path, &bytes).map_err(|e| e.to_string())
}

pub fn handed_out(rows: &[Value]) -> bool {
    engage_rows(rows).any(|r| !v4::landed_row(r) && r.get(n::K_ROUTE).and_then(Value::as_str) == Some(n::ROUTE_CALLDATA))
}

pub fn carried_in(rows: &[Value], input: &[u8]) -> Vec<(String, String, u64)> {
    engage_rows(rows)
        .filter(|r| !v4::landed_row(r))
        .filter_map(|r| {
            let (to, data) = v4::row_call(r)?;
            input.windows(data.len()).any(|w| w == data.as_slice()).then(|| engaged_in(&[(to, data)])).and_then(|mut e| e.pop())
        })
        .collect()
}

pub fn landed_by_tx(data: &Path, guild: &str, line: &Line, chain: u64, tx: &str) -> Result<usize, String> {
    let tx = tx.trim().to_ascii_lowercase();
    if !galeed::hexform::is_hex32(&tx) {
        return Err(crate::publish::SHAPE.to_string());
    }
    let (net, eps) = line.open(chain)?;
    let said = |face: Value| galeed_cli::codes::said_by(&face).unwrap_or_else(|| n::R_READ.to_string());
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    galeed_chain::proved::ask_ahead(&net.wire, eps.of(chain), &[(galeed_scan::scan::TX_METHOD.to_string(), Value::Arr(vec![s(&tx)])), (galeed_chain::settle::RECEIPT_METHOD.to_string(), Value::Arr(vec![s(&tx)]))]);
    let got = net.read_value(&eps, chain, galeed_scan::scan::TX_METHOD, Value::Arr(vec![s(&tx)]), &mut weakest).map_err(said)?;
    if matches!(got, Value::Null) {
        return Err(n::R_ENGAGE_TX_PENDING.to_string());
    }
    let read = galeed_scan::txform::read(&got).filter(|t| t.hash.eq_ignore_ascii_case(&tx)).ok_or_else(|| n::R_READ.to_string())?;
    if read.to.as_deref().map(canon) != Some(canon(guild)) {
        return Err(n::R_ENGAGE_TX_ELSEWHERE.to_string());
    }
    let receipt = net.read_value(&eps, chain, galeed_chain::settle::RECEIPT_METHOD, Value::Arr(vec![s(&tx)]), &mut weakest).map_err(said)?;
    galeed_cli::net::landed(Some(&receipt)).map_err(|(why, _)| why.to_string())?;
    let rows = engagements(data, guild)?;
    let carried = carried_in(&rows, &read.input);
    if carried.is_empty() {
        return Err(n::R_ENGAGE_TX_CARRIES_NONE.to_string());
    }
    let root = v4::chain_record_keys(&net, &eps, chain, guild).map_err(said)?.into_iter().next().unwrap_or_else(|| canon(guild));
    let mut landed = Vec::new();
    for (target, terms, expires) in carried {
        let Some(row) = rows.iter().find(|r| on_target(r, &target, &terms, expires)) else { continue };
        let (Some(key), Some((members, words))) = (hex32(&terms), row_arrays(row)) else { continue };
        if v4::on_book(&net, &eps, chain, &target, &root, &key, &members, &words, expires, BOOK_LOOK).map_err(said)?.is_some() {
            landed.push((target, terms, expires));
        }
    }
    if landed.is_empty() {
        return Err(n::R_ENGAGE_NOT_ON_BOOK.to_string());
    }
    mark_landed(data, guild, &landed)?;
    Ok(landed.len())
}

use v4::BOOK_LOOK;

fn on_target(r: &Value, target: &str, terms: &str, expires: u64) -> bool {
    let text = |k: &str| r.get(k).and_then(Value::as_str).map(str::to_ascii_lowercase);
    text(n::K_VENUE).or_else(|| text(n::K_BOOK)).as_deref() == Some(target) && text(n::K_TERMS_HASH).as_deref() == Some(terms) && r.get(n::R_EXPIRES) == Some(&Value::Int(expires))
}

pub fn row_arrays(r: &Value) -> Option<galeed_cli::v4::PanelArrays> {
    let list = |k: &str| match r.get(k) {
        Some(Value::Arr(a)) => a.iter().map(|x| x.as_str().map(str::to_string)).collect::<Option<Vec<String>>>(),
        _ => None,
    };
    let members = list(n::K_MEMBERS)?.iter().map(|m| galeed::hexform::decode(&m.to_ascii_lowercase()).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok())).collect::<Option<Vec<_>>>()?;
    let words = list(n::K_AMANAH_HASHES)?.iter().map(|w| hex32(w)).collect::<Option<Vec<_>>>()?;
    (members.len() == words.len()).then_some((members, words))
}

pub use galeed_cli::v4::row_block;

pub fn engagements(data: &Path, guild: &str) -> Result<Vec<Value>, String> {
    let Some(path) = papers(data, guild).map(|p| p.join(ENGAGEMENTS_FILE)) else { return Ok(Vec::new()) };
    if !galeed_store::local::exists(&path) {
        return Ok(Vec::new());
    }
    match v4::engagements_of(&path.into_os_string()) {
        Ok(Ok(rows)) => Ok(rows),
        Ok(Err(face)) => Err(roster::reason_of(&face)),
        Err(m) => Err(m.text()),
    }
}

pub(crate) fn engage_rows(rows: &[Value]) -> impl Iterator<Item = &Value> {
    rows.iter().filter(|r| r.get(n::K_KIND).and_then(Value::as_str) == Some(n::ENGAGEMENT_ENGAGE))
}

pub fn in_force(rows: &[Value], target: &Target, now: u64) -> bool {
    engaged_targets(rows).iter().any(|(t, r)| t == target && r.get(key::EXPIRES).and_then(Value::as_int).is_none_or(|e| e > now))
}

pub fn latest_row<'a>(rows: &'a [Value], target: &Target) -> Option<&'a Value> {
    engage_rows(rows).filter(|r| Target::of_row(r) == *target).last()
}

pub fn latest_on<'a>(rows: &'a [Value], target: &Target, chain: u64, first: u64) -> Option<&'a Value> {
    engage_rows(rows).filter(|r| Target::of_row(r) == *target && v4::row_chain(r, first) == chain).last()
}

pub fn row_chain(r: &Value, first: u64) -> u64 {
    v4::row_chain(r, first)
}

pub fn engaged_chains(rows: &[Value], first: u64) -> Vec<u64> {
    let mut out: Vec<u64> = Vec::new();
    for r in engage_rows(rows) {
        let c = v4::row_chain(r, first);
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

pub fn row_members(r: &Value) -> Vec<String> {
    match r.get(n::K_MEMBERS) {
        Some(Value::Arr(a)) => a.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        _ => Vec::new(),
    }
}

pub fn row_handed_out(r: &Value) -> bool {
    !v4::landed_row(r) && r.get(n::K_ROUTE).and_then(Value::as_str) == Some(n::ROUTE_CALLDATA)
}

pub fn pointer_counts(rows: &[Value], members_with_track: usize) -> (usize, usize) {
    (engaged_targets(rows).len(), members_with_track)
}


pub fn dispatched_targets(rows: &[Value]) -> Vec<Value> {
    engaged_targets(rows).into_iter().map(|(_, v)| v).collect()
}

pub fn engaged_targets(rows: &[Value]) -> Vec<(Target, Value)> {
    let mut out: Vec<(Target, Value)> = Vec::new();
    for r in engage_rows(rows) {
        let t = Target::of_row(r);
        let standard = t.standard.as_ref().filter(|h| !h.is_empty()).map(|h| (n::K_CODE_HASH.to_string(), s(h)));
        let face = Value::Obj(standard.into_iter().chain([
            (key::EXPIRES.to_string(), r.get(n::R_EXPIRES).cloned().unwrap_or(Value::Null)),
            (key::KIND.to_string(), s(if r.get(n::K_BOOK).is_some() { n::K_BOOK } else { n::K_VENUE })),
            (key::MEMBERS.to_string(), Value::Int(match r.get(n::K_MEMBERS) {
                Some(Value::Arr(a)) => a.len() as u64,
                _ => 0,
            })),
            (key::ROSTER.to_string(), r.get(n::K_ROSTER_HASH).cloned().unwrap_or(Value::Null)),
            (key::ROUTER.to_string(), r.get(n::K_ROUTER).cloned().unwrap_or(Value::Null)),
            (key::TARGET.to_string(), s(&t.at)),
            (key::TX.to_string(), r.get(n::K_TX_HASH).cloned().unwrap_or(Value::Null)),
        ]).collect());
        match out.iter_mut().find(|(x, _)| *x == t) {
            Some((_, v)) => *v = face,
            None => out.push((t, face)),
        }
    }
    out
}

fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}

pub fn standard_items(data: &Path, guild: &str, draft: &roster::Draft, covenant: Option<&ro::Covenant>, chain: u64) -> Vec<(Value, Value)> {
    let mut out: Vec<(Value, Value)> = Vec::new();
    let push = |out: &mut Vec<(Value, Value)>, body: &Value, it: Value| {
        let code = str_of(&it, n::S_CODE_HASH).to_lowercase();
        if galeed::hexform::is_hex32(&code) && !out.iter().any(|(_, x)| str_of(x, n::S_CODE_HASH).to_lowercase() == code) {
            out.push((body.clone(), it));
        }
    };
    if let Some(c) = covenant {
        let item = |h: &str| Value::Obj(vec![(n::S_CODE_HASH.to_string(), Value::Str(h.to_lowercase()))]);
        for v in c.venues.iter().flatten().filter(|v| v.chain_id == chain && crate::amanah::is_zero_address(&v.contract)) {
            push(&mut out, &c.raw, item(&v.code_hash));
        }
        if let Some(Value::Obj(keys)) = &c.quotes {
            for (k, _) in keys {
                if let Ok(ro::QuoteKey { chain: at, item: ro::QuoteItem::Standard(h), .. }) = ro::quote_key(k) {
                    if at == chain {
                        push(&mut out, &c.raw, item(&h));
                    }
                }
            }
        }
    }
    for j in &draft.judges {
        let Some(pile) = roster::member_pile(data, guild, &j.addr) else { continue };
        let body = v4::member_amanah(&pile);
        if let Some(Value::Arr(items)) = body.get(crate::amanah::member::STANDARDS) {
            for it in items {
                push(&mut out, &body, it.clone());
            }
        }
    }
    out
}

pub fn form_whole(form: &EngageForm) -> bool {
    !form.book || (!form.panel_book.trim().is_empty() && !form.standard_code_hash.trim().is_empty())
}

#[derive(Clone, Debug, Default)]
pub struct Desk {
    pub pool: Vec<(Vec<String>, u64, Result<ro::Logs, String>)>,
    pub seats: Vec<(Vec<String>, u64, Result<v4::Seats, String>)>,
    pub form: EngageForm,
    pub item: Option<(Value, Value)>,
    pub paper_path: String,
    pub claim_verifier: String,
    pub claim_note: String,
    pub claim_memo: String,
    pub confirming: bool,
    pub fee: Option<Result<(u64, u128, bool), String>>,
    pub fee_asked: bool,
    pub fee_of: (String, String),
    pub on: Option<(Vec<u64>, Vec<(u64, String)>)>,
    pub there: Vec<u64>,
    pub router_rules: String,
    pub router_confirming: bool,
    pub logs: Option<ro::Logs>,
    pub says: Option<String>,
    pub landed_tx: String,
    pub landed: Option<Result<usize, String>>,
    pub drawer: String,
    pub drawer_read: bool,
    pub custom_open: bool,
    pub custom_type: Option<Result<String, String>>,
    pub draw_rows: Vec<DrawRow>,
}

#[cfg(test)]
mod arrival_tests {
    use super::*;

    #[test]
    fn a_report_arriving_with_no_node_on_the_guilds_line_is_refused_by_name() {
        let d = std::env::temp_dir().join(format!("gl-t170-arrival-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let got = arrival(&d, "0x1111111111111111111111111111111111111111", &crate::endpoints::Named::default(), b"{}");
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(got, Err(crate::endpoints::R_NO_NODES.to_string()), "没有节点即具名拒");
    }

    #[test]
    fn an_arrival_reading_kept_is_read_back_on_the_window_thread() {
        let d = std::env::temp_dir().join(format!("gl-t186-reads-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let g = "0x1111111111111111111111111111111111111111";
        let _held = crate::kept::holding();
        assert_eq!(report_reads(&d, g), Ok(Vec::new()), "持住「还没有」");
        let r = ReportRead { current: "0x2222222222222222222222222222222222222222".into(), keys: vec!["0x2222222222222222222222222222222222222222".into(), "0x3333333333333333333333333333333333333333".into()] };
        keep_report_read(&d, g, "0xaa", &r).expect("记下");
        let got = report_reads(&d, g);
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(got, Ok(vec![("0xaa".to_string(), r)]), "同窗再读即见这一趟的到达读数");
    }
}

#[cfg(test)]
mod draws_tests {
    use super::*;

    #[test]
    fn a_case_whose_code_does_not_read_is_judged_again_and_nothing_is_rescanned() {
        use galeed_venue::deployment::Recognised as R;
        let case = "0x00000000000000000000000000000000000000e7".to_string();
        let stood = |_: &str, _: u64| Ok::<bool, ()>(true);
        let mut st = Draws::default();
        let mut reads = 0;
        let mut fresh = vec![(case.clone(), 7u64)];
        for head in [10u64, 11, 12] {
            let start = st.scanned.map_or(0, |b| b + 1);
            let pending = st.take_pending(std::mem::take(&mut fresh), Some(head));
            assert_eq!(pending, vec![(case.clone(), 7)], "每趟只这一案");
            let (watch, unread) = judge_pending(&pending, |_| {
                reads += 1;
                R::Unavailable { reading: "unavailable".into(), who: Vec::new() }
            }, |_, _| true, stood);
            assert!(watch.is_empty());
            st.unread = unread;
            assert_eq!(st.scanned, Some(head), "日志照推:第 {head} 块以前不再问");
            assert!(start <= head);
        }
        assert_eq!(reads, 3, "一趟一次读码,不多");
        let pending = st.take_pending(Vec::new(), None);
        let (watch, unread) = judge_pending(&pending, |_| R::RedLine { want: String::new(), got: "0xcc".into(), sourcing: "agreed" }, |c, code| c == case && code == "0xcc", stood);
        assert_eq!((watch, unread), (vec![(case.clone(), 7)], Vec::new()));
        st.unread = vec![(case.clone(), 7)];
        assert_eq!(st.take_pending(vec![(case.to_ascii_uppercase().replace("0X", "0x"), 9)], None).len(), 1);
        let gone = |r: R| judge_pending(&[(case.clone(), 7)], move |_| r.clone(), |_, _| false, stood);
        assert_eq!(gone(R::NoCode { sourcing: "agreed" }), (Vec::new(), Vec::new()));
        assert_eq!(gone(R::Yes { code_hash: "0xcc".into(), sourcing: "agreed" }), (Vec::new(), Vec::new()));
    }

    #[test]
    fn a_reading_over_its_time_is_begun_anew_once_and_then_said_with_its_network_and_step() {
        let ms = std::time::Duration::from_millis;
        let until_cut = |turn: &Turn| {
            while !galeed_chain::action::unwanted() {
                std::thread::sleep(ms(2));
            }
            assert!(!turn.before_send()(), "victim: a guild charged for a sending begun after it was told nothing was sent");
            Err::<u64, &str>("cut")
        };
        let tries = std::cell::Cell::new(0);
        let second = in_time(&[ms(20), ms(5_000)], |turn| {
            tries.set(tries.get() + 1);
            if tries.get() == 1 { until_cut(turn) } else { Ok(7) }
        });
        assert_eq!((second, tries.get()), (Some(Ok(7)), 2), "begun anew: what had stopped answering is asked again");
        assert_eq!(in_time(&[ms(10), ms(10)], until_cut), None, "victim: a guild looking at a running line that never ends");
        assert_eq!(in_time(&[ms(5_000), ms(5_000)], |_| Err::<u64, _>("no covenant")), Some(Err("no covenant")), "a refusal in time is said at once, not tried again");
        let sent = in_time(&[ms(20), ms(20)], |turn| {
            assert!(turn.before_send()());
            std::thread::sleep(ms(40));
            assert!(!galeed_chain::action::unwanted(), "victim: a guild told nothing was sent while its transaction is on its way");
            Err::<u64, _>("receipt not seen")
        });
        assert_eq!(sent, Some(Err("receipt not seen")), "once sending has begun it is never cut and never sent twice");
        for (why, zh) in [(R_LATE_ROSTER, "读行会名单超过时限,没有发出"), (R_LATE_CHECK, "核对成员与已有承接超过时限,没有发出")] {
            let said = crate::lang::with_detail(why, format!("{}=10", n::K_CHAIN));
            assert_eq!(late_said(&crate::roster::reason_of(&crate::roster::refused(&said))), Some((why, 10)));
            crate::lang::set(crate::lang::Lang::Zh);
            let (sentence, _) = crate::deskcore::refusal_parts(&crate::actions::Refusal::named(said));
            assert!(sentence.ends_with(zh) && sentence.contains("OP Mainnet"), "{sentence}");
        }
    }

    #[test]
    fn a_guild_watches_what_it_engaged_on_and_nothing_else() {
        let row = |members: Vec<(&str, &str)>| Value::Obj(members.into_iter().map(|(k, v)| (k.to_string(), Value::Str(v.into()))).collect());
        let (standard, book, venue) = (format!("0x{}", "aa".repeat(32)), format!("0x{}", "b0".repeat(20)), format!("0x{}", "c1".repeat(20)));
        let engaged = [row(vec![(n::K_BOOK, &book), (n::K_CODE_HASH, &standard), (n::K_TERMS_HASH, &standard)]), row(vec![(n::K_VENUE, &venue), (n::K_CODE_HASH, "0xdd")])];
        let case = format!("0x{}", "e7".repeat(20));
        assert!(engaged_for(&engaged, &case, &standard.to_ascii_uppercase().replacen("0X", "0x", 1)), "any contract of the standard; victim: the two sides whose judge nobody draws");
        assert!(engaged_for(&engaged, &venue.to_ascii_uppercase().replacen("0X", "0x", 1), "0xdd"), "the venue itself");
        assert!(!engaged_for(&engaged, &case, "0xdd") && !engaged_for(&engaged, &case, &format!("0x{}", "ab".repeat(32))) && !engaged_for(&[], &case, &standard), "victim: a guild that pays the gas of draws it never took on");
    }

    #[test]
    fn an_account_of_the_quoted_code_that_no_contract_opened_is_never_watched() {
        use galeed_venue::deployment::Recognised as R;
        let pending = [("0x00000000000000000000000000000000000000f1".to_string(), 7), ("0x00000000000000000000000000000000000000a1".to_string(), 8), ("0x00000000000000000000000000000000000000c1".to_string(), 9)];
        let code = |_: &str| R::Yes { code_hash: "0xcc".into(), sourcing: "agreed" };
        let (watch, unread) = judge_pending(&pending, code, |_, _| true, |c, at| match at {
            7 => Ok(false),
            8 => Ok(true),
            _ => Err(c.to_string()),
        });
        assert_eq!((watch, unread), (vec![pending[1].clone()], vec![pending[2].clone()]), "victim: a guild that pays the gas of draws in an account someone wrote to look like a case");
    }

    #[test]
    fn a_runs_refusal_is_a_cases_own_never_the_cases_left_unread() {
        let row = |why: &str| DrawRow { case: "0xe7".into(), why: Some(why.to_string()), sent: None };
        assert_eq!(said_of(&[row(v4::DRAW_NO_FUNDS)]).as_deref(), Some(v4::DRAW_NO_FUNDS));
        assert_eq!(said_of(&[row(v4::DRAW_NOT_ARMED)]), None, "盯着的常态不是拒");
        assert_eq!(said_of(&[]), None, "只有未判定的案:一趟照常,无拒");
    }

    #[test]
    fn a_panel_not_at_hand_says_the_read_that_failed() {
        assert_eq!(panel_why(None), v4::DRAW_PANEL_UNKNOWN);
        assert_eq!(panel_why(Some("cases.chain-unread")), "cases.chain-unread");
    }

    #[test]
    fn the_cases_left_unread_are_kept_plainly() {
        use draw_key as k;
        let data = std::env::temp_dir().join(format!("galeed-draws-unread-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let g = "0x1111111111111111111111111111111111111111";
        let d = Draws { scanned: Some(12), unread: vec![("0xe7".into(), 7)], ..Draws::default() };
        d.write(&data, g).expect("写");
        assert_eq!(Draws::read(&data, g).expect("读"), d, "写盘再读回相等");
        let Some(Value::Arr(rows)) = d.face().get(k::UNREAD).cloned() else { panic!("没有 unread") };
        assert_eq!(rows, vec![json_obj(vec![(k::BLOCK, Value::Int(7)), (k::CASE, s("0xe7"))])], "每行只有案与块");
        let old = json_obj(vec![(k::CASES, Value::Arr(Vec::new())), (k::SCANNED, Value::Int(3))]);
        write_json(papers(&data, g).map(|p| p.join(DRAWS_FILE)), &old).expect("旧档");
        assert_eq!(Draws::read(&data, g).expect("旧档读得").unread, Vec::new(), "缺这一栏读作空");
        let _ = std::fs::remove_dir_all(&data);
    }

    fn kept(data: &Path, g: &str) -> Draws {
        let d = Draws { unread: Vec::new(), scanned: Some(10), cases: vec![("0x00000000000000000000000000000000000000e7".into(), 9)], last: Some(("0x00000000000000000000000000000000000000e7".into(), Some(11), format!("0x{}", "ab".repeat(32)))), said: None, drawer: String::new() };
        d.write(data, g).expect("written");
        d
    }

    #[test]
    fn a_draw_that_did_not_read_keeps_the_record_on_disk_and_says_why() {
        let data = std::env::temp_dir().join(format!("galeed-draws-landed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let g = "0x00000000000000000000000000000000000000a1";
        let on_disk = kept(&data, g);
        let got = draws_landed(&data, g, None, Err(crate::endpoints::NO_SECTION.into()));
        assert_eq!((got.cases.clone(), got.last.clone()), (on_disk.cases.clone(), on_disk.last.clone()), "the record on disk, not an empty one");
        assert_eq!(got.said.as_deref(), Some(crate::endpoints::NO_SECTION));
        let shown = Draws { said: None, ..on_disk.clone() };
        assert_eq!(draws_landed(&data, g, Some(shown.clone()), Ok(Draws::default())), Draws::default(), "a run that read is its own record");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn choosing_the_draw_key_leaves_every_networks_record_as_it_was() {
        let data = std::env::temp_dir().join(format!("galeed-draws-networks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let g = "0x00000000000000000000000000000000000000a1";
        kept(&data, g);
        let path = || papers(&data, g).map(|p| p.join(DRAWS_FILE));
        let Some(Value::Obj(mut m)) = read_json(path()).unwrap() else { panic!("the record") };
        let second = json_obj(vec![("11155420", json_obj(vec![(draw_key::SCANNED, Value::Int(77))]))]);
        m.push((draw_key::CHAINS.to_string(), second.clone()));
        write_json(path(), &Value::Obj(m)).unwrap();
        let mid_scan = Draws::read(&data, g).unwrap();
        let key = "0x00000000000000000000000000000000000000b9";
        set_drawer(&data, g, key).unwrap();
        assert_eq!(read_json(path()).unwrap().and_then(|v| v.get(draw_key::CHAINS).cloned()), Some(second), "victim: a guild on two networks whose second network is scanned again from its start");
        Draws { scanned: Some(99), ..mid_scan }.write_on(&data, g, 1).unwrap();
        let now = Draws::read(&data, g).unwrap();
        assert_eq!((now.drawer.as_str(), now.scanned), (key, Some(99)), "a scan begun before the key was chosen does not put the old key back");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn the_drawer_kept_is_an_address_or_nothing() {
        let data = std::env::temp_dir().join(format!("galeed-draws-drawer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let g = "0x00000000000000000000000000000000000000a1";
        let on_disk = kept(&data, g);
        let key = "0x00000000000000000000000000000000000000B9";
        set_drawer(&data, g, key).expect("an address is kept");
        let read = Draws::read(&data, g).unwrap();
        assert_eq!(read.drawer, key.to_ascii_lowercase());
        assert_eq!((read.cases, read.last), (on_disk.cases.clone(), on_disk.last.clone()), "the rest kept");
        assert_eq!(set_drawer(&data, g, "0x12"), Err(R_DRAWER.to_string()));
        assert_eq!(Draws::read(&data, g).unwrap().drawer, key.to_ascii_lowercase(), "a refused key writes nothing");
        set_drawer(&data, g, "").expect("cleared");
        assert_eq!(Draws::read(&data, g).unwrap().drawer, "");
        let _ = std::fs::remove_dir_all(&data);
    }
}

#[cfg(test)]
mod subscription_tests {
    use super::*;
    use crate::served::Said;

    #[test]
    fn an_expiry_reads_as_a_whole_number_or_not_at_all() {
        assert_eq!(asked_expires(""), Some(None));
        assert_eq!(asked_expires(" 1900000000 "), Some(Some(1_900_000_000)));
        assert_eq!(asked_expires("0"), Some(Some(0)));
        for bad in ["+5", "007", "-1", "1e9", "soon", "9007199254740992"] {
            assert_eq!(asked_expires(bad), None, "{bad}");
        }
    }

    const V: &str = "0x00000000000000000000000000000000000000c1";
    const W: &str = "0x00000000000000000000000000000000000000c2";

    fn sub(addr: &str, said: Option<Said>, names_me: bool, ever: bool) -> Sub {
        Sub { addr: addr.into(), since: 1, released: None, read: said.map(|said| Read { said, names_me, at: 9, sourcing: "agreed".into() }), ever_listed: ever || names_me, on: Vec::new() }
    }

    #[test]
    fn a_subscription_keeps_the_first_chains_reading_in_its_old_cell_and_each_added_chains_beside_it() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0u8; 16], "guild");
        let g = crate::account::root_of(&d, &me);
        write_subs(&d, &g, &[sub(V, None, false, false)]).expect("an old row with no chain");
        assert!(subs(&d, &g).expect("reads")[0].on.is_empty(), "an old row is the first chain's");
        let read = |names_me: bool| Read { said: Said::Service(vec![g.clone()]), names_me, at: 9, sourcing: "agreed".into() };
        keep_reads(&d, &g, &[(1, vec![(V.to_string(), read(false))]), (10, vec![(V.to_string(), read(true))])], 1).expect("kept");
        let back = subs(&d, &g).expect("reads back");
        assert_eq!(back[0].read, Some(read(false)), "the first chain in the old cell");
        assert_eq!(back[0].on, vec![(10, read(true))], "the added chain beside it");
        assert!(back[0].ever_listed, "listed on any chain counts");
    }

    #[test]
    fn each_reading_of_the_verifier_list_is_a_state_of_its_own() {
        assert_eq!(sub_state(&sub(V, None, false, false)), SUB_INVITED, "没读过链即已邀");
        assert_eq!(sub_state(&sub(V, Some(Said::Service(vec![])), true, false)), SUB_LISTED, "名单列了我");
        assert_eq!(sub_state(&sub(V, Some(Said::Service(vec![])), false, false)), SUB_INVITED, "名单没列我");
        assert_eq!(sub_state(&sub(V, Some(Said::None), false, false)), SUB_INVITED, "无名单");
        assert_eq!(sub_state(&sub(V, Some(Said::Service(vec![])), false, true)), SUB_WITHDRAWN, "列过又撤");
        assert_eq!(sub_state(&sub(V, Some(Said::Unread { token: "E_KIND".into(), index: None }), false, true)), SUB_UNREAD, "读不出与没列分开");
        assert_eq!(sub_state(&sub(V, Some(Said::Mismatch), false, false)), SUB_MISMATCH);
        let mut gone = sub(V, Some(Said::Service(vec![])), true, true);
        gone.released = Some(5);
        assert_eq!(sub_state(&gone), SUB_RELEASED);
    }

    #[test]
    fn the_bench_becomes_exactly_those_listing_this_seat_and_the_rest_come_off() {
        let rows = vec![sub(V, Some(Said::Service(vec![])), true, true), sub(W, Some(Said::Service(vec![])), false, true)];
        let mut d = roster::Draft::default();
        d.verifiers.push(roster::Verifier { addr: W.into(), ..roster::Verifier::default() });
        assert_eq!(bench_into(&mut d, &rows), (1, 1), "加已列的一位,撤未互列的一位");
        assert_eq!(d.verifiers.iter().map(|v| v.addr.clone()).collect::<Vec<_>>(), vec![V.to_string()]);
        let mut list = vec![W.to_string()];
        assert_eq!(bench_list_into(&mut list, &rows), (1, 1));
        assert_eq!(list, vec![V.to_string()], "判官的名单同一判据");
    }
}

#[cfg(test)]
mod pool_tests {
    use super::*;

    #[test]
    fn a_note_signed_under_any_key_of_the_members_record_counts() {
        let (a, b, c, x) = (
            "0x00000000000000000000000000000000000000a1",
            "0x00000000000000000000000000000000000000b2",
            "0x00000000000000000000000000000000000000d4",
            "0x00000000000000000000000000000000000000c3",
        );
        let id = format!("0x{}", "11".repeat(32));
        let sent = Dispatched { notes: vec![id.clone()], judges: vec![a.to_string(), b.to_string(), c.to_string()] };
        assert!(counts(&sent, Some(b), &id), "signed under the key the member moved to");
        assert!(counts(&sent, Some(a), &id), "signed under the listed key");
        assert!(counts(&sent, Some(c), &id), "signed by another listed judge than the one whose ledger holds the entry");
        assert!(!counts(&sent, Some(x), &id), "a key outside every listed record");
        assert!(!counts(&sent, Some(b), &format!("0x{}", "22".repeat(32))), "no member's ledger points at it");
        assert!(!counts(&sent, None, &id), "a note naming no judge");
    }

    #[test]
    fn a_listed_judge_counts_without_a_ledger_kept_here() {
        let d = std::env::temp_dir().join(format!("gl-dispatched-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let guild = "0x3333333333333333333333333333333333333333";
        let (a, b) = ("0x00000000000000000000000000000000000000A1", "0x00000000000000000000000000000000000000b2");
        let judges = vec![Judge { addr: a.into(), since: String::new(), carried: Vec::new() }, Judge { addr: b.into(), since: String::new(), carried: Vec::new() }];
        let got = dispatched(&d, guild, &judges);
        assert_eq!(got.judges, vec![canon(a), canon(b)], "本机无账本,列名之址照入判官钥集");
        let id = format!("0x{}", "11".repeat(32));
        let sent = Dispatched { notes: vec![id.clone()], ..got };
        assert!(counts(&sent, Some(b), &id), "名录判官乙署名、条目在别的判官账本里,即算");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_verifier_that_moved_its_key_is_one_record() {
        let (v1, v2, x) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000b2", "0x00000000000000000000000000000000000000c3");
        let reads = vec![("0xr".to_string(), ReportRead { current: v2.to_uppercase().replace("0X", "0x"), keys: vec![v1.to_string(), v2.to_string()] })];
        assert_eq!(record_of(&reads, v1), (v2.to_string(), vec![v1.to_string(), v2.to_string()]), "旧钥:同一记录,显现钥");
        assert_eq!(record_of(&reads, v2).1, vec![v2.to_string(), v1.to_string()], "新钥:同一记录");
        assert_eq!(record_of(&reads, x), (x.to_string(), vec![x.to_string()]), "无读数:自成一行");
    }

    #[test]
    fn the_panels_of_the_guilds_other_keys_are_read_beside_its_own() {
        let d = std::env::temp_dir().join(format!("gl-record-rows-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (old, new, other) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000b2", "0x00000000000000000000000000000000000000c3");
        let put = |k: &str, expires: u64| {
            let f = papers(&d, k).unwrap().join(ENGAGEMENTS_FILE);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(&f, format!(r#"{{"engagements":[{{"expires":{expires}}}]}}"#)).unwrap();
        };
        put(old, 1_900_000_000);
        put(new, 1_800_000_000);
        put(other, 1_700_000_000);
        let logs = ro::Logs {
            declarations: vec![ro::Declaration { emitter: old.into(), block_number: 3, log_index: 0, to: new.into() }],
            accessions: vec![ro::Accession { emitter: new.into(), block_number: 3, log_index: 1, holder: old.into(), root: old.into() }],
            ..ro::Logs::default()
        };
        let rows = record_rows(&d, &logs, new);
        assert_eq!(rows.iter().filter_map(|r| r.get(n::R_EXPIRES).cloned()).collect::<Vec<_>>(), vec![Value::Int(1_900_000_000)], "只读本会记录的旧钥那一份");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_listed_pool_is_never_empty_for_what_this_machine_did_not_keep() {
        let d = std::env::temp_dir().join(format!("gl-precheck-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let guild = "0x3333333333333333333333333333333333333333";
        let key = galeed::cryptox::Privkey::from_bytes(&[1u8; 32]).expect("钥在域内");
        let form = EngageForm { expires: "not-a-time".into(), ..EngageForm::default() };
        let said = |judges: &[Judge]| {
            let got = engage(&d, guild, &key, &Line::Flags(&[]), 1, &ro::Logs::default(), judges, &form, 0, crate::company::Ask::default());
            got.err().and_then(|v| v.get(n::K_REASON).and_then(Value::as_str).map(str::to_string))
        };
        let listed = vec![Judge { addr: "0x7E5F4552091A69125d5DfCb7b8C2659029395Bdf".into(), since: String::new(), carried: Vec::new() }];
        assert_eq!(said(&[]), Some(R_POOL_EMPTY.to_string()), "名单无判官即池空");
        assert_eq!(said(&listed), Some(R_EXPIRES.to_string()), "名单有判官、本机无成员账本:不说池空,走到下一判");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_pool_is_the_engagements_judgment_for_its_members_or_not_read() {
        let d = std::env::temp_dir().join(format!("gl-pool-{}", std::process::id()));
        let guild = "0x3333333333333333333333333333333333333333";
        let a = "0x7E5F4552091A69125d5DfCb7b8C2659029395Bdf";
        let b = "0x2b5ad5c4795c026514f8317c7a215e218dccd6cf";
        let judges = vec![Judge { addr: a.into(), since: String::new(), carried: Vec::new() }, Judge { addr: b.into(), since: String::new(), carried: Vec::new() }];
        let mut desk = Desk::default();
        assert_eq!(pool_ready(&desk, &d, guild, 1, &judges), None, "none read");
        let rows = vec![
            v4::SeatRow { listed: canon(a), final_addr: canon(a), why: None },
            v4::SeatRow { listed: canon(b), final_addr: canon(b), why: Some(galeed_cli::names::EXCLUDE_UNANCHORED) },
        ];
        let seats = v4::Seats { members: vec![galeed::hexform::decode_form(&canon(a)).try_into().unwrap()], rows, excluded: Vec::new(), roots: Vec::new(), missed: false };
        desk.seats = vec![(pool_names(&judges), 1, Ok(seats.clone()))];
        assert_eq!(pool_ready(&desk, &d, guild, 1, &judges), Some(Ok(vec![(canon(a), roster::Standing::Confirmed), (canon(b), roster::Standing::Pending)])), "每一席即承接那一判");
        assert_eq!(seat_reasons(&seats), vec![(canon(b), canon(b), galeed_cli::names::EXCLUDE_UNANCHORED)], "被排除者与原因");
        assert_eq!(pool_ready(&desk, &d, guild, 2, &judges), None, "another chain");
        assert_eq!(pool_ready(&desk, &d, guild, 1, &[]), None, "other members");
        desk.seats = vec![(pool_names(&judges), 1, Err("chain-read".into()))];
        assert_eq!(pool_ready(&desk, &d, guild, 1, &judges), Some(Err("chain-read".into())));
        keep_pool(&mut desk, 10, &judges, (Err("chain-read".into()), Ok(seats.clone())));
        assert!(pool_ready(&desk, &d, guild, 10, &judges).is_some_and(|r| r.is_ok()), "the pool on an added chain is its own slot");
        assert_eq!(pool_ready(&desk, &d, guild, 1, &judges), Some(Err("chain-read".into())), "and does not push out the first chain's");
        forget_pool(&mut desk);
        assert_eq!(pool_ready(&desk, &d, guild, 1, &judges), None, "成员读或承接落地即作废,再读");
    }
}

#[cfg(test)]
mod landed_tests {
    use super::*;

    const BOOK: &str = "0xcf7ed3acca5a467e9e704c703e8d87f634fb0fc9";

    fn row(expires: u64, block: Option<u64>) -> Value {
        let mut m = vec![
            (n::K_BOOK.to_string(), Value::Str(BOOK.into())),
            (n::R_EXPIRES.to_string(), Value::Int(expires)),
            (n::K_KIND.to_string(), Value::Str(n::ENGAGEMENT_ENGAGE.into())),
            (n::K_TERMS_HASH.to_string(), Value::Str(format!("0x{}", "ab".repeat(32)))),
        ];
        if let Some(b) = block {
            let receipt = json::read_open(format!(r#"{{"blockNumber":"0x{b:x}"}}"#).as_bytes()).expect("a receipt as a node gives it");
            m.push((n::K_BLOCK.to_string(), v4::landed_block(Some(&receipt))));
        }
        Value::Obj(m)
    }

    fn handed(expires: u64) -> Value {
        let mut r = row(expires, None);
        if let Value::Obj(m) = &mut r {
            m.push((n::K_MEMBERS.to_string(), Value::Arr(vec![Value::Str(format!("0x{}", "11".repeat(20)))])));
            m.push((n::K_AMANAH_HASHES.to_string(), Value::Arr(vec![Value::Str(format!("0x{}", "22".repeat(32)))])));
            m.push((n::K_ROSTER_HASH.to_string(), Value::Str(format!("0x{}", "33".repeat(32)))));
            m.push((n::K_ROUTER.to_string(), Value::Str(format!("0x{}", "00".repeat(20)))));
        }
        r
    }

    #[test]
    fn an_engagement_handed_out_is_in_force_once_its_transaction_carries_it() {
        let terms = format!("0x{}", "ab".repeat(32));
        let mut rows = vec![handed(1_900_000_000)];
        assert_eq!(v4::expires_early(&rows, BOOK, &terms, 1_800_000_000, 1_700_000_000), None, "handed out: not yet on chain");
        let (_, call) = v4::row_call(&rows[0]).expect("the row names its whole call");
        let mut input = galeed_venue::abi::selector("execTransaction(address,uint256,bytes)").to_vec();
        input.extend_from_slice(&[0u8; 96]);
        input.extend_from_slice(&call);
        input.extend_from_slice(&[0u8; 28]);
        assert!(carried_in(&rows, &input[..input.len() - 40]).is_empty(), "a call cut short is not that call");
        let landed = carried_in(&rows, &input);
        assert_eq!(landed, vec![(BOOK.to_string(), terms.clone(), 1_900_000_000)]);
        assert!(with_landed(&mut rows, &landed));
        assert_eq!(v4::expires_early(&rows, BOOK, &terms, 1_800_000_000, 1_700_000_000), Some(1_900_000_000), "on chain: in force");
        assert!(carried_in(&rows, &input).is_empty(), "a row marked once is not read again");
        let other = v4::row_call(&handed(1_950_000_000)).unwrap().1;
        assert!(carried_in(&[handed(1_900_000_000)], &other).is_empty(), "another engagement's call");
    }

    #[test]
    fn a_panel_not_yet_on_chain_is_no_panel_in_force() {
        let terms = format!("0x{}", "ab".repeat(32));
        let pending = vec![row(1_900_000_000, None)];
        assert_eq!(v4::expires_early(&pending, BOOK, &terms, 1_800_000_000, 1_700_000_000), None, "a proposal not executed");
        assert_eq!(v4::expires_early(&[row(1_900_000_000, Some(9))], BOOK, &terms, 1_800_000_000, 1_700_000_000), Some(1_900_000_000), "a send that landed");
        let mut data = galeed_venue::abi::selector(galeed_venue::abi::ENGAGE).to_vec();
        data.extend_from_slice(&galeed::hexform::decode_form(&terms));
        data.extend_from_slice(&[0u8; 96]);
        let mut exp = [0u8; 32];
        exp[24..].copy_from_slice(&1_900_000_000u64.to_be_bytes());
        data.extend_from_slice(&exp);
        let to: [u8; 20] = galeed::hexform::decode_form(BOOK).try_into().unwrap();
        let landed = engaged_in(&[(to, data)]);
        assert_eq!(landed, vec![(BOOK.to_string(), terms.clone(), 1_900_000_000)]);
        let mut rows = pending;
        assert!(with_landed(&mut rows, &landed));
        assert!(!with_landed(&mut rows, &landed), "marked once");
        assert_eq!(v4::expires_early(&rows, BOOK, &terms, 1_800_000_000, 1_700_000_000), Some(1_900_000_000), "executed: in force");
    }
}

pub const DRAWS_FILE: &str = "draws.json";

pub mod draw_key {
    pub const SCANNED: &str = "scanned";
    pub const CASES: &str = "cases";
    pub const CASE: &str = "case";
    pub const BLOCK: &str = "block";
    pub const TX: &str = "tx";
    pub const FROM: &str = "from";
    pub const LAST: &str = "last";
    pub const SAID: &str = "said";
    pub const DRAWER: &str = "drawer";
    pub const WATCHING: &str = "watching";
    pub const UNREAD: &str = galeed_cli::names::K_UNREAD;
    pub const ROWS: &str = "rows";
    pub const WHY: &str = "why";
    pub const CHAINS: &str = "chains";
}

pub fn first_of(data: &Path, guild: &str, or: u64) -> u64 {
    crate::endpoints::home_chains(data, guild).and_then(|s| s.first().copied()).unwrap_or(or)
}

pub fn guild_chains(data: &Path, guild: &str, chain: u64) -> Vec<u64> {
    crate::endpoints::home_chains(data, guild).filter(|set| set.contains(&chain)).unwrap_or_else(|| vec![chain])
}

fn apart(data: &Path, guild: &str, chain: u64) -> Option<u64> {
    let set = crate::endpoints::home_chains(data, guild)?;
    (set.len() > 1 && set.contains(&chain)).then(|| set[0])
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draws {
    pub scanned: Option<u64>,
    pub cases: Vec<(String, u64)>,
    pub last: Option<(String, Option<u64>, String)>,
    pub said: Option<String>,
    pub drawer: String,
    pub unread: Vec<(String, u64)>,
}

impl Draws {
    pub fn read(data: &Path, guild: &str) -> Result<Draws, String> {
        let Some(v) = read_json(papers(data, guild).map(|p| p.join(DRAWS_FILE)))? else { return Ok(Draws::default()) };
        Ok(Draws::of(&v))
    }

    pub fn read_on(data: &Path, guild: &str, chain: u64) -> Result<Draws, String> {
        let Some(v) = read_json(papers(data, guild).map(|p| p.join(DRAWS_FILE)))? else { return Ok(Draws::default()) };
        if apart(data, guild, chain).is_none_or(|first| first == chain) {
            return Ok(Draws::of(&v));
        }
        let drawer = Draws::of(&v).drawer;
        let on = v.get(draw_key::CHAINS).and_then(|c| c.get(&chain.to_string())).cloned().unwrap_or(Value::Null);
        Ok(Draws { drawer, ..Draws::of(&on) })
    }

    pub fn write_on(&self, data: &Path, guild: &str, chain: u64) -> Result<(), String> {
        let _turn = crate::kept::changing();
        let path = papers(data, guild).map(|p| p.join(DRAWS_FILE));
        let held = read_json(path.clone())?.unwrap_or(Value::Null);
        let mut chains: Vec<(String, Value)> = match held.get(draw_key::CHAINS) {
            Some(Value::Obj(m)) => m.clone(),
            _ => Vec::new(),
        };
        let top = if apart(data, guild, chain).is_none_or(|first| first == chain) {
            let drawer = if held == Value::Null { self.drawer.clone() } else { Draws::of(&held).drawer };
            Draws { drawer, ..self.clone() }.face()
        } else {
            let mut here = self.face();
            if let Value::Obj(m) = &mut here {
                m.retain(|(k, _)| k != draw_key::DRAWER);
            }
            chains.retain(|(k, _)| *k != chain.to_string());
            chains.push((chain.to_string(), here));
            chains.sort_by(|a, b| a.0.cmp(&b.0));
            if held == Value::Null { Draws::default().face() } else { held.clone() }
        };
        let mut out = top;
        if let Value::Obj(m) = &mut out {
            m.retain(|(k, _)| k != draw_key::CHAINS);
            if !chains.is_empty() {
                m.push((draw_key::CHAINS.to_string(), Value::Obj(chains)));
                m.sort_by(|a, b| a.0.cmp(&b.0));
            }
        }
        write_json(path, &out)
    }

    fn of(v: &Value) -> Draws {
        use draw_key as k;
        let text = |x: &Value, m: &str| x.get(m).and_then(Value::as_str).map(str::to_string);
        let int = |x: &Value, m: &str| match x.get(m) {
            Some(Value::Int(n)) => Some(*n),
            _ => None,
        };
        let rows = |m: &str| match v.get(m) {
            Some(Value::Arr(a)) => a.iter().filter_map(|c| Some((text(c, k::CASE)?, int(c, k::BLOCK)?))).collect(),
            _ => Vec::new(),
        };
        let (cases, unread) = (rows(k::CASES), rows(k::UNREAD));
        let last = v.get(k::LAST).filter(|l| **l != Value::Null).and_then(|l| Some((text(l, k::CASE)?, int(l, k::BLOCK), text(l, k::TX)?)));
        Draws { scanned: int(v, k::SCANNED), cases, last, said: text(v, k::SAID), drawer: text(v, k::DRAWER).unwrap_or_default(), unread }
    }

    pub fn face(&self) -> Value {
        use draw_key as k;
        let last = self.last.as_ref().map_or(Value::Null, |(c, b, t)| json_obj(vec![(k::BLOCK, b.map_or(Value::Null, Value::Int)), (k::CASE, s(c)), (k::TX, s(t))]));
        json_obj(vec![
            (k::CASES, case_rows(&self.cases)),
            (k::DRAWER, s(&self.drawer)),
            (k::LAST, last),
            (k::SAID, self.said.as_deref().map_or(Value::Null, s)),
            (k::SCANNED, self.scanned.map_or(Value::Null, Value::Int)),
            (k::UNREAD, case_rows(&self.unread)),
        ])
    }

    fn take_pending(&mut self, fresh: Vec<(String, u64)>, scanned_to: Option<u64>) -> Vec<(String, u64)> {
        let mut pending = std::mem::take(&mut self.unread);
        for (case, block) in fresh {
            let known = |rows: &[(String, u64)]| rows.iter().any(|(c, _)| c.eq_ignore_ascii_case(&case));
            if !known(&self.cases) && !known(&pending) {
                pending.push((case, block));
            }
        }
        if scanned_to.is_some() {
            self.scanned = scanned_to;
        }
        pending
    }

    #[cfg(test)]
    fn write(&self, data: &Path, guild: &str) -> Result<(), String> {
        write_json(papers(data, guild).map(|p| p.join(DRAWS_FILE)), &self.face())
    }
}

fn case_rows(rows: &[(String, u64)]) -> Value {
    use draw_key as k;
    Value::Arr(rows.iter().map(|(c, b)| json_obj(vec![(k::BLOCK, Value::Int(*b)), (k::CASE, s(c))])).collect())
}

fn judge_pending<E>(pending: &[(String, u64)], mut code_of: impl FnMut(&str) -> galeed_venue::deployment::Recognised, ours: impl Fn(&str, &str) -> bool, stands: impl Fn(&str, u64) -> Result<bool, E>) -> (Vec<(String, u64)>, Vec<(String, u64)>) {
    use galeed_venue::deployment::Recognised as R;
    let (mut watch, mut unread) = (Vec::new(), Vec::new());
    for (case, block) in pending {
        match code_of(case) {
            R::Yes { code_hash, .. } | R::RedLine { got: code_hash, .. } => {
                if ours(case, &code_hash) {
                    match stands(case, *block) {
                        Ok(true) => watch.push((case.clone(), *block)),
                        Ok(false) => {}
                        Err(_) => unread.push((case.clone(), *block)),
                    }
                }
            }
            R::NoCode { .. } => {}
            R::Unavailable { .. } => unread.push((case.clone(), *block)),
        }
    }
    (watch, unread)
}

pub fn rows_unsaid(rows: &[DrawRow]) -> Vec<(String, String)> {
    rows.iter().filter_map(|r| r.why.clone().filter(|w| !quiet(w)).map(|w| (if r.case.is_empty() { draw_key::CASES.to_string() } else { r.case.clone() }, w))).collect()
}

pub fn draw_waits(rows: &[DrawRow]) -> bool {
    rows.iter().any(|r| r.sent.is_some() || r.why.as_deref() == Some(v4::DRAW_ARMING_BLOCK))
}

fn said_of(rows: &[DrawRow]) -> Option<String> {
    rows.iter().find_map(|r| r.why.clone().filter(|w| !quiet(w)))
}

fn engaged_for(engaged: &[Value], case: &str, code_hash: &str) -> bool {
    engaged.iter().map(Target::of_row).any(|t| match &t.standard {
        Some(h) => h.eq_ignore_ascii_case(code_hash.trim()),
        None => t.at.eq_ignore_ascii_case(case),
    })
}

fn panel_why(failure: Option<&str>) -> String {
    failure.map_or_else(|| v4::DRAW_PANEL_UNKNOWN.to_string(), str::to_string)
}

fn json_obj(mut m: Vec<(&str, Value)>) -> Value {
    m.sort_by(|a, b| a.0.cmp(b.0));
    Value::Obj(m.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

pub const R_DRAWER: &str = "drawer-not-address";
pub const R_DRAWER_NOT_HELD: &str = crate::desk_fault::Name::DrawerNotHeld.as_str();

pub fn draws_landed(data: &Path, guild: &str, shown: Option<Draws>, got: Result<Draws, String>) -> Draws {
    match got {
        Ok(st) => st,
        Err(why) => {
            let mut d = shown.or_else(|| Draws::read(data, guild).ok()).unwrap_or_default();
            d.said = Some(why);
            d
        }
    }
}

pub fn set_drawer(data: &Path, guild: &str, drawer: &str) -> Result<(), String> {
    let _turn = crate::kept::changing();
    let drawer = drawer.trim().to_ascii_lowercase();
    if !drawer.is_empty() && !galeed::hexform::is_hex20(&drawer) {
        return Err(R_DRAWER.to_string());
    }
    let path = papers(data, guild).map(|p| p.join(DRAWS_FILE));
    let mut kept = read_json(path.clone())?.unwrap_or_else(|| Draws::default().face());
    if let Value::Obj(m) = &mut kept {
        m.retain(|(k, _)| k != draw_key::DRAWER);
        m.push((draw_key::DRAWER.to_string(), s(&drawer)));
        m.sort_by(|a, b| a.0.cmp(&b.0));
    }
    write_json(path, &kept)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawRow {
    pub case: String,
    pub why: Option<String>,
    pub sent: Option<galeed_cli::v4::DrawSent>,
}

impl DrawRow {
    pub fn face(&self) -> Value {
        use draw_key as k;
        let sent = self.sent.as_ref();
        json_obj(vec![
            (k::BLOCK, sent.and_then(|x| x.block).map_or(Value::Null, Value::Int)),
            (k::CASE, s(&self.case)),
            (k::FROM, sent.map_or(Value::Null, |x| s(&x.from))),
            (k::TX, sent.map_or(Value::Null, |x| s(&x.tx))),
            (k::WHY, self.why.as_deref().map_or(Value::Null, s)),
        ])
    }
}

pub fn draw_scan_from(scanned: Option<u64>, engaged: &[Value], chain_start: u64) -> u64 {
    scanned.map_or_else(|| engaged.iter().filter_map(row_block).min().unwrap_or(chain_start), |b| b + 1)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Known {
    at: String,
    keys: Vec<String>,
    checked: u64,
    through: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Watch {
    pub known: Option<Known>,
    pub members: Vec<String>,
    pub now: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Beat {
    pub draws: Draws,
    pub rows: Vec<DrawRow>,
    pub known: Option<Known>,
    pub seated: Vec<galeed_venue::read::SeatedAt>,
}

pub const KEYS_EVERY: u64 = 60;

pub const LOOK_BACK: u64 = 64;

pub fn seated_since(wire: &crate::publish::Wire, chain: u64, judges: &[String], through: Option<u64>) -> Result<(u64, Vec<galeed_venue::read::SeatedAt>), String> {
    let (net, eps) = Line::Wire(wire).open(chain)?;
    let (tip, _) = galeed_chain::consensus::head_block(&net.wire, &eps, chain).map_err(|e| crate::publish::reading_failure(&e.reading()))?;
    let start = through.map_or(tip.saturating_sub(LOOK_BACK), |b| b + 1);
    if start > tip {
        return Ok((start - 1, Vec::new()));
    }
    let got = galeed_venue::read::new_cases(&net.wire, &eps, chain, &[], judges, start, tip).map_err(|e| crate::publish::says_of(&e.face()))?;
    Ok((tip, got.value.seated))
}

fn key_stands(net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, known: &Known, tip: u64) -> bool {
    let (Some(last), Some((book, _))) = (known.keys.last(), galeed_cli::chain::book_at(chain)) else { return false };
    v4::current_at(net, eps, chain, &book, last, tip).is_ok_and(|now| now.eq_ignore_ascii_case(last))
}

pub fn draw_now(data: &Path, guild: &str, line: &Line, chain: u64, handed: Option<&galeed::cryptox::Privkey>, from: Option<&str>) -> Result<(Draws, Vec<DrawRow>), String> {
    draw_beat(data, guild, line, chain, handed, from, &Watch::default()).map(|b| (b.draws, b.rows))
}

pub fn draw_beat(data: &Path, guild: &str, line: &Line, chain: u64, handed: Option<&galeed::cryptox::Privkey>, from: Option<&str>, watch: &Watch) -> Result<Beat, String> {
    let mut st = Draws::read_on(data, guild, chain)?;
    let before = st.clone();
    let rows = engagements(data, guild)?;
    let apart = apart(data, guild, chain);
    let engaged: Vec<Value> = engage_rows(&rows).filter(|r| apart.is_none_or(|first| v4::row_chain(r, first) == chain)).cloned().collect();
    if engaged.is_empty() {
        return Ok(Beat { draws: st, ..Beat::default() });
    }
    let (net, eps) = line.open(chain)?;
    let say = |f: Value| crate::publish::says_of(&f);
    let read_said = |e: galeed_venue::read::ReadError| crate::publish::says_of(&e.face());
    let (tip, _) = galeed_chain::consensus::head_block(&net.wire, &eps, chain).map_err(|e| crate::publish::reading_failure(&e.reading()))?;
    let at = roster::on_chain(data, guild, None)?;
    let held = watch.known.as_ref().filter(|k| k.at == at);
    let rested = held.filter(|k| watch.now.saturating_sub(k.checked) < KEYS_EVERY);
    let mut known = match rested.or_else(|| held.filter(|k| key_stands(&net, &eps, chain, k, tip))) {
        Some(k) => Known { checked: if rested.is_some() { k.checked } else { watch.now }, ..k.clone() },
        None => Known { at: at.clone(), keys: v4::chain_record_keys(&net, &eps, chain, &at).map_err(say)?, checked: watch.now, through: draw_scan_from(st.scanned, &engaged, eps.start(chain)).saturating_sub(1) },
    };
    let root = known.keys.first().cloned().unwrap_or_else(|| canon(&at));
    let start = known.through + 1;
    let mut seated = Vec::new();
    let mut fresh = Vec::new();
    if start <= tip {
        let got = galeed_venue::read::new_cases(&net.wire, &eps, chain, &known.keys, &watch.members, start, tip).map_err(read_said)?.value;
        fresh = got.panels.into_iter().map(|f| (f.case, f.block)).collect();
        seated = got.seated;
        known.through = tip;
    }
    let scanned_to = rested.is_none().then_some(known.through);
    let clock = std::cell::OnceCell::new();
    let head_now = || {
        clock
            .get_or_init(|| {
                let (t, head) = galeed_chain::chaintime::head(&net.wire, &eps, chain);
                head.ok_or_else(|| crate::publish::reading_failure(&t.reading))
            })
            .clone()
    };
    let measured = std::cell::OnceCell::new();
    let interval = |head: &galeed_chain::chaintime::Head| *measured.get_or_init(|| galeed_chain::chaintime::interval_after(&net.wire, &eps, chain, head, galeed_cli::chain::slot_secs(chain)).secs);
    let held_now = |s: &galeed_venue::read::DrawStatus| -> Result<Option<&'static str>, String> {
        if !s.pending || s.ended {
            return Ok(v4::draw_held(s, &root, tip, 0, || 0));
        }
        let head = head_now()?;
        Ok(v4::draw_held(s, &root, head.number, head.seconds, || interval(&head)))
    };
    let pending = st.take_pending(fresh, scanned_to);
    if !pending.is_empty() {
        galeed_venue::deployment::codes_ahead(&net.wire, &eps, chain, &pending.iter().map(|(c, _)| c.clone()).collect::<Vec<String>>());
        let (watch, unread) = judge_pending(&pending, |c| galeed_venue::deployment::recognise(&net.wire, &eps, chain, c, ""), |c, code| engaged_for(&engaged, c, code), |c, block| galeed_venue::deployment::case_stands(&net.wire, &eps, chain, c, block));
        st.cases.extend(watch);
        st.unread = unread;
    }
    let drawer = from.map(str::to_string).unwrap_or_else(|| st.drawer.clone());
    let mut out = Vec::new();
    let mut keep = Vec::new();
    let mut at_hand: Option<(Vec<v4::PanelArrays>, Option<String>)> = None;
    let mut candidates: Option<Result<Vec<galeed::cryptox::Privkey>, String>> = None;
    if st.cases.len() > 1 {
        galeed_venue::read::statuses_together(&net.wire, &eps, chain, &st.cases.iter().map(|(c, _)| c.clone()).collect::<Vec<String>>());
    }
    for (case, block) in st.cases.clone() {
        let held = |why: String| DrawRow { case: case.clone(), why: Some(why), sent: None };
        let s = match galeed_venue::read::draw_status(&net.wire, &eps, chain, &case, &crate::standards::draw_forms()) {
            Ok(x) => x.value,
            Err(e) => {
                keep.push((case.clone(), block));
                out.push(held(read_said(e)));
                continue;
            }
        };
        if s.ended {
            continue;
        }
        keep.push((case.clone(), block));
        match held_now(&s) {
            Ok(None) => {}
            Ok(Some(why)) => {
                out.push(held(why.to_string()));
                continue;
            }
            Err(why) => {
                out.push(held(why));
                continue;
            }
        }
        let (panels, book_failed) = at_hand.get_or_insert_with(|| panels_at_hand(&net, &eps, chain, &engaged, &root));
        let Some((members, words)) = v4::frozen_arrays(panels, &s.panel_hash) else {
            out.push(held(panel_why(book_failed.as_deref())));
            continue;
        };
        match galeed_venue::read::draw_status(&net.wire, &eps, chain, &case, &crate::standards::draw_forms()) {
            Ok(again) => match held_now(&again.value) {
                Ok(None) => {}
                Ok(Some(why)) => {
                    out.push(held(why.to_string()));
                    continue;
                }
                Err(why) => {
                    out.push(held(why));
                    continue;
                }
            },
            Err(e) => {
                out.push(held(read_said(e)));
                continue;
            }
        }
        let route = if s.router.trim_start_matches("0x").bytes().all(|b| b == b'0') {
            None
        } else {
            match galeed_venue::read::route_gas(&net.wire, &eps, chain, &case) {
                Ok(g) => Some(g.value),
                Err(e) => {
                    out.push(held(read_said(e)));
                    continue;
                }
            }
        };
        let Some(to) = galeed::hexform::decode(&case).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok()) else { continue };
        let keys_here = match candidates.get_or_insert_with(|| drawers(data, &net, &eps, chain, &root, handed, &drawer)) {
            Ok(k) => k,
            Err(why) => {
                out.push(held(why.clone()));
                continue;
            }
        };
        match v4::draw_send(&net, &eps, chain, keys_here, &to, &galeed_venue::abi::call_redraw(&members, &words), route) {
            Ok(sent) => {
                st.last = Some((case.clone(), sent.block, sent.tx.clone()));
                out.push(DrawRow { case: case.clone(), why: None, sent: Some(sent) });
            }
            Err(face) => out.push(held(face.get(galeed_cli::names::K_TOKEN).and_then(Value::as_str).map(str::to_string).or_else(|| galeed_cli::codes::said_by(&face)).unwrap_or_else(|| say(face)))),
        }
    }
    st.cases = keep;
    st.said = said_of(&out);
    if st != before {
        st.write_on(data, guild, chain)?;
    }
    Ok(Beat { draws: st, rows: out, known: Some(known), seated })
}

fn quiet(why: &str) -> bool {
    [v4::DRAW_NOT_ARMED, v4::DRAW_ARMING_BLOCK, v4::DRAW_OTHER_ROOT].contains(&why)
}

fn panels_at_hand(net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, engaged: &[Value], root: &str) -> (Vec<v4::PanelArrays>, Option<String>) {
    let mut failure = None;
    let mut out: Vec<v4::PanelArrays> = engaged.iter().filter_map(row_arrays).collect();
    let mut asked: Vec<(String, String)> = Vec::new();
    let ahead: Vec<(String, [u8; 32])> = engaged.iter().filter_map(|r| Some((r.get(n::K_BOOK).and_then(Value::as_str)?.to_string(), hex32(r.get(n::K_TERMS_HASH).and_then(Value::as_str)?)?))).collect();
    galeed_venue::read::engaged_ahead(&net.wire, eps, chain, root, &ahead.iter().map(|(b, t)| (b.as_str(), *t)).collect::<Vec<_>>(), eps.start(chain));
    for r in engaged {
        let (Some(book), Some(terms)) = (r.get(n::K_BOOK).and_then(Value::as_str), r.get(n::K_TERMS_HASH).and_then(Value::as_str)) else { continue };
        let key = (book.to_ascii_lowercase(), terms.to_ascii_lowercase());
        if asked.contains(&key) {
            continue;
        }
        asked.push(key);
        let Some(t) = hex32(terms) else { continue };
        match galeed_venue::read::engaged(&net.wire, eps, chain, book, root, &t, eps.start(chain)) {
            Ok(got) => out.extend(got.value.into_iter().map(|e| (e.members, e.words))),
            Err(e) => failure = Some(crate::publish::says_of(&e.face())),
        }
    }
    (out, failure)
}

fn drawers(data: &Path, net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, root: &str, handed: Option<&galeed::cryptox::Privkey>, chosen: &str) -> Result<Vec<galeed::cryptox::Privkey>, String> {
    let held = crate::publish::seat_key(data);
    let key_for = |a: &str| match handed {
        Some(h) if galeed::hexform::encode(&h.address()).eq_ignore_ascii_case(a) => galeed::cryptox::Privkey::from_bytes(h.bytes()),
        _ => held(&a.to_ascii_lowercase()),
    };
    if !chosen.is_empty() {
        return key_for(chosen).map(|k| vec![k]).ok_or_else(|| R_DRAWER_NOT_HELD.to_string());
    }
    let mut order: Vec<String> = vec![v4::current_of(net, eps, chain, root).map_err(|f| crate::publish::says_of(&f))?];
    let vault = galeed_cli::vault_own::port().identities();
    order.extend(vault.as_ref().ok().into_iter().flatten().map(|i| i.address.clone()));
    if let Some(h) = handed {
        order.push(galeed::hexform::encode(&h.address()));
    }
    let mut out: Vec<galeed::cryptox::Privkey> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for a in order {
        let a = a.to_ascii_lowercase();
        if seen.contains(&a) {
            continue;
        }
        seen.push(a.clone());
        if let Some(k) = key_for(&a) {
            out.push(k);
        }
    }
    match (out.is_empty(), vault) {
        (true, Err(face)) => Err(crate::publish::says_of(&face)),
        _ => Ok(out),
    }
}

#[cfg(test)]
mod standards_tests {
    use super::*;

    #[test]
    fn a_draw_waits_on_the_next_block_after_it_is_armed_or_sent_and_on_nothing_else() {
        let row = |why: Option<&str>| DrawRow { case: "0xaa".into(), why: why.map(str::to_string), sent: None };
        assert!(draw_waits(&[row(Some(v4::DRAW_NOT_ARMED)), row(Some(v4::DRAW_ARMING_BLOCK))]));
        let sent = galeed_cli::v4::DrawSent { from: "0xbb".into(), tx: "0xcc".into(), block: Some(9) };
        assert!(draw_waits(&[DrawRow { case: "0xaa".into(), why: None, sent: Some(sent) }]), "victim: a case of several seats, each next one drawn a beat late");
        for why in [v4::DRAW_NOT_ARMED, v4::DRAW_OTHER_ROOT, v4::DRAW_PAST_DEADLINE, v4::DRAW_PANEL_UNKNOWN, v4::DRAW_NO_FUNDS] {
            assert!(!draw_waits(&[row(Some(why))]), "{why}: no block brings this one on");
        }
        assert!(!draw_waits(&[]));
    }

    fn covenant(venues: Vec<ro::Venue>, quotes: Value) -> ro::Covenant {
        ro::Covenant { guild: "0x".to_string() + &"aa".repeat(20), chain_id: 7, issued: 1, version: 1, text_md: "约法".into(), sha256: String::new(), venues: Some(venues), quotes: Some(quotes), unknown_fields: Vec::new(), raw: Value::Obj(Vec::new()) }
    }

    #[test]
    fn a_panel_books_standards_are_read_from_the_guilds_covenant() {
        let d = std::env::temp_dir().join(format!("panel-standards-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let (h1, h2, h3) = ("0x".to_string() + &"11".repeat(32), "0x".to_string() + &"22".repeat(32), "0x".to_string() + &"33".repeat(32));
        let token = "0x".to_string() + &"cc".repeat(20);
        let quotes = Value::Obj(vec![
            (format!("7:{h1}:{token}"), Value::Str("0x01".into())),
            (format!("7:{h1}"), Value::Str("0x02".into())),
            (format!("8:{h3}"), Value::Str("0x03".into())),
            (format!("7:{token}"), Value::Str("0x04".into())),
            ("7:nothex".to_string(), Value::Str("0x05".into())),
        ]);
        let zero = ro::Venue { chain_id: 7, contract: "0x".to_string() + &"00".repeat(20), code_hash: h2.clone() };
        let named = ro::Venue { chain_id: 7, contract: token.clone(), code_hash: h3.clone() };
        let c = covenant(vec![zero, named], quotes);
        let got: Vec<String> = standard_items(&d, "0xbb", &roster::Draft::of(&Value::Obj(Vec::new())), Some(&c), 7).iter().map(|(_, it)| str_of(it, n::S_CODE_HASH).to_string()).collect();
        assert_eq!(got, vec![h2.clone(), h1.clone()], "合约为零的场所与码哈希报价键,各一次;别链、地址键、坏键不算");
        assert!(standard_items(&d, "0xbb", &roster::Draft::of(&Value::Obj(Vec::new())), None, 7).is_empty(), "没读到约法即无");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_current_covenant_is_the_newest_any_history_carries() {
        let guild = format!("0x{}", "ab".repeat(20));
        let doc = |v: u64| format!("{{\"chainId\":7,\"guild\":\"{guild}\",\"issued\":{v},\"kind\":\"galeed.guildamanah/1\",\"quotes\":{{}},\"text_md\":\"第{v}版\",\"version\":{v}}}");
        let mut before = ro::Logs::default();
        before.publications.push(ro::Publication::of(&guild, 5, 0, doc(1).as_bytes()));
        let mut after = before.clone();
        after.publications.push(ro::Publication::of(&guild, 9, 0, doc(2).as_bytes()));
        for order in [[Some(&before), Some(&after)], [Some(&after), Some(&before)]] {
            match covenant_now(&order, 7, &guild) {
                CovenantNow::Read(c) => assert_eq!(c.version, 2, "最新那一版"),
                other => panic!("{other:?}"),
            }
        }
        assert!(matches!(covenant_now(&[None, None], 7, &guild), CovenantNow::Unread));
    }

    #[test]
    fn a_book_form_without_its_standard_is_not_whole() {
        let mut f = EngageForm { book: true, panel_book: "0x".to_string() + &"dd".repeat(20), ..EngageForm::default() };
        assert!(!form_whole(&f), "未选标准项");
        f.standard_code_hash = "0x".to_string() + &"11".repeat(32);
        assert!(form_whole(&f));
        f.panel_book.clear();
        assert!(!form_whole(&f), "未填面板簿");
        assert!(form_whole(&EngageForm::default()), "场所形不问这两格");
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CovenantNow {
    Read(ro::Covenant),
    NonePublished,
    Unread,
}

impl CovenantNow {
    pub fn covenant(&self) -> Option<&ro::Covenant> {
        match self {
            CovenantNow::Read(c) => Some(c),
            _ => None,
        }
    }
}

pub fn covenant_now(histories: &[Option<&ro::Logs>], chain: u64, guild: &str) -> CovenantNow {
    let read: Vec<&ro::Logs> = histories.iter().flatten().copied().collect();
    let at = roster::written_address(guild);
    let newest = read
        .iter()
        .filter_map(|l| match ro::covenant_of(l, chain, &at) {
            ro::CovenantReading::Covenant(f) => Some((f.block_number, f.covenant)),
            _ => None,
        })
        .fold(None::<(u64, ro::Covenant)>, |best, (b, c)| match best {
            Some((was, _)) if was >= b => best,
            _ => Some((b, c)),
        });
    match newest {
        Some((_, c)) => CovenantNow::Read(c),
        None if read.is_empty() => CovenantNow::Unread,
        None => CovenantNow::NonePublished,
    }
}

#[cfg(test)]
mod by_chain_tests {
    use super::*;

    fn row(target: &str, chain: Option<u64>, expires: u64) -> Value {
        let mut m = vec![(n::K_KIND, s(n::ENGAGEMENT_ENGAGE)), (n::K_VENUE, s(target)), (n::R_EXPIRES, Value::Int(expires))];
        if let Some(c) = chain {
            m.push((n::K_CHAIN, Value::Int(c)));
        }
        json_obj(m)
    }

    fn at(venue: &str) -> Target {
        Target { at: venue.to_string(), standard: None }
    }

    #[test]
    fn one_book_engaged_for_two_standards_is_two_engagements_each_with_its_own_expiry() {
        let (book, earlier, new) = ("0xb0", format!("0x{}", "9f".repeat(32)), format!("0x{}", "23".repeat(32)));
        let on = |terms: Option<&str>, expires: u64| {
            let mut m = vec![(n::K_KIND, s(n::ENGAGEMENT_ENGAGE)), (n::K_BOOK, s(book)), (n::R_EXPIRES, Value::Int(expires))];
            m.extend(terms.map(|h| (n::K_TERMS_HASH, s(h))));
            json_obj(m)
        };
        let (was, now) = (Target::on_book(book, &earlier), Target::on_book(book, &new));
        let rows = vec![on(Some(&earlier), 50)];
        assert_eq!((in_force(&rows, &was, 10), in_force(&rows, &now, 10)), (true, false), "victim: a guild told it is engaged where no buyer can choose it");
        let rows = vec![on(Some(&earlier), 50), on(Some(&new), 20), on(Some(&earlier.to_ascii_uppercase().replace("0X", "0x")), 60)];
        assert_eq!((in_force(&rows, &was, 30), in_force(&rows, &now, 30)), (true, false), "each ends on its own day");
        assert_eq!(engaged_targets(&rows).iter().map(|(t, r)| (t.clone(), r.get(key::EXPIRES).cloned())).collect::<Vec<_>>(), [(was.clone(), Some(Value::Int(60))), (now.clone(), Some(Value::Int(20)))]);
        assert_eq!(latest_row(&rows, &now).and_then(|r| r.get(n::R_EXPIRES).cloned()), Some(Value::Int(20)));
        assert_eq!(pointer_counts(&rows, 3), (2, 3));
        assert_eq!(dispatched_targets(&rows).iter().map(|r| (str_of(r, key::TARGET).to_string(), str_of(r, n::K_CODE_HASH).to_string())).collect::<Vec<_>>(), [(book.to_string(), earlier.clone()), (book.to_string(), new.clone())]);
        assert_eq!((Target::named(&rows, &now.key()), Target::named(&rows, book), Target::named(&rows, "0xb1")), (Some(now.clone()), Some(was.clone()), None), "a note that names the book alone is of the standard engaged on it first");
        let form = EngageForm { book: true, panel_book: book.to_ascii_uppercase().replace("0X", "0x"), standard_code_hash: new.clone(), ..EngageForm::default() };
        assert_eq!(Target::of_form(&form), now, "what is pressed is what the row says");
        let digest = format!("0x{}", "5a".repeat(32));
        for terms in [Some(digest.as_str()), None] {
            let rows = vec![on(terms, 50)];
            assert_eq!((in_force(&rows, &was, 10), in_force(&rows, &now, 10), engaged_targets(&rows).len()), (false, false, 1), "a row of no known standard stands for itself and hides neither");
        }
    }

    #[test]
    fn an_engagement_row_is_held_by_chain_and_one_without_a_chain_reads_as_the_first() {
        let rows = vec![row("0xaa", None, 5), row("0xaa", Some(10), 7), row("0xbb", Some(1), 9)];
        assert_eq!(row_chain(&rows[0], 1), 1, "an old row is the first chain's");
        assert_eq!(engaged_chains(&rows, 1), vec![1, 10]);
        assert_eq!(latest_on(&rows, &at("0xaa"), 1, 1).and_then(|r| r.get(n::R_EXPIRES).cloned()), Some(Value::Int(5)), "the first chain's row, not the newer one on 10");
        assert_eq!(latest_on(&rows, &at("0xaa"), 10, 1).and_then(|r| r.get(n::R_EXPIRES).cloned()), Some(Value::Int(7)));
        assert!(latest_on(&rows, &at("0xbb"), 10, 1).is_none(), "no engagement on 10 for that target");
    }

    #[test]
    fn a_draw_that_waits_is_due_on_each_chain_by_that_chains_own_block_time_and_none_waiting_by_the_steady_beat() {
        let every = |c: u64| crate::background::draw_every(c, None, 1, true);
        assert_eq!(every(1), galeed_cli::chain::slot_secs(1));
        assert_eq!(every(10), 2, "OP Mainnet's row");
        assert_eq!(every(8_453), 2, "Base's blocks take a fifth of a second; victim: a guild there whose desk asks its nodes without a pause");
        let kept = Some(galeed_chain::chaintime::Interval { secs: 5, fallback: false });
        assert_eq!(crate::background::draw_every(424242, kept, 1, true), 5, "a custom chain by the interval read on it");
        assert_eq!(crate::background::draw_every(424242, Some(galeed_chain::chaintime::Interval { secs: 5, fallback: true }), 1, true), galeed_cli::chain::slot_secs(1), "a guessed interval falls to the first chain's row");
        assert_eq!([1, 10, 8_453].map(|c| crate::background::draw_every(c, None, 1, false)), [12; 3], "victim: every other window on the machine, throttled by the public nodes with a guild's that nobody waits on");
        let slow = Some(galeed_chain::chaintime::Interval { secs: 30, fallback: false });
        assert_eq!(crate::background::draw_every(424242, slow, 1, false), 30, "never faster than the chain's own blocks");
        let last = vec![(1, 100), (10, 100)];
        assert_eq!(crate::background::draws_due(&[1, 10], &last, 103, every), vec![10], "three seconds on: OP is due, mainnet not");
        assert_eq!(crate::background::draws_due(&[1, 10, 11], &last, 101, every), vec![11], "a chain never drawn is due");
    }
}

#[cfg(test)]
mod t15_tests {
    #[test]
    fn a_guild_on_two_chains_reads_its_members_by_its_chain_set_on_either_chain() {
        let (_turn, d, _me) = crate::desk_port::bench::vault(&[0x5bu8; 16], "judge");
        let mut sh = crate::shell::Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
        crate::action::start(&mut sh);
        let (first, added) = (galeed_cli::chain::ROWS[0].id, 424_252u64);
        let registry = crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address");
        sh.commit_settings(|s| s.put_write(first, registry, 0, vec!["http://127.0.0.1:9/".to_string()])).expect("the first chain");
        let account = crate::account::root_of(&d, &_me);
        assert_eq!(super::guild_chains(&d, &account, first), vec![first], "only the first chain: as before");
        let home = crate::home::Home::bare(sh.home.as_ref().expect("a home").root().to_path_buf());
        crate::settings::Settings::amend(&home, |s| s.put_chain(galeed_seal::ground::Chain { nodes: vec!["http://127.0.0.1:8/".to_string()], ..galeed_seal::ground::Chain::new(added, galeed_seal::ground::Standing::Earlier, registry.0, 0) })).expect("the added chain");
        assert_eq!(super::guild_chains(&d, &account, added), vec![first, added]);
        assert_eq!(super::guild_chains(&d, &account, first), vec![first, added]);
        assert_eq!(super::guild_chains(&d, &account, 42), vec![42], "a chain outside the set stands alone");
        let guild = "0x00000000000000000000000000000000000000b2";
        let logs = galeed_roster::Logs::default();
        let on_added = galeed_cli::v4::guild_pointer_test(super::guild_chains(&d, &account, added), &logs, guild);
        assert!(on_added(&galeed_roster::pointer_string(first, guild)), "a judge who joined by the first chain's pointer is the guild's on the added chain");
        assert!(!on_added(&galeed_roster::pointer_string(42, guild)));
    }
}

#[cfg(test)]
mod draw_from_tests {
    use super::*;

    #[test]
    fn the_first_draw_scans_from_the_block_the_engagement_landed_in() {
        let receipt = galeed::json::read_open(br#"{"blockNumber":"0x6b4a2c","status":"0x1"}"#).expect("a receipt as a node gives it");
        let row = |block: Value| Value::Obj(vec![(n::K_BLOCK.to_string(), block), (n::K_KIND.to_string(), Value::Str(n::ENGAGEMENT_ENGAGE.into()))]);
        let landed = row(v4::landed_block(Some(&receipt)));
        let later = row(Value::Str("0x6b5000".into()));
        let unsent = row(v4::landed_block(None));
        const CHAIN_START: u64 = 5;
        assert_eq!(draw_scan_from(None, &[later.clone(), landed.clone(), unsent.clone()], CHAIN_START), 0x6b4a2c, "victim: a guild whose first draw asks the chain from its start, which a log index refuses past its span and a public node never answers");
        assert_eq!(draw_scan_from(None, &[unsent], CHAIN_START), CHAIN_START, "no block on any row: the chain's start");
        assert_eq!(draw_scan_from(Some(0x6b6000), &[landed], CHAIN_START), 0x6b6001, "after a scan: the block after it");
        let kept = galeed::json::read_open(br#"{"block":"0x12","kind":"engage"}"#).expect("a row as homes hold it");
        assert_eq!(draw_scan_from(None, &[kept], CHAIN_START), 0x12, "a row already on disk");
    }
}

#[cfg(test)]
mod chains_tests {
    use super::*;

    #[test]
    fn a_network_the_engagement_did_not_reach_is_named_and_one_without_the_venue_is_not() {
        let row = |c: u64, state: &str, why: Option<&str>| chain_row(c, state, why);
        let face = json_obj(vec![(n::K_CHAINS, Value::Arr(vec![row(1, "landed", None), row(10, "owed", Some("chain-read")), row(8453, "absent", Some(R_NO_TARGET)), row(42161, "absent", Some("chain-read"))]))]);
        assert_eq!(not_engaged_on(&face), vec![10, 42161], "victim: a guild told it engaged everywhere");
        assert!(not_engaged_on(&json_obj(vec![])).is_empty());
    }
}
