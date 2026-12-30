use galeed::json::{self, Value};
use std::path::{Path, PathBuf};

mod draft;
pub use draft::*;
pub mod kinds;

pub const DRAFT_UNREADABLE: &str = "studio.draft.unreadable";

pub const DRAFT_UNREAD: &str = "studio.draft.unread";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    NoHome,
    Unreadable,
    Format,
}

pub const R_VENUE_EXISTS: &str = "venue-exists";

pub const DRAFT_FILE: &str = galeed_store::places::fixed::AMANAH_DRAFT;
pub const DOC_FILE: &str = galeed_store::places::fixed::JUDGE_DOC;
pub const DOCS_DIR: &str = galeed_store::places::fixed::JUDGE_DOCS;
pub const FORMAT_VERSION: u64 = 1;

pub const KEY_SEP: &str = ":";

pub mod member {
    pub const TEXT_MD: &str = "text_md";
    pub const TEXT_SHA256: &str = "textSha256";
    pub const VERSION: &str = "version";
    pub const VENUES: &str = "venues";
    pub const STANDARDS: &str = "venueStandards";
    pub const QUOTES: &str = "quotes";
    pub const BENCH: &str = "bench";
    pub const TRACK: &str = "track";
    pub const ANCHOR_CHAIN: &str = "anchorChainId";
    pub const ACCEPTANCE: &str = "acceptance";
    pub const VIEWS: &str = galeed_cli::names::S_VIEWS;
    pub const ACTIONS: &str = galeed_cli::names::S_ACTIONS;
    pub const SUBMITTERS: &str = galeed_cli::names::S_SUBMITTERS;
    pub const CHAIN_ID: &str = "chainId";
    pub const CONTRACT: &str = galeed_cli::names::S_CONTRACT;
    pub const CODE_HASH: &str = "codeHash";
    pub const FROM_BLOCK: &str = "fromBlock";
    pub const REFERENCE: &str = galeed_cli::names::S_REFERENCE;
    pub const CLAUSE_REFS: &str = "clauseRefs";
    pub const QUOTE_KEYS: &str = galeed_cli::names::S_QUOTE_KEYS;
    pub const MODE: &str = "mode";
    pub const MAX_OPEN: &str = "maxOpen";
    pub const KIND: &str = "kind";
    pub const ROLE: &str = galeed_cli::names::S_ROLE;
    pub const TARGET: &str = galeed_cli::names::S_TARGET;
    pub const AT: &str = galeed_cli::names::S_AT;
    pub const ITEMS: &str = "items";
    pub const STANDARD: &str = "standard";
    pub const CELLS: &str = "cells";
    pub const TYPE_STRING: &str = "typeString";
    pub const NAME: &str = "name";
    pub const ONE_FEE_TABLE: &str = "oneFeeTable";
    pub const VERIFIERS: &str = "verifiers";
}

pub use galeed_venue::quote::field;

pub fn field_words(name: &str) -> Option<crate::lang::Key> {
    use self::field as f;
    use crate::lang::Key;
    const TABLE: [(&[&str], Key); 15] = [
        (&[f::TOKEN], Key::StudioCurrencyThese),
        (&f::PREMIUM, Key::StudioFieldPremium),
        (&f::FEE_FIXED, Key::StudioFieldFeeFixed),
        (&f::FEE_BPS, Key::StudioFieldFeeBps),
        (&f::FEE_MIN, Key::StudioFieldFeeMin),
        (&f::FEE_MAX, Key::StudioFieldFeeMax),
        (&f::AMOUNT_CAP, Key::StudioFieldAmountCap),
        (&f::FEE_UNIT, Key::StudioFieldFeeUnit),
        (&f::FEED_TOKEN, Key::StudioFeed),
        (&f::FEED_UNIT, Key::StudioFieldFeedUnit),
        (&f::MAX_STALE, Key::StudioFieldMaxStale),
        (&[f::AUTO_ACCEPT], Key::StudioFieldAutoAccept),
        (&[f::LAPSE_DEFAULT], Key::StudioFieldLapseDefault),
        (&[f::RULING_WINDOW], Key::StudioFieldRulingWindow),
        (&[f::OFFER_WINDOW], Key::StudioFieldOfferWindow),
    ];
    TABLE.iter().find(|(family, _)| f::is(name, family)).map(|(_, k)| *k)
}


pub const ROLES: [&str; 4] = galeed_cli::names::VIEW_ROLES;
pub const ROLE_MANY: [&str; 2] = galeed_cli::names::ROLE_MANY;
pub const TARGETS: [&str; 2] = galeed_cli::names::S_TARGETS;

pub fn modes() -> [&'static str; 3] {
    [galeed_cli::names::MODE_MANUAL, galeed_cli::names::MODE_DESK, galeed_cli::names::MODE_VENUE]
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub entry_id: String,
    pub seq: u64,
    pub version: u64,
    pub text_sha256: String,
    pub track: String,
    pub body: Value,
}

fn track_in(body: &Value) -> String {
    galeed_cli::v3::track_of(body).to_string()
}


#[cfg(test)]
thread_local! {
    pub static VERSIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub fn versions(rows: &[crate::ledger::Row]) -> Vec<Version> {
    #[cfg(test)]
    VERSIONS.with(|n| n.set(n.get() + 1));
    versions_in(rows.iter().map(|r| (r.entry_id.as_str(), r.bytes.as_slice())))
}

pub fn versions_in<'a>(entries: impl Iterator<Item = (&'a str, &'a [u8])>) -> Vec<Version> {
    let mut out: Vec<Version> = Vec::new();
    for (entry_id, bytes) in entries {
        let Some(v) = json::read_open(bytes) else { continue };
        let [_s, k_type, _j, k_seq, _p, k_body, _g] = galeed::envelope::KEYS;
        if v.get(k_type).and_then(Value::as_str) != Some(galeed::body::AMANAH) {
            continue;
        }
        let Some(body) = v.get(k_body) else { continue };
        let seq = match v.get(k_seq) {
            Some(Value::Int(n)) => *n,
            _ => u64::MAX,
        };
        out.push(Version {
            entry_id: entry_id.to_string(),
            seq,
            version: int_of(body, member::VERSION).unwrap_or(0),
            text_sha256: body.get(member::TEXT_SHA256).and_then(Value::as_str).unwrap_or_default().to_string(),
            track: track_in(body),
            body: body.clone(),
        });
    }
    out.sort_by_key(|v| v.seq);
    out
}

pub fn left_guilds(rows: &[crate::ledger::Row]) -> Vec<(String, u64)> {
    galeed_cli::v3::left_guilds_by(rows.iter().map(|r| (r.seq, r.kind.clone(), r.bytes.as_slice())))
}

pub fn following(all: &[Version], rows: &[crate::ledger::Row]) -> Vec<Version> {
    let left = left_guilds(rows);
    all.iter().filter(|v| galeed_cli::v3::still_followed(&v.track, v.seq, &left)).cloned().collect()
}

pub fn left_tracks(all: &[Version], rows: &[crate::ledger::Row]) -> Vec<Version> {
    let kept = following(all, rows);
    all.iter().filter(|v| !kept.iter().any(|k| k.entry_id == v.entry_id)).cloned().collect()
}


pub fn next_version(all: &[Version]) -> u64 {
    personal(all).iter().map(|v| v.version).max().map_or(1, |m| m.saturating_add(1))
}


pub fn unchanged(latest: &Version, draft: &Draft, templates: &[Clause]) -> bool {
    diff(&latest.body, &draft.body_with(templates)).iter().all(|(k, _, _)| k == member::VERSION)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Publish(u64),
    InFlight(u64),
    Published(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardKey {
    Publish,
    Step(usize),
    None,
}

pub fn publish_card(subject: Subject, pipeline: &Pipeline) -> ([StepState; 4], CardKey) {
    match subject {
        Subject::Publish(_) if pipeline.minted_here() => ([StepState::Waiting; 4], CardKey::Publish),
        Subject::Publish(_) => (pipeline.state, CardKey::Publish),
        Subject::InFlight(_) => (pipeline.state, pipeline.next().map_or(CardKey::None, CardKey::Step)),
        Subject::Published(_) => ([StepState::Done; 4], CardKey::None),
    }
}

pub fn step_owed(step: usize, entry_id: &str, owed: &[crate::owed::Row]) -> Vec<u64> {
    use crate::align::Thing;
    let of = |r: &&crate::owed::Row| match step {
        1 => r.thing == Thing::Amanah.word() && (r.of.is_empty() || r.of.eq_ignore_ascii_case(entry_id)),
        3 => r.thing == Thing::Doc.word(),
        _ => false,
    };
    crate::owed::chains(&owed.iter().filter(of).cloned().collect::<Vec<_>>())
}

pub fn subject(versions: &[Version], pipeline: &Pipeline, same: bool, unchanged: impl Fn(&Version) -> bool) -> Subject {
    let latest = personal(versions).last().cloned();
    if pipeline.minted_here() {
        let mine = versions.iter().find(|v| v.entry_id.eq_ignore_ascii_case(&pipeline.entry_id));
        let n = mine.map_or_else(|| next_version(versions), |v| v.version);
        return match (pipeline.done(), mine) {
            (false, _) => Subject::InFlight(n),
            (true, Some(v)) if unchanged(v) => Subject::Published(n),
            _ => Subject::Publish(next_version(versions)),
        };
    }
    match latest {
        Some(l) if same => Subject::Published(l.version),
        _ => Subject::Publish(next_version(versions)),
    }
}


pub fn personal(all: &[Version]) -> Vec<Version> {
    all.iter().filter(|v| v.track == galeed_cli::names::TRACK_PERSONAL).cloned().collect()
}

fn int_of(v: &Value, k: &str) -> Option<u64> {
    match v.get(k) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    }
}

pub const TEMPLATES_FILE: &str = galeed_store::places::fixed::CLAUSE_TEMPLATES;
pub mod tpl {
    pub const FORMAT: &str = galeed_store::places::KEY_FORMAT_VERSION;
    pub const ROWS: &str = "rows";
    pub const CATEGORY: &str = "category";
    pub const TITLE: &str = "title";
    pub const TEXT: &str = "text";
    pub const SHA256: &str = "sha256";
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Clause {
    pub category: String,
    pub title: String,
    pub text: String,
}

impl Clause {
    pub fn sha256(&self) -> String {
        galeed::hexform::encode(&galeed::cryptox::sha256(self.text.as_bytes()))
    }
}

pub const R_UNREADABLE: &str = "unreadable";

pub fn templates_path(data: &Path, addr: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, addr).map(|p| p.join(TEMPLATES_FILE))
}

pub fn templates_read(data: &Path, addr: &str) -> Option<Vec<Clause>> {
    let path = templates_path(data, addr)?;
    let raw = match galeed_store::local::read_opt(&path) {
        Ok(Some(r)) => r,
        Ok(None) => return Some(Vec::new()),
        Err(_) => return None,
    };
    let v = json::read_open(&raw)?;
    if v.get(tpl::FORMAT) != Some(&Value::Int(FORMAT_VERSION)) {
        return None;
    }
    let Some(Value::Arr(rows)) = v.get(tpl::ROWS) else { return Some(Vec::new()) };
    Some(
        rows.iter()
            .map(|r| Clause {
                category: r.get(tpl::CATEGORY).and_then(Value::as_str).unwrap_or_default().to_string(),
                title: r.get(tpl::TITLE).and_then(Value::as_str).unwrap_or_default().to_string(),
                text: r.get(tpl::TEXT).and_then(Value::as_str).unwrap_or_default().to_string(),
            })
            .collect(),
    )
}

pub fn templates_write(data: &Path, addr: &str, rows: &[Clause]) -> Result<(), String> {
    let at = templates_path(data, addr).ok_or_else(|| addr.to_string())?;
    match galeed_store::local::read_opt(&at) {
        Ok(None) => {}
        Ok(Some(_)) if templates_read(data, addr).is_some() => {}
        _ => return Err(crate::lang::with_detail(R_UNREADABLE, at.display())),
    }
    if let Some(parent) = at.parent() {
        galeed_store::local::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let list: Vec<Value> = rows
        .iter()
        .map(|c| {
            let mut m = vec![
                (tpl::CATEGORY.to_string(), Value::Str(c.category.clone())),
                (tpl::SHA256.to_string(), Value::Str(c.sha256())),
                (tpl::TEXT.to_string(), Value::Str(c.text.clone())),
                (tpl::TITLE.to_string(), Value::Str(c.title.clone())),
            ];
            m.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Obj(m)
        })
        .collect();
    let mut m = vec![(tpl::FORMAT.to_string(), Value::Int(FORMAT_VERSION)), (tpl::ROWS.to_string(), Value::Arr(list))];
    m.sort_by(|a, b| a.0.cmp(&b.0));
    galeed_store::local::write(&at, &json::canonical(&Value::Obj(m)).map_err(|t| t.name().to_string())?).map_err(|e| e.to_string())
}

pub fn categories(rows: &[Clause]) -> Vec<String> {
    let mut out: Vec<String> = rows.iter().map(|c| c.category.trim().to_string()).filter(|c| !c.is_empty()).collect();
    out.sort();
    out.dedup();
    out
}


pub fn of_category<'a>(rows: &'a [Clause], category: Option<&'a str>) -> Vec<&'a Clause> {
    rows.iter().filter(|c| category.is_none_or(|k| c.category == k)).collect()
}

pub fn clause_refs(text_md: &str, rows: &[Clause]) -> Vec<String> {
    let mut out: Vec<String> = rows.iter().filter(|c| !c.text.trim().is_empty() && text_md.contains(c.text.trim())).map(Clause::sha256).collect();
    out.sort();
    out.dedup();
    out
}


pub fn text_sha256(text_md: &str) -> String {
    galeed::hexform::encode(&galeed::cryptox::sha256(text_md.as_bytes()))
}


pub fn import_text(path: &Path, _current: &str) -> Result<String, String> {
    let raw = std::fs::read(path).map_err(|e| e.to_string())?;
    String::from_utf8(raw).map_err(|e| e.to_string())
}


pub fn char_count(text_md: &str) -> usize {
    text_md.chars().count()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Quote {
    pub key: String,
    pub type_string: String,
    pub cells: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Converted,
    Direct,
    None,
}

impl Form {
    pub const fn name(self) -> &'static str {
        match self {
            Form::Converted => "converted",
            Form::Direct => "direct",
            Form::None => "none",
        }
    }
}

pub fn lapse_words(cell: &str) -> String {
    use crate::lang::{fill1, t, Key};
    match cell.trim() {
        field::LAPSE_FIRST => t(Key::LapseFirst).to_string(),
        field::LAPSE_HALF => t(Key::LapseHalf).to_string(),
        field::LAPSE_LAST => t(Key::LapseLast).to_string(),
        other => fill1(Key::LapseOutside, other),
    }
}


pub fn quotes_typed(quotes: &Value, type_string: &str) -> Vec<Quote> {
    let Value::Obj(rows) = quotes else { return Vec::new() };
    rows.iter()
        .filter_map(|(key, v)| {
            let bytes = galeed::hexform::decode_digits(v.as_str()?.strip_prefix("0x")?.as_bytes())?;
            let cells = galeed_venue::quote::cells_of(type_string, &bytes)?;
            Some(Quote { key: key.clone(), type_string: type_string.to_string(), cells })
        })
        .collect()
}

pub fn quotes_of(quotes: &Value, types: &[Quote]) -> Vec<Quote> {
    let Value::Obj(rows) = quotes else { return Vec::new() };
    rows.iter()
        .filter_map(|(key, v)| {
            let bytes = galeed::hexform::decode_digits(v.as_str()?.strip_prefix("0x")?.as_bytes())?;
            let ty = types.iter().find(|q| q.key == *key)?.type_string.clone();
            let cells = galeed_venue::quote::cells_of(&ty, &bytes)?;
            Some(Quote { key: key.clone(), type_string: ty, cells })
        })
        .collect()
}

impl Quote {
    pub fn lapse(&self) -> Option<&str> {
        let at = self.fields().iter().position(|(_, n)| n == field::LAPSE_DEFAULT)?;
        self.cells.get(at).map(String::as_str)
    }

    pub fn blank(key: &str, type_string: &str) -> Quote {
        let cells = galeed_venue::abi::tuple_types(type_string)
            .unwrap_or_default()
            .into_iter()
            .map(|(ty, _)| galeed_venue::abi::zero_cell(&ty).unwrap_or_default())
            .collect();
        Quote { key: key.to_string(), type_string: type_string.to_string(), cells }
    }

    pub fn fields(&self) -> Vec<(String, String)> {
        galeed_venue::abi::tuple_types(&self.type_string).unwrap_or_default().into_iter().map(|(t, n)| (t.to_string(), n.to_string())).collect()
    }

    pub fn cell(&self, family: &[&str]) -> Option<&str> {
        let i = self.fields().iter().position(|(_, n)| field::is(n, family))?;
        self.cells.get(i).map(String::as_str)
    }

    pub fn accepts(&self) -> Option<bool> {
        self.cell(&[field::AUTO_ACCEPT]).map(|c| matches!(c.trim(), "true" | "1"))
    }

    pub fn set_accepts(&mut self, on: bool) {
        self.set(&[field::AUTO_ACCEPT], if on { "true" } else { "false" });
    }

    pub fn index(&self, family: &[&str]) -> Option<usize> {
        self.fields().iter().position(|(_, n)| field::is(n, family))
    }

    pub(crate) fn set(&mut self, family: &[&str], v: &str) {
        if let Some(i) = self.index(family) {
            if let Some(c) = self.cells.get_mut(i) {
                *c = v.to_string();
            }
        }
    }

    pub fn form(&self) -> Form {
        match self.cell(&field::FEE_UNIT) {
            None => Form::None,
            Some(v) if is_zero_address(v) => Form::Direct,
            Some(_) => Form::Converted,
        }
    }


    pub fn amount_token(&self) -> Option<&str> {
        let t = if self.form() == Form::Converted { self.cell(&field::FEE_UNIT) } else { self.cell(&[field::TOKEN]) };
        t.filter(|x| !is_zero_address(x))
    }

    pub fn words(&self, field: &str) -> Option<crate::lang::Key> {
        crate::standards::field_words(crate::venues::key_parts(&self.key).map_or("", |(_, v)| v), field)
    }

    pub fn chain(&self) -> u64 {
        self.key.split(KEY_SEP).next().and_then(|c| c.parse().ok()).unwrap_or(0)
    }

    pub fn set_amount(&mut self, family: &[&str], text: &str, decimals: Option<u8>) -> Result<(), &'static str> {
        let Some(i) = self.index(family) else { return Ok(()) };
        while self.cells.len() <= i {
            self.cells.push(String::new());
        }
        crate::money::typed_into(&mut self.cells[i], decimals, text)
    }

    pub fn has_token_cell(&self) -> bool {
        self.fields().iter().any(|(_, n)| n == field::TOKEN)
    }

    pub fn direct_warns(&self, token_less: bool) -> bool {
        token_less && self.form() == Form::Direct && [field::FEE_FIXED, field::FEE_MIN, field::FEE_MAX].iter().any(|f| self.cell(f).is_some_and(|v| !is_zero_number(v)))
    }

    pub fn copy_for(&self, token: &str, feed_token: &str, new_key: &str) -> Quote {
        let mut out = Quote { key: new_key.to_string(), type_string: self.type_string.clone(), cells: self.cells.clone() };
        out.set(&[field::TOKEN], token);
        match self.form() {
            Form::Converted => out.set(&field::FEED_TOKEN, feed_token),
            Form::Direct | Form::None => {
                for f in [field::FEE_FIXED, field::FEE_MIN, field::FEE_MAX, field::AMOUNT_CAP] {
                    out.set(&f, "");
                }
            }
        }
        out
    }

    pub fn encode(&self) -> Result<Vec<u8>, usize> {
        let fields = self.fields();
        if fields.len() != self.cells.len() {
            return Err(fields.len().min(self.cells.len()));
        }
        let mut out = Vec::with_capacity(fields.len() * 32);
        for (i, ((ty, _), cell)) in fields.iter().zip(self.cells.iter()).enumerate() {
            out.extend_from_slice(&galeed_venue::abi::encode_word(ty, cell).ok_or(i)?);
        }
        Ok(out)
    }
}

pub fn per_token(form: Form, name: &str) -> bool {
    name == field::TOKEN
        || match form {
            Form::Converted => field::is(name, &field::FEED_TOKEN),
            Form::Direct | Form::None => field::ABSOLUTE.iter().any(|f| field::is(name, f)),
        }
}

pub fn share_prices(quotes: &mut [Quote], lead: usize, others: &[usize]) {
    let Some(first) = quotes.get(lead).cloned() else { return };
    let form = first.form();
    let fields = first.fields();
    for &j in others.iter().filter(|j| **j != lead) {
        let Some(q) = quotes.get_mut(j) else { continue };
        if q.type_string != first.type_string || q.cells.len() != first.cells.len() {
            continue;
        }
        for (i, (_, name)) in fields.iter().enumerate() {
            if !per_token(form, name) {
                q.cells[i] = first.cells[i].clone();
            }
        }
    }
}

pub fn is_zero_address(v: &str) -> bool {
    let t = v.trim().trim_start_matches("0x");
    t.is_empty() || t.bytes().all(|b| b == b'0')
}

pub fn is_zero_number(v: &str) -> bool {
    let t = v.trim();
    t.is_empty() || t.bytes().all(|b| b == b'0')
}

pub fn quote_key(chain_id: u64, addr_or_code: &str, token: Option<&str>) -> String {
    match token {
        Some(t) => format!("{chain_id}{KEY_SEP}{addr_or_code}{KEY_SEP}{t}"),
        None => format!("{chain_id}{KEY_SEP}{addr_or_code}"),
    }
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftQuote {
    pub chain: u64,
    pub key: String,
    pub token: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuoteTo {
    Carried { key: String, token: Option<String> },
    Left(LeftQuote),
}

pub fn carry_quote(q: &Quote, to: u64, id_to: &str, same: &dyn Fn(u64, &str) -> Option<String>) -> Option<Result<Quote, LeftQuote>> {
    let key = match quote_to(&q.key, to, id_to, same)? {
        QuoteTo::Carried { key, .. } => key,
        QuoteTo::Left(l) => return Some(Err(l)),
    };
    let from = q.chain();
    let mut out = Quote { key, type_string: q.type_string.clone(), cells: q.cells.clone() };
    for (i, (ty, _)) in q.fields().iter().enumerate() {
        let Some(cell) = out.cells.get(i).filter(|_| ty == "address").cloned() else { continue };
        if is_zero_address(&cell) {
            continue;
        }
        match same(from, &cell) {
            Some(x) => out.cells[i] = x,
            None => return Some(Err(LeftQuote { chain: to, key: q.key.clone(), token: cell.to_ascii_lowercase() })),
        }
    }
    Some(Ok(out))
}

pub fn quote_to(key: &str, to: u64, id_to: &str, same: &dyn Fn(u64, &str) -> Option<String>) -> Option<QuoteTo> {
    let parts: Vec<&str> = key.split(KEY_SEP).collect();
    let from = parts.first()?.parse::<u64>().ok()?;
    if from == to || parts.len() < 2 {
        return None;
    }
    Some(match parts.get(2) {
        None => QuoteTo::Carried { key: quote_key(to, id_to, None), token: None },
        Some(t) => match same(from, t) {
            Some(x) => QuoteTo::Carried { key: quote_key(to, id_to, Some(&x)), token: Some(x) },
            None => QuoteTo::Left(LeftQuote { chain: to, key: key.to_string(), token: t.to_ascii_lowercase() }),
        },
    })
}

pub fn pick<'a>(quotes: &'a [Quote], chain_id: u64, contract: &str, code_hash: &str, token: &str, quote_keys: &str) -> Option<&'a Quote> {
    want_keys(chain_id, contract, code_hash, token, quote_keys)?.iter().find_map(|k| quotes.iter().find(|q| &q.key == k))
}

pub fn want_keys(chain_id: u64, contract: &str, code_hash: &str, token: &str, quote_keys: &str) -> Option<Vec<String>> {
    let declared = Some(quote_keys.trim()).filter(|x| !x.is_empty());
    let keys = galeed_roster::QuoteKeys::of(declared)?;
    Some(galeed_cli::v3::quote_keys(chain_id, contract, code_hash, Some(token), keys))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Acceptance {
    pub mode: String,
    pub max_open: Option<u64>,
}

impl Default for Acceptance {
    fn default() -> Acceptance {
        Acceptance { mode: galeed_cli::names::MODE_MANUAL.to_string(), max_open: None }
    }
}

impl Acceptance {
    pub fn value(&self) -> Value {
        let mut m = vec![(member::MODE.to_string(), Value::Str(self.mode.clone()))];
        if let Some(n) = self.max_open {
            m.push((member::MAX_OPEN.to_string(), Value::Int(n)));
        }
        m.sort_by(|a, b| a.0.cmp(&b.0));
        Value::Obj(m)
    }

}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ViewDecl {
    pub function: String,
    pub input: String,
    pub returns: String,
    pub label: String,
    pub role: String,
    pub at: usize,
    pub target: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActionDecl {
    pub function: String,
    pub inputs: String,
    pub target: String,
    pub label: String,
}

pub const ERR_ROLE: &str = "studio.err.role";
pub const ERR_ROLE_TWICE: &str = "studio.err.role-twice";
pub const ERR_ROLE_TYPE: &str = "studio.err.role-type";
pub const ERR_TARGET: &str = "studio.err.target";
pub const ERR_AT: &str = "studio.err.at";
pub const ERR_FUNCTION: &str = "studio.err.function";
pub const ERR_INPUTS: &str = "studio.err.inputs";
pub const ERR_CHARSET: &str = "studio.err.charset";

pub fn check_views(views: &[ViewDecl]) -> Vec<(usize, &'static str)> {
    let rows: Vec<galeed_cli::v3::ViewRow> = views
        .iter()
        .map(|v| galeed_cli::v3::ViewRow { label: v.label.clone(), function: v.function.clone(), input: v.input.clone(), returns: v.returns.clone(), role: v.role.clone(), at: v.at, target: v.target.clone() })
        .collect();
    galeed_cli::v3::view_faults(&rows)
        .into_iter()
        .map(|(i, why)| {
            let said = match why {
                galeed_cli::v3::VIEW_CHARSET => ERR_CHARSET,
                galeed_cli::v3::VIEW_ROLE => ERR_ROLE,
                galeed_cli::v3::VIEW_TARGET => ERR_TARGET,
                galeed_cli::v3::VIEW_ROLE_TWICE => ERR_ROLE_TWICE,
                galeed_cli::v3::VIEW_ROLE_TYPE => ERR_ROLE_TYPE,
                _ => ERR_AT,
            };
            (i, said)
        })
        .collect()
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blocker {
    pub item: usize,
    pub block: &'static str,
    pub row: usize,
    pub why: &'static str,
}

pub const BLOCK_VIEWS: &str = "studio.views";
pub const BLOCK_LEDGER: &str = "studio.ledger";
pub const ERR_NOT_ROOTED: &str = "studio.ledger.not-rooted";
pub const BLOCK_ACTIONS: &str = "studio.actions";
pub const BLOCK_SUBMITTERS: &str = "studio.submitters";
pub const ERR_SUBMITTER: &str = "studio.submitters.shape";
pub const BLOCK_QUOTES: &str = "studio.quotes";
pub const ERR_QUOTE_BYTES: &str = galeed_cli::v3::QUOTE_BYTES;
pub const ERR_QUOTE_CLOCK: &str = galeed_cli::v3::QUOTE_CLOCK;

pub fn publish_blockers(draft: &Draft, rooted: bool) -> Vec<Blocker> {
    let mut out = Vec::new();
    if !rooted {
        out.push(Blocker { item: 0, block: BLOCK_LEDGER, row: 0, why: ERR_NOT_ROOTED });
    }
    for (item, it) in draft.items.iter().enumerate() {
        for (row, why) in check_views(&it.views) {
            out.push(Blocker { item, block: BLOCK_VIEWS, row, why });
        }
        for (row, why) in check_actions(&it.actions) {
            out.push(Blocker { item, block: BLOCK_ACTIONS, row, why });
        }
        for (row, why) in check_submitters(&it.submitters) {
            out.push(Blocker { item, block: BLOCK_SUBMITTERS, row, why });
        }
    }
    for (item, q) in draft.quotes.iter().enumerate() {
        for (row, why) in check_quote(q) {
            out.push(Blocker { item, block: BLOCK_QUOTES, row, why });
        }
    }
    out
}

pub fn check_quote(q: &Quote) -> Vec<(usize, &'static str)> {
    galeed_cli::v3::quote_faults(&q.type_string, &q.cells)
}



pub fn check_submitters(submitters: &[String]) -> Vec<(usize, &'static str)> {
    submitters.iter().enumerate().filter(|(_, a)| galeed_cli::v3::submitter_fault(a)).map(|(row, _)| (row, ERR_SUBMITTER)).collect()
}


pub fn check_actions(actions: &[ActionDecl]) -> Vec<(usize, &'static str)> {
    actions
        .iter()
        .enumerate()
        .filter_map(|(i, a)| {
            galeed_cli::v3::action_fault(&a.function, &a.inputs, &a.target).map(|why| {
                (i, match why {
                    galeed_cli::v3::ACTION_FUNCTION => ERR_FUNCTION,
                    galeed_cli::v3::ACTION_INPUTS => ERR_INPUTS,
                    _ => ERR_TARGET,
                })
            })
        })
        .collect()
}


#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StepState {
    #[default]
    Waiting,
    Running,
    Done,
    Failed,
}

pub const STEPS: [&str; 4] = ["mint", "anchor", "doc", "publish"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pipeline {
    pub state: [StepState; 4],
    pub note: [String; 4],
    pub entry_id: String,
    pub amanah_hash: String,
    pub minted: Option<Box<Draft>>,
    pub minted_from: Option<crate::kept::Sent<Draft>>,
}

impl Pipeline {
    pub fn next(&self) -> Option<usize> {
        self.state.iter().position(|s| *s != StepState::Done)
    }


    pub fn in_flight(&self) -> bool {
        self.minted_here() && !self.done()
    }

    pub fn minted_here(&self) -> bool {
        self.state[0] == StepState::Done && !self.entry_id.is_empty()
    }

    pub fn done(&self) -> bool {
        self.state.iter().all(|s| *s == StepState::Done)
    }
}

pub fn resumed(latest: Option<&Version>, unchanged: bool, same: bool, anchors: &[Value], draft: &Draft) -> Option<Pipeline> {
    let v = latest.filter(|_| unchanged && !same)?;
    let went = crate::kept::Sent { draft: Box::new(draft.clone()), disk: Some(draft.clone()) };
    let mut p = Pipeline { entry_id: v.entry_id.clone(), minted: Some(Box::new(draft.clone())), minted_from: Some(went), ..Pipeline::default() };
    p.state[0] = StepState::Done;
    if crate::publish::captured(anchors) {
        p.state[1] = StepState::Done;
    }
    Some(p)
}

pub mod doc {
    pub const KIND: &str = "kind";
    pub use galeed_cli::names::KIND_JUDGE_DOC as KIND_JUDGE;
    pub const JUDGE: &str = "judge";
    pub const AMANAH: &str = "amanah";
    pub const ANCHORS: &str = "anchors";
    pub const ENTRY_ID: &str = "entry_id";
    pub const BASIS: &str = "basis";
    pub const NAME: &str = "name";
    pub const HOME: &str = "home";
    pub const NOTE_MD: &str = "note_md";
    pub const TRACKS: &str = "tracks";
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Card {
    pub name: String,
    pub home: String,
    pub note_md: String,
}

impl Card {
    pub fn read(data: &std::path::Path, addr: &str) -> Card {
        let at = galeed_store::places::seat_file(data, addr, galeed_store::places::fixed::STUDIO_CARD);
        let kept = at.as_ref().and_then(|p| galeed_store::local::read(p).ok()).and_then(|b| json::read_open(&b));
        let cell = |k: &str| kept.as_ref().and_then(|v| v.get(k)).and_then(Value::as_str).unwrap_or_default().to_string();
        Card { name: cell(doc::NAME), home: cell(doc::HOME), note_md: cell(doc::NOTE_MD) }
    }

    pub fn write(&self, data: &std::path::Path, addr: &str, before: &Card) -> Result<(), String> {
        let _turn = crate::kept::changing();
        let at = galeed_store::places::seat_file(data, addr, galeed_store::places::fixed::STUDIO_CARD).ok_or_else(|| "no-key".to_string())?;
        let mut kept: Vec<(String, Value)> = match galeed_store::local::read_opt(&at) {
            Ok(None) => Vec::new(),
            Ok(Some(b)) => match json::read_open(&b) {
                Some(Value::Obj(m)) => m,
                _ => return Err(crate::lang::with_detail(R_UNREADABLE, at.display())),
            },
            Err(_) => return Err(crate::lang::with_detail(R_UNREADABLE, at.display())),
        };
        for (k, now, was) in [(doc::NAME, &self.name, &before.name), (doc::HOME, &self.home, &before.home), (doc::NOTE_MD, &self.note_md, &before.note_md)] {
            if now != was {
                kept.retain(|(key, _)| key != k);
                kept.push((k.to_string(), Value::Str(now.clone())));
            }
        }
        galeed_store::local::write_private(&at, &json::canonical(&Value::Obj(kept)).map_err(|t| t.name().to_string())?).map_err(|e| e.to_string())
    }

    pub fn to_v3(&self) -> galeed_cli::v3::Card {
        let some = |x: &String| (!x.trim().is_empty()).then(|| x.clone());
        galeed_cli::v3::Card { name: some(&self.name), home: some(&self.home), note_md: some(&self.note_md) }
    }
}

pub fn judge_doc(judge: &str, issued: u64, entry_id: &str, root: &str, basis: Value, card: &Card) -> Result<Vec<u8>, galeed::token::Token> {
    galeed_cli::v3::judge_doc(judge, issued, entry_id, root, basis, &card.to_v3())
}


pub fn register_call(doc: &[u8], registry: [u8; 20]) -> (galeed_anchor::tx::Call, [u8; 32]) {
    let amanah = galeed::cryptox::keccak256(doc);
    (galeed_anchor::tx::Call::Publish { registry, document: doc.to_vec() }, amanah)
}


#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cross {
    pub have_doc: bool,
    pub owed: bool,
    pub entry_matches: bool,
    pub says: Option<&'static str>,
    pub why: Option<String>,
}

pub const CROSS_DOC_UNREAD: &str = "studio.cross.doc-unread";

pub const CROSS_NO_DOC: &str = "studio.cross.no-doc";
pub const CROSS_ENTRY: &str = "studio.cross.entry";
pub const CROSS_NO_VERSION: &str = "studio.cross.no-version";
pub const CROSS_ACCEPT: &str = "studio.cross.accept";
pub const CROSS_GUILD_TRACK: &str = "studio.cross.guild-track";

pub const CROSS_NOTICES: [&str; 1] = [CROSS_GUILD_TRACK];

pub fn cross_notice(says: &str) -> bool {
    CROSS_NOTICES.contains(&says)
}

static DOC_KEPT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn doc_kept_moved(seen: &mut u64) -> bool {
    let now = DOC_KEPT.load(std::sync::atomic::Ordering::SeqCst);
    let moved = now != *seen;
    *seen = now;
    moved
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Copies {
    pub kept: Vec<String>,
    pub followed: bool,
}

pub fn cross_copies(rows: &[crate::ledger::Row]) -> Copies {
    let all = versions(rows);
    let guild = |v: &&Version| v.track != galeed_cli::names::TRACK_PERSONAL;
    Copies { kept: all.iter().filter(guild).map(|v| v.entry_id.to_ascii_lowercase()).collect(), followed: following(&all, rows).iter().any(|v| guild(&v)) }
}

pub fn offers_latest(doc_entry_id: &str, latest_entry_id: &str) -> bool {
    doc_entry_id.eq_ignore_ascii_case(latest_entry_id)
}

pub fn cross_check(doc: Option<&galeed_roster::JudgeDoc>, current: Option<&Version>, copies: &Copies) -> Cross {
    let (Some(d), Some(cur)) = (doc, current) else {
        let says = match doc {
            None => CROSS_NO_DOC,
            Some(d) if copies.kept.contains(&d.entry_id.to_ascii_lowercase()) => CROSS_GUILD_TRACK,
            Some(_) => CROSS_NO_VERSION,
        };
        return Cross { have_doc: doc.is_some(), owed: doc.is_none() && current.is_none() && copies.followed, says: Some(says), ..Cross::default() };
    };
    let entry_matches = offers_latest(&d.entry_id, &cur.entry_id);
    Cross { have_doc: true, owed: false, entry_matches, says: (!entry_matches).then_some(CROSS_ENTRY), why: None }
}


pub fn doc_path(data: &Path, addr: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, addr).map(|p| p.join(DOC_FILE))
}

pub fn doc_version_path(data: &Path, addr: &str, entry_id: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, addr).map(|p| p.join(DOCS_DIR).join(format!("{entry_id}{}", galeed::json::FILE_EXT)))
}

pub fn keep_doc(data: &Path, addr: &str, entry_id: &str, doc: &[u8]) -> Result<(), String> {
    let (Some(latest), Some(version)) = (doc_path(data, addr), doc_version_path(data, addr, entry_id)) else {
        return Err("no-key".to_string());
    };
    if let Some(dir) = version.parent() {
        galeed_store::local::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    galeed_store::local::write(&version, doc).map_err(|e| e.to_string())?;
    galeed_store::local::write(&latest, doc).map_err(|e| e.to_string())?;
    DOC_KEPT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    Ok(())
}

pub fn stored_docs(data: &Path, addr: &str) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    if let Some(dir) = galeed_store::places::papers_dir(data, addr).map(|p| p.join(DOCS_DIR)) {
        let mut names: Vec<PathBuf> = galeed_store::local::list(&dir).map(|rd| rd.into_iter().filter(|c| !c.dir && !c.raw).map(|c| dir.join(c.name)).collect()).unwrap_or_default();
        names.sort();
        out.extend(names.iter().filter_map(|p| galeed_store::local::read(p).ok()));
    }
    if let Some(latest) = doc_path(data, addr).and_then(|p| galeed_store::local::read(&p).ok()) {
        if !out.contains(&latest) {
            out.push(latest);
        }
    }
    out
}

pub fn read_doc(data: &Path, addr: &str) -> Result<Option<galeed_roster::JudgeDoc>, String> {
    let Some(at) = doc_path(data, addr) else { return Err("no-key".to_string()) };
    let raw = match galeed_store::local::read_opt(&at) {
        Ok(None) => return Ok(None),
        Ok(Some(b)) => b,
        Err(e) => return Err(crate::lang::with_detail(R_UNREADABLE, format!("{}: {e}", at.display()))),
    };
    let read = match galeed_roster::decode(&galeed_roster::Publication::of(addr, 0, 0, &raw)) {
        Ok(galeed_roster::Doc::Judge(d)) => return Ok(Some(d)),
        Ok(_) => crate::lang::with_detail(R_DOC_OLD_FORM, galeed_roster::E_UNKNOWN_KIND),
        Err(e) => crate::lang::with_detail(R_DOC_OLD_FORM, e.name()),
    };
    doc_unread(read)
}

fn doc_unread(why: String) -> Result<Option<galeed_roster::JudgeDoc>, String> {
    Err(why)
}


pub fn doc_stale_at(data: &Path, addr: &str, latest: Option<&Version>) -> Vec<&'static str> {
    let _ = latest;
    let Ok(Some(d)) = read_doc(data, addr) else { return Vec::new() };
    let card = Card::read(data, addr).to_v3();
    let mut out = Vec::new();
    if (card.name.as_deref(), card.home.as_deref(), card.note_md.as_deref()) != (d.name.as_deref(), d.home.as_deref(), d.note_md.as_deref()) {
        out.push(STALE_CARD);
    }
    let senders: Vec<String> = match d.basis.get("chains") {
        Some(Value::Arr(c)) => c.iter().filter_map(|w| match w.get("senders") {
            Some(Value::Arr(s)) => Some(s.iter().filter_map(Value::as_str).map(str::to_ascii_lowercase).collect::<Vec<_>>()),
            _ => None,
        }).flatten().collect(),
        _ => Vec::new(),
    };
    match crate::ledger::seat_lineage(data, addr, addr) {
        Ok(keys) if keys.iter().any(|k| !senders.contains(&k.to_ascii_lowercase())) => out.push(STALE_KEYS),
        Ok(_) => {}
        Err(_) => out.push(crate::ledger::LINEAGE_UNREAD),
    }
    out
}

pub const STALE_CARD: &str = "studio.doc-stale.card";
pub const STALE_KEYS: &str = "studio.doc-stale.keys";

pub const R_DOC_OLD_FORM: &str = "judge-doc-old-form";

pub fn diff(a: &Value, b: &Value) -> Vec<(String, String, String)> {
    let text = |v: Option<&Value>| v.map(|x| json::canonical_text(x)).unwrap_or_default();
    let mut keys: Vec<String> = Vec::new();
    for v in [a, b] {
        if let Value::Obj(m) = v {
            for (k, _) in m {
                if !keys.contains(k) {
                    keys.push(k.clone());
                }
            }
        }
    }
    keys.sort();
    keys.into_iter()
        .filter_map(|k| {
            let (l, r) = (text(a.get(&k)), text(b.get(&k)));
            (l != r).then_some((k, l, r))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_draft_edited_after_a_finished_run_shows_four_steps_not_started_and_the_publish_key() {
        use super::*;
        let mut done = Pipeline::default();
        done.state = [StepState::Done; 4];
        done.entry_id = "0xab".into();
        assert_eq!(publish_card(Subject::Publish(3), &done), ([StepState::Waiting; 4], CardKey::Publish));
        assert_eq!(publish_card(Subject::Published(2), &done), ([StepState::Done; 4], CardKey::None));
        assert_eq!(publish_card(Subject::Published(2), &Pipeline::default()), ([StepState::Done; 4], CardKey::None), "published, and the desktop started again");
        let mut midway = done.clone();
        midway.state[2] = StepState::Failed;
        midway.state[3] = StepState::Waiting;
        assert_eq!(publish_card(Subject::InFlight(3), &midway), (midway.state, CardKey::Step(2)));
        let mut failed_mint = Pipeline::default();
        failed_mint.state[0] = StepState::Failed;
        assert_eq!(publish_card(Subject::Publish(3), &failed_mint), (failed_mint.state, CardKey::Publish));
    }

    #[test]
    fn the_quote_field_family_is_exactly_what_the_registry_registers() {
        use super::field;
        let mut here: Vec<String> = vec![field::AUTO_ACCEPT.to_string(), field::TOKEN.to_string(), field::LAPSE_DEFAULT.to_string(), field::RULING_WINDOW.to_string(), field::OFFER_WINDOW.to_string()];
        for fam in [
            &field::FEE_UNIT,
            &field::FEED_TOKEN,
            &field::FEED_UNIT,
            &field::MAX_STALE,
            &field::PREMIUM,
            &field::FEE_FIXED,
            &field::FEE_BPS,
            &field::FEE_MIN,
            &field::FEE_MAX,
            &field::AMOUNT_CAP,
        ] {
            here.extend(fam.iter().map(|x| (*x).to_string()));
        }
        here.sort();
        let mut registered = galeed::literals::of_role(galeed::literals::ROLE_QUOTE_FIELD);
        registered.sort();
        assert!(!registered.is_empty(), "登记簿里一枚 quote-field 也读不出:册读不动即整条判据落空");
        assert_eq!(here, registered, "报价字段表与家族登记簿对不上");
    }

    use super::*;

    const TYPE15: &str = "(address token,uint16 premiumBps,address feeUnit,address feedToken,address feedUnit,uint32 maxStale,uint256 feeFixed,uint16 feeBps,uint256 feeMin,uint256 feeMax,uint256 amountCap,uint32 rulingWindow,uint32 offerWindow,uint8 lapseDefault,bool autoAccept)";
    const ZERO: &str = "0x0000000000000000000000000000000000000000";
    const TOKEN: &str = "0x1111111111111111111111111111111111111111";
    const UNIT: &str = "0x2222222222222222222222222222222222222222";
    const FEED: &str = "0x3333333333333333333333333333333333333333";

    fn quote(fee_unit: &str) -> Quote {
        let mut q = Quote::blank("31337:0xabc", TYPE15);
        let names: Vec<String> = q.fields().into_iter().map(|(_, n)| n).collect();
        for (i, n) in names.iter().enumerate() {
            q.cells[i] = match n.as_str() {
                "token" => TOKEN.to_string(),
                "feeUnit" => fee_unit.to_string(),
                "feedToken" | "feedUnit" => ZERO.to_string(),
                "autoAccept" => "false".to_string(),
                _ => "0".to_string(),
            };
        }
        q
    }

    fn ix(q: &Quote, n: &str) -> usize {
        q.fields().iter().position(|(_, f)| f == n).unwrap()
    }

    #[test]
    fn the_two_forms_are_decided_by_the_reference_token_cell_alone() {
        assert_eq!(quote(ZERO).form(), Form::Direct, "参考币为零即直填形");
        assert_eq!(quote(UNIT).form(), Form::Converted, "参考币非零即折算形");
        let no_cell = Quote::blank("k", "(bool autoAccept)");
        assert_eq!(no_cell.form(), Form::None, "类型串里没有那一格即无形可分");
        assert!(quote(ZERO).has_token_cell(), "这一串有结算币那一格,故不出「不带币一份通吃」");
        assert!(!no_cell.has_token_cell());
    }

    #[test]
    fn copying_to_another_token_splits_by_form() {
        let mut c = quote(UNIT);
        let i = ix(&c, "feeFixed");
        c.cells[i] = "200".into();
        let copied = c.copy_for(UNIT, FEED, "31337:0xabc:0x2");
        assert_eq!(copied.cell(&[field::TOKEN]), Some(UNIT));
        assert_eq!(copied.cell(&field::FEED_TOKEN), Some(FEED));
        assert_eq!(copied.cell(&field::FEE_FIXED), Some("200"), "折算形照抄绝对数");

        let mut d = quote(ZERO);
        let (a, b) = (ix(&d, "feeFixed"), ix(&d, "feeBps"));
        d.cells[a] = "200".into();
        d.cells[b] = "150".into();
        let copied = d.copy_for(UNIT, FEED, "31337:0xabc:0x2");
        assert_eq!(copied.cell(&field::FEE_FIXED), Some(""), "直填形绝对格留空等判官填");
        assert_eq!(copied.cell(&field::FEE_BPS), Some("150"), "比例与币无关,照抄");
    }

    #[test]
    fn the_quote_keys_are_the_four_shapes_and_address_beats_code() {
        assert_eq!(quote_key(1, "0xaa", Some("0xbb")), "1:0xaa:0xbb");
        assert_eq!(quote_key(1, "0xaa", None), "1:0xaa");
        let qs = vec![
            Quote { key: quote_key(1, "0xcode", Some("0xtok")), ..Quote::default() },
            Quote { key: quote_key(1, "0xaddr", None), ..Quote::default() },
        ];
        assert_eq!(pick(&qs, 1, "0xaddr", "0xcode", "0xtok", "").map(|q| q.key.as_str()), Some("1:0xaddr"), "地址先于码");
    }

    #[test]
    fn a_standard_that_narrows_to_the_token_key_never_falls_back_to_the_tokenless_one() {
        let code = format!("0x{}", "c".repeat(64));
        let token = format!("0x{}", "b".repeat(40));
        let qs = vec![Quote { key: quote_key(1, &code, None), ..Quote::default() }];
        assert!(pick(&qs, 1, "0xaddr", &code, &token, "").is_some());
        assert!(pick(&qs, 1, "0xaddr", &code, &token, galeed_cli::v3::QUOTE_KEYS_TOKEN).is_none());
        let with = vec![Quote { key: quote_key(1, &code, Some(&token)), ..Quote::default() }];
        assert!(pick(&with, 1, "0xaddr", &code, &token, galeed_cli::v3::QUOTE_KEYS_TOKEN).is_some());
        assert!(pick(&with, 1, "0xaddr", &code, &token, "TOKEN").is_none());
    }

    #[test]
    fn a_quote_encodes_one_word_per_column_and_names_the_bad_cell() {
        let q = quote(ZERO);
        assert_eq!(q.encode().map(|b| b.len()), Ok(15 * 32), "十五栏恰十五个字");
        let mut bad = q.clone();
        let i = ix(&bad, "feeBps");
        bad.cells[i] = "不是数".into();
        assert_eq!(bad.encode(), Err(i), "说得出是第几格,不猜一个零填进去");
    }

    #[test]
    fn an_unlimited_acceptance_never_writes_a_zero_cap() {
        let a = Acceptance { mode: galeed_cli::names::MODE_VENUE.to_string(), max_open: None };
        assert_eq!(a.value().get(member::MAX_OPEN), None, "无上限即不写那一格");
        let b = Acceptance { mode: galeed_cli::names::MODE_DESK.to_string(), max_open: Some(0) };
        assert_eq!(b.value().get(member::MAX_OPEN), Some(&Value::Int(0)), "填零就是零:一件也不接");
        assert_eq!(modes().len(), 3);
    }

    #[test]
    fn the_view_block_checks_the_two_contract_rules() {
        let one = |role: &str, returns: &str, at: usize| ViewDecl {
            function: "f".into(),
            input: "caseId,seat".into(),
            returns: returns.into(),
            label: "l".into(),
            role: role.into(),
            at,
            target: "venue".into(),
        };
        assert!(check_views(&[one("rateAt", "(uint256 a)", 0)]).is_empty());
        let two = vec![one("amountCap", "(uint256 a)", 0), one("amountCap", "(uint256 b)", 0)];
        assert_eq!(check_views(&two), vec![(1, ERR_ROLE_TWICE)]);
        let mut fee_two = vec![one("rateAt", "(uint256 a)", 0), one("rateAt", "(uint256 b)", 0)];
        fee_two[1].target = "book".into();
        assert_eq!(check_views(&fee_two), vec![(1, ERR_ROLE_TWICE)], "别的角色不分目标,一项里至多一条");
        let prices = vec![one("price", "(uint256 a)", 0), one("price", "(uint256 b)", 0)];
        assert!(check_views(&prices).is_empty(), "一条视图可一次返回两个价,`price` 不设此限");
        assert_eq!(check_views(&[one("rateAt", "(bool a)", 0)]), vec![(0, ERR_ROLE_TYPE)]);
        assert_eq!(check_views(&[one("litigationFee", "(uint256 a)", 0)]), vec![(0, ERR_ROLE)], "诉讼费出自场所视图,声明视图角色已退役");
        assert_eq!(check_views(&[one("none", "(uint256 a)", 3)]), vec![(0, ERR_AT)]);
        assert_eq!(check_views(&[one("不是角色", "(uint256 a)", 0)]), vec![(0, ERR_ROLE)]);
        assert!(!ROLES.contains(&"dues"), "会费不是视图角色(会费已移出产品)");
        assert_eq!(check_views(&[one("dues", "(uint16 bps,address payout)", 0)]), vec![(0, ERR_ROLE)], "`dues` 是未知角色,具名拒");
        let chinese = ViewDecl { label: "本案标的上限".into(), ..one("amountCap", "(uint256 a)", 0) };
        assert_eq!(check_views(&[chinese]), vec![(0, ERR_CHARSET)]);
    }

    #[test]
    fn the_action_block_refuses_a_type_string_it_cannot_read() {
        let a = ActionDecl { function: "f".into(), inputs: "(bytes32 caseId)".into(), target: "book".into(), label: "l".into() };
        assert!(check_actions(std::slice::from_ref(&a)).is_empty());
        assert_eq!(check_actions(&[ActionDecl { inputs: "bytes32 caseId".into(), ..a.clone() }]), vec![(0, ERR_INPUTS)]);
        assert_eq!(check_actions(&[ActionDecl { target: "别处".into(), ..a.clone() }]), vec![(0, ERR_TARGET)]);
        assert_eq!(check_actions(&[ActionDecl { function: "  ".into(), ..a }]), vec![(0, ERR_FUNCTION)]);
    }

    #[test]
    fn the_body_digest_is_the_canonical_sha256_of_the_very_bytes() {
        let text = "约法正文\n";
        assert_eq!(text_sha256(text), galeed::hexform::encode(&galeed::cryptox::sha256(text.as_bytes())));
        assert_eq!(text_sha256("").len(), 66, "空正文也有一枚摘要(空不是「没有」)");
        assert_eq!(char_count("约法正文"), 4);
    }

    #[test]
    fn the_preview_and_the_bytes_to_be_published_come_from_one_source() {
        let mut d = Draft { version: 2, text_md: "正文".into(), ..Draft::default() };
        d.items.push(Item { chain_id: 31337, contract: "0xabc".into(), code_hash: "0xdd".into(), ..Item::default() });
        let heads = ScrollHeads { judge: "席", venues: "场所", fees: "收费", data: "数据", verifiers: "验证人", text: "正文", digest: "摘要" };
        let scroll = d.scroll("0xjudge", &heads);
        let body = d.body();
        let venues = json::canonical_text(body.get(member::VENUES).unwrap());
        assert!(scroll.iter().any(|(h, b)| h == "场所" && b.contains(&venues)), "整卷那一节与体里那一格是同一份字节");
        let digest = body.get(member::TEXT_SHA256).and_then(Value::as_str).unwrap().to_string();
        assert!(scroll.iter().any(|(h, b)| h == "摘要" && b.contains(&digest)));
    }

    #[test]
    fn the_document_is_built_by_the_one_writer_and_carries_the_card_cells_given() {
        let card = Card { name: "某判官".into(), home: "https://j.example".into(), note_md: "  ".into() };
        let root = "0x1111111111111111111111111111111111111111";
        let bytes = judge_doc(root, 9, &format!("0x{}", "ee".repeat(32)), root, Value::Obj(vec![]), &card).unwrap();
        let doc = galeed::json::read_open(&bytes).expect("文档读得开");
        assert_eq!(doc.get(doc::NAME).and_then(Value::as_str), Some("某判官"));
        assert_eq!(doc.get(doc::HOME).and_then(Value::as_str), Some("https://j.example"));
        assert!(doc.get(doc::NOTE_MD).is_none());
        let basis = galeed_cli::basisgen::merge(&[galeed_cli::basisgen::reader_window(1, root, &[root.to_string()], 0)], &std::collections::BTreeMap::from([(1u64, 100u64)]));
        let whole = judge_doc(root, 9, &format!("0x{}", "ee".repeat(32)), root, basis, &card).unwrap();
        match galeed_roster::decode(&galeed_roster::Publication::of(root, 0, 0, &whole)) {
            Ok(galeed_roster::Doc::Judge(d)) => assert!(d.unknown_fields.is_empty(), "nothing beyond §3a's table: {:?}", d.unknown_fields),
            other => panic!("a §3a judge document: {other:?}"),
        }
        assert_eq!(doc.get(doc::KIND).and_then(Value::as_str), Some(doc::KIND_JUDGE));
        assert!(doc.get(galeed_roster::key::QUOTES).is_none() && doc.get(galeed_roster::key::TEXT_MD).is_none(), "文档不带报价与正文");
    }

    #[test]
    fn the_cross_check_compares_the_entry_the_document_offers() {
        let cur = Version { entry_id: "0xe".into(), seq: 1, version: 1, text_sha256: "0xt".into(), track: "personal".into(), body: Value::Null };
        let make = |entry: &str| galeed_roster::JudgeDoc { judge: "0x1".into(), issued: 1, entry_id: entry.into(), root: "0x1".into(), basis: Value::Null, name: None, home: None, note_md: None, unknown_fields: Vec::new(), raw: Value::Null };
        assert_eq!(cross_check(Some(&make("0xe")), Some(&cur), &Copies::default()).says, None);
        assert_eq!(cross_check(Some(&make("0xE")), Some(&cur), &Copies::default()).says, None, "case of the hex is no difference");
        assert_eq!(cross_check(Some(&make("0xother")), Some(&cur), &Copies::default()).says, Some(CROSS_ENTRY));
        assert_eq!(cross_check(None, Some(&cur), &Copies::default()).says, Some(CROSS_NO_DOC));
        assert_eq!(cross_check(Some(&make("0xe")), None, &Copies::default()).says, Some(CROSS_NO_VERSION));
        assert_eq!(cross_check(Some(&make("0xe")), None, &Copies { kept: vec!["0xe".to_string()], followed: true }).says, Some(CROSS_GUILD_TRACK), "a member's document names its guild copy");
        let left = cross_check(Some(&make("0xe")), None, &Copies { kept: vec!["0xe".to_string()], followed: false });
        assert_eq!((left.says, left.owed), (Some(CROSS_GUILD_TRACK), false), "victim: a judge who left a guild and is told the ledger lacks a version it holds");
        assert!(!cross_check(None, None, &Copies { kept: vec!["0xe".to_string()], followed: false }).owed, "a guild left owes no document");
    }

    #[test]
    fn a_kept_document_that_does_not_read_is_never_none() {
        let d = std::env::temp_dir().join(format!("galeed-read-doc-{}", std::process::id()));
        let addr = "0x2222222222222222222222222222222222222222";
        let at = doc_path(&d, addr).expect("place");
        assert_eq!(read_doc(&d, addr), Ok(None), "nothing kept is no document");
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, br#"{"amanah":{"entry_id":"0xe"},"textSha256":"0xt"}"#).unwrap();
        assert!(read_doc(&d, addr).is_err_and(|e| e.starts_with(R_DOC_OLD_FORM)), "an old form is refused by name");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_card_published_again_keeps_the_entry_its_document_offers() {
        let d = std::env::temp_dir().join(format!("galeed-card-again-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let judge = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";
        galeed_store::identity::bed(&d, judge).unwrap();
        assert_eq!(crate::publish::republish_entry(&d, judge), Ok(None), "none kept: the latest version, the publishing steps' first document");
        let basis = galeed_cli::basisgen::merge(&[galeed_cli::basisgen::reader_window(1, "0x00000000000000000000000000000000000000aa", &[judge.to_string()], 0)], &std::collections::BTreeMap::from([(1u64, 100u64)]));
        let card = Card { name: "陈判官".into(), home: String::new(), note_md: "联络:signal @chen".into() };
        let entry = format!("0x{}", "ab".repeat(32));
        let bytes = judge_doc(judge, 1_790_000_000, &entry, judge, basis, &card).unwrap();
        keep_doc(&d, judge, &entry, &bytes).unwrap();
        card.write(&d, judge, &Card::default()).unwrap();
        assert_eq!(crate::publish::republish_entry(&d, judge), Ok(Some(entry.clone())), "the entry the kept document offers");
        assert!(!doc_stale_at(&d, judge, None).contains(&STALE_CARD), "the card as published");
        Card { note_md: "联络:email chen@example.org".into(), ..card.clone() }.write(&d, judge, &card).unwrap();
        assert!(doc_stale_at(&d, judge, None).contains(&STALE_CARD), "one cell changed: published again");
        assert!(!doc_stale_at(&d, judge, None).contains(&crate::ledger::LINEAGE_UNREAD), "a ledger that reads");
        assert!(crate::resolve::offered_here(&d, judge).is_ok_and(|o| o.contains(&entry)), "the kept document's offer");
        let led = galeed_store::places::ledger_dir(&d, judge).unwrap();
        let _ = std::fs::remove_dir_all(&led);
        std::fs::write(&led, b"a file where the ledger folder stands").unwrap();
        assert!(doc_stale_at(&d, judge, None).contains(&crate::ledger::LINEAGE_UNREAD), "the lineage unread, said");
        assert!(crate::resolve::offered_here(&d, judge).is_err_and(|e| e.starts_with(crate::ledger::LINEAGE_UNREAD)), "no offer judged by one key");
        std::fs::remove_file(&led).unwrap();
        let at = doc_path(&d, judge).unwrap();
        std::fs::write(&at, br#"{"amanah":{"entry_id":"0xe"}}"#).unwrap();
        assert!(crate::publish::republish_entry(&d, judge).is_err_and(|e| e.starts_with(R_DOC_OLD_FORM)), "an old form refuses by name");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_publication_that_stopped_is_found_where_it_stopped() {
        let v = Version { entry_id: "0xe1".into(), seq: 3, version: 1, text_sha256: String::new(), track: galeed_cli::names::TRACK_PERSONAL.into(), body: Value::Null };
        let d = Draft::default();
        let p = resumed(Some(&v), true, false, &[], &d).expect("铸了未发完即在途");
        assert_eq!((p.state, p.entry_id.as_str(), p.next()), ([StepState::Done, StepState::Waiting, StepState::Waiting, StepState::Waiting], "0xe1", Some(1)));
        let ok = Value::Obj(vec![(galeed_cli::names::K_JUDGMENT.to_string(), Value::Obj(vec![(galeed_cli::names::K_OK.to_string(), Value::Bool(true))]))]);
        let p = resumed(Some(&v), true, false, std::slice::from_ref(&ok), &d).expect("锚证在即锚已成");
        assert_eq!(p.next(), Some(2), "下一步是生成判官文件,不再铸");
        let bad = Value::Obj(vec![(galeed_cli::names::K_JUDGMENT.to_string(), Value::Obj(vec![(galeed_cli::names::K_OK.to_string(), Value::Bool(false))]))]);
        assert_eq!(resumed(Some(&v), true, false, &[bad], &d).map(|p| p.next()), Some(Some(1)), "锚证不成立即重锚");
        assert_eq!(resumed(Some(&v), true, true, &[], &d), None, "已发布即无在途");
        assert_eq!(resumed(Some(&v), false, false, &[], &d), None, "草稿改过即无在途");
        assert_eq!(resumed(None, true, false, &[], &d), None);
    }

    #[test]
    fn a_published_quote_reads_by_the_venues_type_whatever_the_draft_holds() {
        let key = format!("1:0x{}", "ab".repeat(20));
        let quotes = Value::Obj(vec![(key.clone(), Value::Str(format!("0x{:064x}", 5)))]);
        let got = quotes_typed(&quotes, "(uint256 premiumBps)");
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].key.as_str(), got[0].cells.clone()), (key.as_str(), vec!["5".to_string()]));
        assert!(quotes_of(&quotes, &[]).is_empty(), "按草稿的类型读,草稿没有这个键即读不出");
        assert!(quotes_typed(&quotes, "(uint256 a,uint256 b)").is_empty(), "字节不合类型即不读");
    }

    #[test]
    fn the_lapse_cell_reads_as_one_of_two_or_as_it_is() {
        use crate::lang::{fill1, t, Key};
        assert_eq!(lapse_words("0"), t(Key::LapseFirst));
        assert_eq!(lapse_words(" 2 "), t(Key::LapseLast));
        assert_eq!(lapse_words("7"), fill1(Key::LapseOutside, "7"));
        assert_eq!(lapse_words("1"), t(Key::LapseHalf), "1 is the half");
        let ty = "(uint8 lapseDefault,bool autoAccept)";
        let mut q = Quote::blank("1:0xdd:0xt", ty);
        let at = q.fields().iter().position(|(_, n)| n == field::LAPSE_DEFAULT).expect("the type has the cell");
        q.cells[at] = "2".into();
        assert_eq!(q.lapse(), Some("2"));
        assert_eq!(Quote::blank("1:0xdd:0xt", "(bool autoAccept)").lapse(), None, "a type without the cell has none");
        let draft = Draft { quotes: vec![q], ..Draft::default() };
        let heads = ScrollHeads { judge: "j", venues: "v", fees: "f", data: "d", verifiers: "b", text: "t", digest: "h" };
        let scroll = draft.scroll("0xj", &heads);
        assert!(scroll.iter().any(|(head, body)| head == "f" && body.contains(&lapse_words("2"))), "the preview's fees say it in the same words: {scroll:?}");
    }

    #[test]
    fn the_four_steps_never_restart_from_the_top() {
        let mut p = Pipeline::default();
        assert_eq!(p.next(), Some(0));
        p.state[0] = StepState::Done;
        assert_eq!(p.next(), Some(1), "铸成了就从锚接着走,不从头再铸一条");
        p.state[1] = StepState::Failed;
        assert_eq!(p.next(), Some(1), "败了在原地重试");
        p.state = [StepState::Done; 4];
        assert_eq!(p.next(), None);
        assert!(p.done());
        assert_eq!(STEPS.len(), 4);
    }

    #[test]
    fn a_quote_read_back_has_a_cell_for_every_column() {
        let v = Value::Obj(vec![
            (member::CELLS.to_string(), Value::Arr(vec![Value::Str(TOKEN.into())])),
            (member::TYPE_STRING.to_string(), Value::Str(TYPE15.into())),
        ]);
        let q = draft::quote_of("31337:0xabc", &v);
        assert_eq!((q.cells.len(), q.fields().len(), q.cells[0].as_str()), (15, 15, TOKEN));
        assert_eq!(q.cells[14], "false");
    }

    #[test]
    fn a_direct_form_warns_when_the_token_less_share_carries_absolute_numbers() {
        let mut d = quote(ZERO);
        let i = ix(&d, "feeFixed");
        d.cells[i] = "200".into();
        assert!(d.direct_warns(true), "直填形且不带币那一份绝对格非零即警示");
        assert!(!d.direct_warns(false), "带币的那几份无此问题");
        assert!(!quote(UNIT).direct_warns(true), "折算形无此警示");
    }

    #[test]
    fn the_next_version_is_one_past_the_highest_personal_and_an_unchanged_draft_is_its_version() {
        let v = |n: u64, track: &str| Version { entry_id: format!("0x{n}"), seq: n, version: n, text_sha256: String::new(), track: track.into(), body: Value::Null };
        assert_eq!(next_version(&[]), 1);
        assert_eq!(next_version(&[v(0, "personal"), v(3, "personal"), v(9, "galeed:guild:1:0xg")]), 4, "guild tracks are not this seat's numbering");
        let draft = Draft { text_md: "甲".into(), ..Draft::default() };
        let published = Version { body: Draft { version: 4, ..draft.clone() }.body_with(&[]), ..v(4, "personal") };
        assert!(unchanged(&published, &draft, &[]), "only the number differs");
        assert!(!unchanged(&published, &Draft { text_md: "乙".into(), ..draft }, &[]), "the text changed");
    }

    #[test]
    fn the_card_is_about_the_version_in_flight() {
        let v = |n: u64| Version { entry_id: format!("0x{n}"), seq: n, version: n, text_sha256: String::new(), track: "personal".into(), body: Value::Null };
        let history = vec![v(1), v(2)];
        let mut p = Pipeline::default();
        assert_eq!(subject(&history, &p, false, |_| true), Subject::Publish(3), "no publication: the next");
        assert_eq!(subject(&history, &p, true, |_| true), Subject::Published(2), "not started, the draft is the published latest");
        p.state[0] = StepState::Done;
        p.entry_id = "0x2".into();
        assert_eq!(subject(&history, &p, false, |_| true), Subject::InFlight(2), "minted: the version minted, not the next");
        assert_eq!(subject(&history[..1], &p, false, |_| true), Subject::InFlight(2), "the history not read again: the number the mint took");
        p.state = [StepState::Done; 4];
        assert_eq!(subject(&history, &p, false, |_| true), Subject::Published(2), "finished, the draft unchanged");
        assert_eq!(subject(&history, &p, false, |_| false), Subject::Publish(3), "finished, the draft changed since");
    }

    #[test]
    fn the_studio_face_shows_only_the_personal_track() {
        let personal_body = Value::Obj(vec![(member::TRACK.to_string(), Value::Obj(vec![(member::KIND.to_string(), Value::Str("personal".into()))]))]);
        let guild_body = Value::Obj(vec![(
            member::TRACK.to_string(),
            Value::Obj(vec![(member::KIND.to_string(), Value::Str("guild".into())), (galeed_cli::names::T_POINTER.to_string(), Value::Str("galeed:guild:1:0xg".into()))]),
        )]);
        assert_eq!(track_in(&personal_body), "personal");
        assert_eq!(track_in(&guild_body), "galeed:guild:1:0xg");
        assert_eq!(track_in(&Value::Obj(vec![])), "personal", "没有 `track` 的旧条目照旧算个人轨");
    }

    #[test]
    fn a_draft_round_trips_and_refuses_a_version_it_does_not_know() {
        let d = std::env::temp_dir().join(format!("galeed-draft-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let a = "0x1111111111111111111111111111111111111111";
        galeed_store::identity::bed(&d, a).unwrap();
        let mut draft = Draft { version: 3, text_md: "正文".into(), name: "某席".into(), ..Draft::default() };
        draft.items.push(Item { chain_id: 31337, code_hash: "0xdd".into(), standard: true, from_block: 7, ..Item::default() });
        draft.quotes.push(Quote::blank("31337:0xdd:0xt", "(bool autoAccept)"));
        draft.write(&d, a).unwrap();
        crate::endpoints::write(&d, a, &crate::endpoints::table(galeed_cli::chain::first().id, &["https://node.example".to_string()], None)).unwrap();
        let home = crate::endpoints::home_chain(&d, a).expect("the seat's chain");
        assert_eq!(Draft::read(&d, a).map(|r| r.anchor_chain_id), Some(home));
        draft.anchor_chain_id = home;
        draft.write(&d, a).unwrap();
        assert_eq!(Draft::read(&d, a).as_ref(), Some(&draft));
        let p = Draft::path(&d, a).unwrap();
        std::fs::write(&p, json::canonical(&Value::Obj(vec![(galeed_store::places::KEY_FORMAT_VERSION.to_string(), Value::Int(99))])).unwrap()).unwrap();
        assert!(Draft::read(&d, a).is_none(), "版本认不得即整档拒读");
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn a_left_guild_track_is_not_followed_but_is_listed_as_left() {
        let v = |id: &str, seq: u64, track: &str| Version { entry_id: id.into(), seq, version: 1, text_sha256: String::new(), track: track.into(), body: Value::Null };
        let g = "galeed:guild:1:0x00000000000000000000000000000000000000ab";
        let leave = crate::ledger::Row {
            entry_id: "0xl".into(),
            kind: galeed::body::ANNOTATION.into(),
            seq: 3,
            prev: None,
            lamp: crate::ledger::Lamp::Ok,
            bytes: format!("{{\"body\":{{\"{}\":\"{g}\"}}}}", galeed_cli::v7::B_LEFT_GUILD).into_bytes(),
            anchor_tx: None,
            anchor_chain: None,
            included: false,
            proven: false,
            at: None,
        };
        let all = vec![v("0xp", 1, galeed_cli::names::TRACK_PERSONAL), v("0xg", 2, g)];
        let rows = vec![leave.clone()];
        assert_eq!(following(&all, &rows).iter().map(|x| x.entry_id.as_str()).collect::<Vec<_>>(), vec!["0xp"]);
        assert_eq!(left_tracks(&all, &rows).iter().map(|x| x.entry_id.as_str()).collect::<Vec<_>>(), vec!["0xg"]);
        let again = vec![v("0xp", 1, galeed_cli::names::TRACK_PERSONAL), v("0xg", 2, g), v("0xg2", 4, g)];
        assert_eq!(left_tracks(&again, &rows).iter().map(|x| x.entry_id.as_str()).collect::<Vec<_>>(), vec!["0xg"], "再入会那一版照常跟随");
    }

    #[test]
    fn one_venue_shares_one_set_of_prices_but_each_token_keeps_its_own_cells() {
        let z = "0x0000000000000000000000000000000000000000";
        let unit = "0x00000000000000000000000000000000000000aa";
        let q = |token: &str, fee_unit: &str, fixed: &str, feed: &str| Quote {
            key: format!("31337:0xdd:{token}"),
            type_string: TYPE15.into(),
            cells: [token, "100", fee_unit, feed, z, "3600", fixed, "50", "0", "0", "0", "86400", "3600", "0", "false"].iter().map(|x| x.to_string()).collect(),
        };
        let mut qs = vec![q("0x01", z, "7", z), q("0x02", z, "9", z), Quote { type_string: "(uint16 premiumBps)".into(), cells: vec!["1".into()], key: "x".into() }];
        qs[0].cells[1] = "250".into();
        share_prices(&mut qs, 0, &[0, 1, 2]);
        assert_eq!(qs[1].cells[1], "250", "待命费随领头一份");
        assert_eq!(qs[1].cells[0], "0x02", "结算币各自留");
        assert_eq!(qs[1].cells[6], "9", "直填形:绝对额按币各自留");
        assert_eq!(qs[2].cells, vec!["1".to_string()], "类型串不同的不动");
        let mut conv = vec![q("0x01", unit, "7", "0xf1"), q("0x02", unit, "9", "0xf2")];
        share_prices(&mut conv, 0, &[0, 1]);
        assert_eq!(conv[1].cells[6], "7", "折算形:绝对额一套");
        assert_eq!(conv[1].cells[3], "0xf2", "折算形:价源按币各自留");
    }

    #[test]
    fn a_quote_that_does_not_encode_or_has_a_zero_clock_blocks_publishing() {
        let cells = |ruling: &str, offer: &str| -> Vec<String> {
            let z = "0x0000000000000000000000000000000000000000";
            [z, "100", z, z, z, "3600", "0", "0", "0", "0", "0", ruling, offer, "0", "false"].iter().map(|x| x.to_string()).collect()
        };
        let good = Quote { key: "31337:0xdd:0xt".into(), type_string: TYPE15.into(), cells: cells("86400", "3600") };
        assert!(check_quote(&good).is_empty(), "整份可编、两时钟已设即放行");
        assert_eq!(check_quote(&Quote { cells: cells("0", "3600"), ..good.clone() }), vec![(11, ERR_QUOTE_CLOCK)]);
        assert_eq!(check_quote(&Quote { cells: cells("86400", ""), ..good.clone() }), vec![(12, ERR_QUOTE_CLOCK)], "空格即 0,未设置");
        let mut bad = good.clone();
        bad.cells[1] = "70000".into();
        assert_eq!(check_quote(&bad), vec![(1, ERR_QUOTE_BYTES)], "uint16 装不下 70000:第 2 格编不成");
        assert_eq!(check_quote(&Quote { type_string: "(uint16 a".into(), ..good.clone() }), vec![(0, ERR_QUOTE_BYTES)], "类型串读不动即编不成");
        let mut d = Draft::default();
        d.quotes.push(good.clone());
        d.quotes.push(Quote { cells: cells("86400", "0"), ..good });
        let b = publish_blockers(&d, true);
        assert_eq!(b, vec![Blocker { item: 1, block: BLOCK_QUOTES, row: 12, why: ERR_QUOTE_CLOCK }], "第二份报价的第 13 格拦发布");
    }
    #[test]
    fn submitters_are_written_per_item_read_per_item_and_a_bad_one_blocks() {
        let a = "0xAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
        let venue = Item { chain_id: 31337, contract: "0x5555555555555555555555555555555555555555".into(), code_hash: "0xdd".into(), submitters: vec![a.into()], ..Item::default() };
        let other = Item { chain_id: 31337, contract: "0x6666666666666666666666666666666666666666".into(), code_hash: "0xdd".into(), submitters: vec!["0xbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into()], ..Item::default() };
        let body = Value::Obj(vec![(member::VENUES.to_string(), Value::Arr(vec![venue.value(), other.value(), Item { submitters: vec![], ..venue.clone() }.value()]))]);
        assert_eq!(declared_submitters(&body, 31337, "0x5555555555555555555555555555555555555555", "", false), vec![a.to_ascii_lowercase()]);
        assert!(declared_submitters(&body, 1, "0x5555555555555555555555555555555555555555", "", false).is_empty(), "别的链那一项不进");
        assert!(Item { submitters: vec![], ..venue.clone() }.value().get(member::SUBMITTERS).is_none(), "空即一格也不占");
        let mut d = Draft::default();
        d.items.push(Item { submitters: vec!["0x12".into()], ..venue });
        assert!(publish_blockers(&d, true).iter().any(|b| b.block == BLOCK_SUBMITTERS && b.why == ERR_SUBMITTER));
        assert_eq!(publish_blockers(&Draft::default(), false).first().map(|b| b.why), Some(ERR_NOT_ROOTED), "账本未建先拦");
        assert_eq!(submitters_typed(&format!("{a},")), vec![a.to_string()]);
        assert_eq!(submitters_typed(&format!("{a}, 0xbb")), vec![a.to_string(), "0xbb".to_string()]);
        assert!(submitters_typed(" , ").is_empty());
    }
}
