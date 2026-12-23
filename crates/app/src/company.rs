use galeed::json::{self, Value};
use galeed_cli::names as n;
use galeed_cli::v4::company as vc;
use std::path::{Path, PathBuf};

pub const SECTION: &str = "companyMode";

pub mod key {
    pub const ON: &str = "on";
    pub const COMPANY: &str = "company";
    pub const TIME_CHECK: &str = "timeCheck";
    pub const LEDGER: &str = "ledger";
    pub const PAST: &str = "companyPast";
    pub const ROWS: &str = "rows";
    pub const HASH: &str = "proposalHash";
    pub const DIGEST: &str = "digest";
    pub const CHAIN: &str = "chain";
    pub const TAGS: &str = "tags";
    pub const NOTE: &str = "note";
    pub const AT: &str = "at";
    pub const ROUTE: &str = "route";
    pub const TX: &str = "txHash";
    pub const FROM: &str = "fromBlock";
    pub const STATE: &str = "state";
    pub const ID: &str = "id";
    pub const DEADLINE: &str = "deadline";
    pub const EXPIRY: &str = "expiry";
    pub const EXECUTABLE: &str = "executable";
    pub const SOURCING: &str = "sourcing";
    pub const RECONCILED: &str = "reconciled";
    pub const READ_AT: &str = "readAt";
    pub const PARTS: &str = "parts";
    pub const TO: &str = "to";
    pub const DATA: &str = "data";
    pub const TARGET: &str = "target";
    pub const ORIGINALS: &str = "originals";
    pub const KIND: &str = "kind";
    pub const NAME: &str = "name";
    pub const BYTES: &str = "bytes";
    pub const TAG: &str = "tag";
    pub const ITEMS: &str = "items";
    pub const WHAT: &str = "what";
    pub const FILE_BYTES: &str = "fileBytes";
    pub const DIR: &str = "dir";
    pub const SHORT: &str = "short";
    pub const AFTER: &str = "afterSend";
}

pub const DIR: &str = "company";
pub const BOOK_FILE: &str = "proposals.json";
pub const DRAFT_FILE: &str = "draft.json";

pub const FACTORY: (bool, bool) = (false, true);

pub const R_ADDRESS: &str = "company-address";
pub const R_SAVE: &str = "company-unsaved";
pub const R_UNKNOWN: &str = "company-proposal-unknown";
pub const R_NOT_EXECUTABLE: &str = "company-not-executable";
pub const R_BOOK: &str = "company-book-unwritable";
pub const R_NOT_CURRENT: &str = "company-not-current";
pub const R_AFTER_SEND: &str = "company-after-send";
pub const R_SETTINGS_UNREAD: &str = crate::endpoints::R_SETTINGS_UNREAD;
pub const REFUSALS: [&str; 8] = [R_ADDRESS, R_SAVE, R_UNKNOWN, R_NOT_EXECUTABLE, R_BOOK, R_AFTER_SEND, R_NOT_CURRENT, R_SETTINGS_UNREAD];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setting {
    pub on: bool,
    pub company: String,
    pub time_check: bool,
    pub ledger: String,
    pub past: Vec<String>,
}

impl Setting {
    pub fn factory() -> Setting {
        Setting { on: FACTORY.0, company: String::new(), time_check: FACTORY.1, ledger: String::new(), past: Vec::new() }
    }

    fn face(&self) -> Value {
        Value::Obj(vec![
            (key::COMPANY.to_string(), Value::Str(self.company.clone())),
            (key::PAST.to_string(), Value::Arr(self.past.iter().map(|a| Value::Str(a.clone())).collect())),
            (key::LEDGER.to_string(), Value::Str(self.ledger.clone())),
            (key::ON.to_string(), Value::Bool(self.on)),
            (key::TIME_CHECK.to_string(), Value::Bool(self.time_check)),
        ])
    }
}

fn canon(a: &str) -> String {
    crate::amanah::canon_addr(a)
}

pub fn setting_read(data: &Path, account: &str) -> Result<Setting, String> {
    setting_or_refuse(data, account)
}


fn setting_or_refuse(data: &Path, account: &str) -> Result<Setting, String> {
    match galeed_store::identity::read_settings(data, account) {
        Ok(v) => Ok(v.get(SECTION).map_or_else(Setting::factory, section)),
        Err(_) => {
            let placed = !matches!(galeed_store::local::seat_dir(data, &canon(account)), Some(None));
            let there = galeed_store::places::settings_path(data, account).is_some_and(|p| galeed_store::local::exists(&p));
            if placed && !there {
                Ok(Setting::factory())
            } else {
                Err(R_SETTINGS_UNREAD.to_string())
            }
        }
    }
}

pub fn setting(data: &Path, account: &str) -> Setting {
    setting_read(data, account).unwrap_or_else(|_| Setting::factory())
}

fn section(v: &Value) -> Setting {
    let f = Setting::factory();
    Setting {
        on: v.get(key::ON).map_or(f.on, |x| *x == Value::Bool(true)),
        company: v.get(key::COMPANY).and_then(Value::as_str).map(canon).unwrap_or_default(),
        time_check: v.get(key::TIME_CHECK).map_or(f.time_check, |x| *x == Value::Bool(true)),
        ledger: v.get(key::LEDGER).and_then(Value::as_str).map(canon).unwrap_or_default(),
        past: match v.get(key::PAST) {
            Some(Value::Arr(a)) => a.iter().filter_map(Value::as_str).map(canon).collect(),
            _ => Vec::new(),
        },
    }
}

pub fn mode_read(data: &Path, account: &str) -> Result<Option<Setting>, String> {
    setting_read(data, account).map(|s| (s.on && galeed::hexform::is_hex20(&s.company)).then_some(s))
}

pub fn mode(data: &Path, account: &str) -> Option<Setting> {
    mode_read(data, account).ok().flatten()
}

pub fn acting_read(data: &Path, account: &str) -> Result<String, String> {
    Ok(mode_read(data, account)?.map_or_else(|| canon(account), |s| s.company))
}

pub fn acting(data: &Path, account: &str) -> String {
    mode(data, account).map_or_else(|| canon(account), |s| s.company)
}

pub fn payout_read(data: &Path, account: &str) -> Result<String, String> {
    Ok(mode_read(data, account)?.filter(|s| galeed::hexform::is_hex20(&s.ledger)).map_or_else(|| canon(account), |s| s.ledger))
}

pub fn payout(data: &Path, account: &str) -> String {
    payout_read(data, account).unwrap_or_else(|_| canon(account))
}

fn write_section(data: &Path, account: &str, v: Value) -> Result<(), String> {
    let _turn = crate::kept::changing();
    let current = galeed_store::identity::read_settings(data, account).map_err(|e| e.kind().to_string())?;
    let Value::Obj(mut members) = current else { return Err(galeed_store::places::SETTINGS.to_string()) };
    members.retain(|(k, _)| k != SECTION);
    members.push((SECTION.to_string(), v));
    members.sort_by(|a, b| a.0.cmp(&b.0));
    let at = galeed_store::places::settings_path(data, account).ok_or_else(|| R_SAVE.to_string())?;
    galeed_store::local::write(&at, &json::canonical(&Value::Obj(members)).map_err(|t| t.name().to_string())?).map_err(|e| e.to_string())
}

pub fn save(data: &Path, account: &str, on: bool, company: &str, time_check: bool, line: &crate::publish::Line, chain: u64) -> Result<Value, Value> {
    let company = canon(company);
    let mut ledger = None;
    if on {
        if !galeed::hexform::is_hex20(&company) {
            return Err(galeed::answer::refused(R_ADDRESS, vec![]));
        }
        let (net, eps) = line.open(chain).map_err(|e| galeed::answer::refused(&e, vec![]))?;
        vc::opened(&net, &eps, chain, &company)?;
        ledger = Some(vc::views_of(&net, &eps, chain, &company, &[0u8; 20])?.ledger);
    }
    let _turn = crate::kept::changing();
    let before = setting(data, account);
    let mut past = before.past.clone();
    if before.on && galeed::hexform::is_hex20(&before.company) && (!on || before.company != company) && !past.contains(&before.company) {
        past.push(before.company.clone());
    }
    let next = Setting { on, company, time_check, ledger: ledger.unwrap_or(before.ledger), past };
    write_section(data, account, next.face()).map_err(|e| galeed::answer::refused(R_SAVE, vec![(n::K_WHAT, Value::Str(e))]))?;
    crate::desk_trace::mark(galeed::marks::Feature::H2);
    Ok(Value::Obj(vec![(n::K_OK.to_string(), Value::Bool(true)), (SECTION.to_string(), next.face())]))
}

fn dir(data: &Path, account: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, &canon(account)).map(|p| p.join(DIR))
}

pub fn files_dir(data: &Path) -> PathBuf {
    crate::actions::export_dir(data, None)
}

fn read(path: Option<PathBuf>) -> Result<Option<Value>, String> {
    crate::kept::load(path.as_deref())
}

fn rewrite(path: Option<PathBuf>, v: &Value) -> Result<(), String> {
    let p = path.ok_or_else(|| R_BOOK.to_string())?;
    if let Some(parent) = p.parent() {
        galeed_store::local::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    crate::kept::rewrite(&crate::kept::changing(), &p, v)
}

fn part_face(p: &vc::Part) -> Value {
    let s = |x: &str| Value::Str(x.to_string());
    Value::Obj(vec![
        (key::DATA.to_string(), s(&galeed::hexform::encode(&p.data))),
        (key::ITEMS.to_string(), Value::Arr(p.items.iter().map(|i| Value::Obj(vec![(key::EXPIRY.to_string(), Value::Int(i.expiry)), (key::WHAT.to_string(), s(i.what))])).collect())),
        (key::NOTE.to_string(), s(&p.note)),
        (
            key::ORIGINALS.to_string(),
            Value::Arr(p.originals.iter().map(|o| Value::Obj(vec![(key::BYTES.to_string(), s(&galeed::hexform::encode(&o.bytes))), (key::KIND.to_string(), s(&o.kind)), (key::NAME.to_string(), s(&o.name))])).collect()),
        ),
        (key::TAG.to_string(), s(p.tag)),
        (key::TARGET.to_string(), s(target_word(p.target))),
        (key::TO.to_string(), s(&galeed::hexform::encode(&p.to))),
    ])
}

fn target_word(t: vc::Target) -> &'static str {
    match t {
        vc::Target::Book => vc::TAG_ENGAGE,
        vc::Target::Registry => vc::TAG_ROSTER,
        vc::Target::SuccessionBook => vc::Target::SuccessionBook.name(),
    }
}

const TAGS: [&str; 4] = [vc::TAG_ROSTER, vc::TAG_STATUS, vc::TAG_SUCCESSION, vc::TAG_ENGAGE];
const ITEMS: [&str; 1] = [vc::ITEM_ENGAGE];

fn part_of(v: &Value) -> Option<vc::Part> {
    let str_at = |k: &str| v.get(k).and_then(Value::as_str);
    let hex = |x: &str| galeed::hexform::decode_digits(x.trim_start_matches("0x").as_bytes());
    let tag = TAGS.into_iter().find(|t| Some(*t) == str_at(key::TAG))?;
    let items = match v.get(key::ITEMS) {
        Some(Value::Arr(a)) => a
            .iter()
            .map(|i| {
                let what = ITEMS.into_iter().find(|w| Some(*w) == i.get(key::WHAT).and_then(Value::as_str))?;
                match i.get(key::EXPIRY) {
                    Some(Value::Int(e)) => Some(galeed_anchor::company::Item { what, expiry: *e }),
                    _ => None,
                }
            })
            .collect::<Option<Vec<_>>>()?,
        _ => return None,
    };
    let originals = match v.get(key::ORIGINALS) {
        Some(Value::Arr(a)) => a
            .iter()
            .map(|o| Some(galeed_anchor::proposal::Original { kind: o.get(key::KIND)?.as_str()?.to_string(), name: o.get(key::NAME)?.as_str()?.to_string(), bytes: hex(o.get(key::BYTES)?.as_str()?)? }))
            .collect::<Option<Vec<_>>>()?,
        _ => return None,
    };
    Some(vc::Part {
        to: hex(str_at(key::TO)?)?.try_into().ok()?,
        data: hex(str_at(key::DATA)?)?,
        target: [vc::Target::Registry, vc::Target::Book, vc::Target::SuccessionBook].into_iter().find(|t| Some(target_word(*t)) == str_at(key::TARGET))?,
        originals,
        tag,
        note: str_at(key::NOTE)?.to_string(),
        items,
    })
}

pub fn draft(data: &Path, account: &str) -> Result<Vec<vc::Part>, String> {
    let v = read(dir(data, account).map(|d| d.join(DRAFT_FILE)))?;
    match v.as_ref().and_then(|v| v.get(key::PARTS)) {
        None => Ok(Vec::new()),
        Some(Value::Arr(a)) => a.iter().map(part_of).collect::<Option<Vec<_>>>().ok_or_else(|| R_BOOK.to_string()),
        Some(_) => Err(R_BOOK.to_string()),
    }
}

fn write_draft(data: &Path, account: &str, parts: &[vc::Part]) -> Result<(), String> {
    rewrite(dir(data, account).map(|d| d.join(DRAFT_FILE)), &Value::Obj(vec![(key::PARTS.to_string(), Value::Arr(parts.iter().map(part_face).collect()))]))
}

pub fn draft_add(data: &Path, account: &str, part: vc::Part) -> Result<usize, String> {
    let _turn = crate::kept::changing();
    let mut parts = draft(data, account)?;
    parts.push(part);
    write_draft(data, account, &parts)?;
    crate::desk_trace::mark(galeed::marks::Feature::G2);
    Ok(parts.len())
}

fn draft_sent(data: &Path, account: &str, sent: &[vc::Part]) -> Result<(), String> {
    let _turn = crate::kept::changing();
    let mut left = draft(data, account)?;
    for part in sent.iter().map(part_face) {
        if let Some(i) = left.iter().position(|p| part_face(p) == part) {
            left.remove(i);
        }
    }
    write_draft(data, account, &left)
}

pub fn draft_clear(data: &Path, account: &str) -> Result<(), String> {
    write_draft(data, account, &[])
}

pub fn with_draft(logs: &galeed_roster::Logs, company: &str, parts: &[vc::Part]) -> galeed_roster::Logs {
    let mut out = logs.clone();
    let top = logs.publications.iter().map(|p| p.block_number).max().unwrap_or(0);
    for (i, p) in parts.iter().enumerate() {
        let Some(doc) = p.originals.iter().find(|o| o.kind == galeed_roster::KIND_ROSTER) else { continue };
        out.publications.push(galeed_roster::Publication::of(&canon(company), top + 1, i as u64, &doc.bytes));
    }
    out
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ask {
    #[default]
    Export,
    ExportAnyway,
    Draft,
}

#[allow(clippy::too_many_arguments)]
pub fn export(data: &Path, account: &str, s: &Setting, key: Option<&galeed::cryptox::Privkey>, net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, part: vc::Part, ask: Ask, now: u64) -> Value {
    if ask == Ask::Draft {
        let calldata = Value::Obj(vec![(n::K_DATA.to_string(), Value::Str(galeed::hexform::encode(&part.data))), (n::K_TO.to_string(), Value::Str(galeed::hexform::encode(&part.to)))]);
        return match draft_add(data, account, part) {
            Ok(n_) => Value::Obj(vec![(n::K_CALLDATA.to_string(), calldata), (n::K_OK.to_string(), Value::Bool(true)), (key::PARTS.to_string(), Value::Int(n_ as u64)), (n::K_ROUTE.to_string(), Value::Str(key::PARTS.to_string()))]),
            Err(e) => galeed::answer::refused(R_BOOK, vec![(n::K_WHAT, Value::Str(e))]),
        };
    }
    let mut parts = match draft(data, account) {
        Ok(p) => p,
        Err(e) => return galeed::answer::refused(R_BOOK, vec![(n::K_WHAT, Value::Str(e))]),
    };
    parts.push(part);
    let files = files_dir(data);
    if let Err(e) = std::fs::create_dir_all(&files) {
        return galeed::answer::refused(R_BOOK, vec![(n::K_WHAT, Value::Str(e.to_string()))]);
    }
    let a = vc::Ask { chain, company: &s.company, time_check: s.time_check, confirmed: ask == Ask::ExportAnyway, dir: &files, now };
    let face = vc::write(net, eps, &a, key, &parts);
    if face.get(n::K_OK) != Some(&Value::Bool(true)) {
        return face;
    }
    let tags: Vec<Value> = {
        let mut t: Vec<&str> = Vec::new();
        for p in &parts {
            if !t.contains(&p.tag) {
                t.push(p.tag);
            }
        }
        t.into_iter().map(|x| Value::Str(x.to_string())).collect()
    };
    let sent_ok = face.get(n::K_SENT).and_then(|x| x.get(n::K_OK)) == Some(&Value::Bool(true));
    let from = eps.start(chain);
    let mut row = vec![
        (key::AT.to_string(), Value::Int(now)),
        (key::CHAIN.to_string(), Value::Int(chain)),
        (key::COMPANY.to_string(), Value::Str(s.company.clone())),
        (key::DIGEST.to_string(), face.get(n::K_DIGEST).cloned().unwrap_or(Value::Null)),
        (key::DIR.to_string(), Value::Str(files.display().to_string())),
        (key::FROM.to_string(), Value::Int(from)),
        (key::HASH.to_string(), face.get(n::K_PROPOSAL_HASH).cloned().unwrap_or(Value::Null)),
        (key::NOTE.to_string(), Value::Str(parts.iter().map(|p| p.note.clone()).collect::<Vec<_>>().join("\n\n"))),
        (key::ROUTE.to_string(), face.get(n::K_ROUTE).cloned().unwrap_or(Value::Null)),
        (key::FILE_BYTES.to_string(), Value::Str(galeed::hexform::encode(&exported_bytes(&files, &face)))),
        (key::STATE.to_string(), Value::Str(if sent_ok { galeed_anchor::company::P_PENDING } else { galeed_anchor::company::P_UNSENT }.to_string())),
        (key::TAGS.to_string(), Value::Arr(tags)),
        (key::TX.to_string(), face.get(n::K_SENT).and_then(|x| x.get(n::K_TX_HASH)).cloned().unwrap_or(Value::Null)),
    ];
    for k in [n::K_ID, n::K_DEADLINE, n::K_EXPIRY] {
        if let Some(v) = face.get(k) {
            row.push((k.to_string(), v.clone()));
        }
    }
    let _turn = crate::kept::changing();
    let kept = book(data, account).and_then(|mut rows| {
        rows.push(Value::Obj(row));
        write_book(data, account, &rows)
    });
    let cleared = draft_sent(data, account, &parts);
    crate::desk_trace::mark(galeed::marks::Feature::G2);
    booked(face, kept.and(cleared))
}

pub(crate) fn booked(face: Value, kept: Result<(), String>) -> Value {
    match kept {
        Ok(()) => face,
        Err(e) => galeed_cli::cmd::with(galeed_cli::cmd::with(face, n::K_WHAT, Value::Str(e)), galeed::answer::REFUSED, Value::Str(R_BOOK.to_string())),
    }
}

pub fn book(data: &Path, account: &str) -> Result<Vec<Value>, String> {
    match read(dir(data, account).map(|d| d.join(BOOK_FILE)))? {
        None => Ok(Vec::new()),
        Some(v) => match v.get(key::ROWS) {
            Some(Value::Arr(a)) => Ok(a.clone()),
            _ => Err(R_BOOK.to_string()),
        },
    }
}

fn write_book(data: &Path, account: &str, rows: &[Value]) -> Result<(), String> {
    rewrite(dir(data, account).map(|d| d.join(BOOK_FILE)), &Value::Obj(vec![(key::ROWS.to_string(), Value::Arr(rows.to_vec()))]))
}

fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}

fn exported_bytes(dir: &Path, face: &Value) -> Vec<u8> {
    face.get(n::K_FILE).and_then(Value::as_str).and_then(|f| std::fs::read(dir.join(f)).ok()).unwrap_or_default()
}

fn judged_at(net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, now: u64) -> Result<u64, String> {
    let _ = now;
    galeed_cli::v4::company::judged_at(net, eps, chain).map_err(|r| crate::publish::reading_failure(&r))
}


fn filed_of(row: &Value) -> Option<vc::Filed> {
    let bytes = galeed::hexform::decode_digits(str_of(row, key::FILE_BYTES).trim_start_matches("0x").as_bytes())?;
    let f = vc::filed(&bytes)?;
    (galeed::hexform::encode(&f.hash) == str_of(row, key::HASH)).then_some(f)
}

pub fn refresh(data: &Path, account: &str, line: &crate::publish::Line, chain: u64, now: u64) -> Result<usize, String> {
    let mut rows = book(data, account)?;
    let (net, eps) = line.open(chain)?;
    let on_chain = rows.iter().any(|r| r.get(key::CHAIN) == Some(&Value::Int(chain)));
    let chain_now = if on_chain { judged_at(&net, &eps, chain, now)? } else { now };
    let from_of = |row: &Value| match row.get(key::FROM) {
        Some(Value::Int(b)) => *b,
        _ => eps.start(chain),
    };
    let mut companies: Vec<String> = rows.iter().filter(|r| r.get(key::CHAIN) == Some(&Value::Int(chain))).map(|r| str_of(r, key::COMPANY).to_ascii_lowercase()).collect();
    companies.sort();
    companies.dedup();
    let mut events: Vec<(String, Result<galeed_anchor::company::Events, Value>)> = Vec::new();
    for c in &companies {
        let of_c: Vec<&Value> = rows.iter().filter(|r| r.get(key::CHAIN) == Some(&Value::Int(chain)) && str_of(r, key::COMPANY).eq_ignore_ascii_case(c)).collect();
        let hashes: Vec<[u8; 32]> = of_c.iter().filter_map(|r| filed_of(r)).map(|f| f.hash).collect();
        let ids: Vec<u64> = of_c.iter().filter_map(|r| match r.get(key::ID) { Some(Value::Int(i)) => Some(*i), _ => None }).collect();
        let from = of_c.iter().map(|r| from_of(r)).min().unwrap_or_else(|| eps.start(chain));
        let read = galeed_anchor::company::events(&net.wire, &eps, chain, c, from, &galeed_anchor::company::Mine { hashes: &hashes, ids: &ids }).map_err(|u| vc::unread_face(&u));
        events.push((c.clone(), read));
    }
    let receipts: Vec<String> = rows
        .iter()
        .filter(|r| r.get(key::CHAIN) == Some(&Value::Int(chain)))
        .filter_map(|r| {
            let f = filed_of(r)?;
            let company = str_of(r, key::COMPANY).to_ascii_lowercase();
            let ev = events.iter().find(|(c, _)| *c == company).and_then(|(_, e)| e.as_ref().ok())?;
            vc::receipt_read(ev, &f, chain_now)
        })
        .collect();
    vc::receipts_ahead(&net, &eps, chain, &receipts);
    let mut read = 0;
    for row in rows.iter_mut().filter(|r| r.get(key::CHAIN) == Some(&Value::Int(chain))) {
        let Some(f) = filed_of(row) else { continue };
        let company = str_of(row, key::COMPANY).to_ascii_lowercase();
        let face = match events.iter().find(|(c, _)| *c == company).map(|(_, e)| e) {
            Some(Ok(ev)) => vc::progress_of(&net, &eps, chain, &company, ev, &f, chain_now),
            Some(Err(face)) => face.clone(),
            None => continue,
        };
        if face.get(n::K_OK) != Some(&Value::Bool(true)) {
            return Err(galeed_cli::codes::said_by(&face).unwrap_or_default());
        }
        let engaged = matches!(face.get(n::K_RECONCILED), Some(Value::Arr(rs)) if rs.iter().any(|r| r.get(n::K_WHAT).and_then(Value::as_str) == Some(vc::TAG_ENGAGE) && r.get(n::K_OK) == Some(&Value::Bool(true))));
        if engaged {
            let calls: Vec<([u8; 20], Vec<u8>)> = f.proposal.calls.iter().map(|c| (c.to, c.data.clone())).collect();
            crate::panel::mark_landed(data, account, &crate::panel::engaged_in(&calls))?;
        }
        let Value::Obj(m) = row else { continue };
        m.retain(|(k, _)| ![key::STATE, key::ID, key::DEADLINE, key::EXPIRY, key::EXECUTABLE, key::RECONCILED, key::READ_AT, key::SOURCING].contains(&k.as_str()));
        for k in [n::K_STATE, n::K_ID, n::K_DEADLINE, n::K_EXPIRY, n::K_EXECUTABLE, n::K_RECONCILED, n::K_SOURCING] {
            if let Some(v) = face.get(k) {
                m.push((k.to_string(), v.clone()));
            }
        }
        m.push((key::READ_AT.to_string(), Value::Int(now)));
        m.sort_by(|a, b| a.0.cmp(&b.0));
        read += 1;
    }
    let _turn = crate::kept::changing();
    let same = |a: &Value, b: &Value| [key::CHAIN, key::HASH, key::AT].iter().all(|k| a.get(k) == b.get(k));
    let merged: Vec<Value> = book(data, account)?.into_iter().map(|cur| rows.iter().find(|r| same(r, &cur)).cloned().unwrap_or(cur)).collect();
    write_book(data, account, &merged)?;
    crate::desk_trace::mark(galeed::marks::Feature::G2);
    Ok(read)
}

pub fn execute(data: &Path, account: &str, key: &galeed::cryptox::Privkey, line: &crate::publish::Line, chain: u64, hash: &str) -> Value {
    let rows = match book(data, account) {
        Ok(r) => r,
        Err(e) => return galeed::answer::refused(R_BOOK, vec![(n::K_WHAT, Value::Str(e))]),
    };
    let Some(row) = rows.iter().find(|r| str_of(r, key::HASH).eq_ignore_ascii_case(hash)) else { return galeed::answer::refused(R_UNKNOWN, vec![]) };
    let cm = match mode_read(data, account) {
        Ok(m) => m,
        Err(e) => return galeed::answer::refused(&e, vec![]),
    };
    if cm.is_none_or(|m| !m.company.eq_ignore_ascii_case(str_of(row, key::COMPANY))) {
        return galeed::answer::refused(R_NOT_CURRENT, vec![(n::K_COMPANY, Value::Str(str_of(row, key::COMPANY).to_string()))]);
    }
    let (Some(Value::Int(id)), Some(Value::Bool(true))) = (row.get(key::ID), row.get(key::EXECUTABLE)) else { return galeed::answer::refused(R_NOT_EXECUTABLE, vec![]) };
    let (net, eps) = match line.open(chain) {
        Ok(x) => x,
        Err(e) => return galeed::answer::refused(&e, vec![]),
    };
    let face = vc::execute(&net, &eps, chain, key, str_of(row, key::COMPANY), *id);
    crate::desk_trace::mark(galeed::marks::Feature::G2);
    face
}

pub fn in_flight(data: &Path, account: &str, company: &str) -> Vec<Value> {
    use galeed_anchor::company::{P_PENDING, P_UNSENT};
    book(data, account)
        .unwrap_or_default()
        .into_iter()
        .filter(|r| str_of(r, key::COMPANY).eq_ignore_ascii_case(company) && [P_UNSENT, P_PENDING].contains(&str_of(r, key::STATE)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drafted_part_reads_back_as_itself() {
        let p = vc::Part {
            to: [7u8; 20],
            data: vec![1, 2, 3],
            target: vc::Target::Book,
            originals: vec![galeed_anchor::proposal::Original { kind: galeed_roster::KIND_ROSTER.into(), name: vc::DOC_ROSTER.into(), bytes: b"{}".to_vec() }],
            tag: vc::TAG_ENGAGE,
            note: "n".into(),
            items: vec![galeed_anchor::company::Item { what: vc::ITEM_ENGAGE, expiry: 9 }],
        };
        assert_eq!(part_of(&part_face(&p)), Some(p));
    }

    #[test]
    fn a_part_drafted_while_the_batch_is_being_exported_stays_in_the_draft() {
        let d = std::env::temp_dir().join(format!("company-draft-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let a = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";
        crate::archive::bed(&d, a).expect("the account's room");
        let part = |n: u8| vc::Part { to: [n; 20], data: vec![n], target: vc::Target::Book, originals: Vec::new(), tag: vc::TAG_ENGAGE, note: String::new(), items: Vec::new() };
        draft_add(&d, a, part(1)).unwrap();
        draft_add(&d, a, part(1)).unwrap();
        let sent = draft(&d, a).unwrap();
        draft_add(&d, a, part(2)).unwrap();
        draft_sent(&d, a, &sent).unwrap();
        assert_eq!(draft(&d, a).unwrap(), vec![part(2)], "victim: a company whose call, drafted while an earlier batch went out, is dropped unsent");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn settings_that_do_not_read_are_never_read_as_off() {
        let d = std::env::temp_dir().join(format!("company-switch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let a = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";
        assert_eq!(setting_read(&d, a), Ok(Setting::factory()), "no settings yet");
        crate::archive::bed(&d, a).expect("the account's room");
        assert_eq!(mode_read(&d, a), Ok(None), "settings without a company section: off");
        let at = galeed_store::places::settings_path(&d, a).expect("its settings");
        std::fs::write(&at, b"garbage").unwrap();
        assert_eq!(setting_read(&d, a), Err(R_SETTINGS_UNREAD.to_string()));
        assert_eq!(mode_read(&d, a), Err(R_SETTINGS_UNREAD.to_string()));
        assert_eq!(acting_read(&d, a), Err(R_SETTINGS_UNREAD.to_string()));
        assert_eq!(payout_read(&d, a), Err(R_SETTINGS_UNREAD.to_string()));
        assert_eq!(acting(&d, a), a, "a page shows the account itself");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_factory_is_off_with_the_time_check_on() {
        let s = Setting::factory();
        assert!(!s.on && s.time_check);
    }
}

#[derive(Default)]
pub struct Desk {
    pub ask: Ask,
    pub again: Option<Box<dyn Fn(Ask) -> crate::work::Signing + Send>>,
    pub asking: Option<Vec<(String, u64, u64)>>,
    pub typed: Option<(bool, String, bool)>,
    pub saved: Option<Result<Value, Value>>,
    pub read_says: Option<String>,
    pub closing: bool,
    pub address_sheet: Option<String>,
}

impl Desk {
    pub fn take_ask(&mut self) -> Ask {
        std::mem::take(&mut self.ask)
    }
}

pub fn shorts_of(face: &Value) -> Vec<(String, u64, u64)> {
    let int = |v: &Value, k: &str| match v.get(k) {
        Some(Value::Int(x)) => *x,
        _ => 0,
    };
    match face.get(n::K_SHORT) {
        Some(Value::Arr(a)) => a.iter().map(|x| (str_of(x, n::K_WHAT).to_string(), int(x, n::R_EXPIRES), int(x, n::K_BY))).collect(),
        _ => Vec::new(),
    }
}

pub const READ_SAVE: crate::desk_task::Read = crate::desk_task::Read::CompanySave;
pub const READ_PROGRESS: crate::desk_task::Read = crate::desk_task::Read::CompanyProgress;
