use crate::amanah;
use galeed::json::{self, Value};
use galeed_cli::names as n;
use galeed_cli::v4;
use galeed_chain::endpoints::Endpoints;
use galeed_cli::net::Net;
use galeed_roster as ro;
use std::path::{Path, PathBuf};

pub const DRAFT_FILE: &str = galeed_store::places::fixed::ROSTER_DRAFT;
pub const BOOK_FILE: &str = galeed_store::places::fixed::ROSTER_BOOK;
pub const CALLS_DIR: &str = galeed_store::places::fixed::ROSTER_CALLS;
pub const MEMBERS_DIR: &str = galeed_store::places::fixed::ROSTER_MEMBERS;
pub const LABELS_FILE: &str = galeed_store::places::fixed::ROSTER_LABELS;
pub const FORMAT_VERSION: u64 = 1;
pub const DRAFT_REFUSAL: &str = "roster-draft";
pub const REFUSALS: [&str; 4] = [n::R_DIFF_NOT_SEEN, n::R_BUILD, n::R_CODE_HASH, DRAFT_REFUSAL];

pub mod key {
    pub const NAME: &str = "name";
    pub const JUDGES: &str = "judges";
    pub const SINCE: &str = "since";
    pub const ADDR: &str = "addr";
    pub const VERIFIERS: &str = "verifiers";
    pub const PROTOCOLS: &str = "protocols";
    pub const TERMS_DRAFT: &str = "termsDraft";
    pub const CARRIED: &str = "carried";
    pub const CARRIED_QUOTES: &str = "carriedQuotes";
    pub const COVENANT_CARRIED: &str = "covenantCarried";
    pub const BENCH_CARRIED: &str = "benchCarried";
    pub const ROWS: &str = "rows";
    pub const HASH: &str = "amanahHash";
    pub const ROUTE: &str = "route";
    pub const TX: &str = "txHash";
    pub const STATE: &str = "state";
    pub const BLOCK: &str = "blockNumber";
    pub const CALLS: &str = "calls";
    pub const JUDGE_COUNT: &str = "judges";
}

pub const STATE_PENDING: &str = "pending";
pub const STATE_CONFIRMED: &str = "confirmed";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Judge {
    pub addr: String,
    pub since: String,
    pub carried: Vec<(String, Value)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Verifier {
    pub addr: String,
    pub name: String,
    pub protocols: String,
    pub carried: Vec<(String, Value)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub judges: Vec<Judge>,
    pub verifiers: Vec<Verifier>,
    pub protocols: String,
    pub terms_draft: amanah::Draft,
    pub carried: Vec<(String, Value)>,
    pub carried_quotes: Vec<(String, Value)>,
    pub covenant_carried: Vec<(String, Value)>,
    pub bench_carried: Vec<(String, Value)>,
}

impl Default for Draft {
    fn default() -> Draft {
        Draft {
            judges: Vec::new(),
            verifiers: Vec::new(),
            protocols: String::new(),
            terms_draft: amanah::Draft::default(),
            carried: Vec::new(),
            carried_quotes: Vec::new(),
            covenant_carried: Vec::new(),
            bench_carried: Vec::new(),
        }
    }
}

fn strs_of(text: &str) -> Vec<String> {
    text.split(|c: char| c == ',' || c.is_whitespace()).filter(|x| !x.is_empty()).map(str::to_string).collect()
}

fn obj_of(v: Option<&Value>) -> Vec<(String, Value)> {
    match v {
        Some(Value::Obj(m)) => m.clone(),
        _ => Vec::new(),
    }
}

pub fn written_address(typed: &str) -> String {
    amanah::canon_addr(typed)
}


impl Draft {
    pub fn move_listed(&mut self, listed: &str, to: &str) -> bool {
        let (from, to) = (written_address(listed), written_address(to));
        let Some(i) = self.judges.iter().position(|j| written_address(&j.addr) == from) else { return false };
        if from == to {
            return false;
        }
        if self.judges.iter().any(|j| written_address(&j.addr) == to) {
            self.judges.remove(i);
        } else {
            self.judges[i].addr = to;
        }
        true
    }

    pub fn path(data: &Path, guild: &str) -> Option<PathBuf> {
        galeed_store::places::papers_dir(data, guild).map(|p| p.join(DRAFT_FILE))
    }

    pub fn read(data: &Path, guild: &str) -> Option<Draft> {
        let path = Draft::path(data, guild)?;
        let v = match crate::kept::load(Some(&path)) {
            Ok(None) => return Some(Draft::default()),
            Ok(Some(v)) => v,
            Err(_) => return None,
        };
        if v.get(galeed_store::places::KEY_FORMAT_VERSION) != Some(&Value::Int(FORMAT_VERSION)) {
            return None;
        }
        Some(Draft::of(&v))
    }

    fn stored(&self) -> Value {
        Draft { carried: self.out_carried(), terms_draft: self.terms_draft.clone().by_acceptance().draft, ..self.clone() }.value()
    }

    pub fn same_stored(&self, other: &Draft) -> bool {
        self == other || self.stored() == other.stored()
    }

    pub fn write(&mut self, data: &Path, guild: &str) -> Result<(), String> {
        self.carried = self.out_carried();
        let path = Draft::path(data, guild).ok_or_else(|| guild.to_string())?;
        if let Some(parent) = path.parent() {
            galeed_store::local::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        crate::kept::load(Some(&path))?;
        let bytes = json::canonical(&self.value()).map_err(|t| t.name().to_string())?;
        galeed_store::local::write(&path, &bytes).map_err(|e| e.to_string())?;
        if let Some(v) = json::read_open(&bytes) {
            *self = Draft::of(&v);
        }
        Ok(())
    }

    pub fn value(&self) -> Value {
        let s = |x: &str| Value::Str(x.to_string());
        let mut m = vec![
            (galeed_store::places::KEY_FORMAT_VERSION.to_string(), Value::Int(FORMAT_VERSION)),
            (key::CARRIED.to_string(), Value::Obj(self.carried.clone())),
            (key::CARRIED_QUOTES.to_string(), Value::Obj(self.carried_quotes.clone())),
            (key::COVENANT_CARRIED.to_string(), Value::Obj(self.covenant_carried.clone())),
            (key::BENCH_CARRIED.to_string(), Value::Obj(self.bench_carried.clone())),
            (key::JUDGES.to_string(), Value::Arr(self.judges.iter().map(|j| Value::Obj(vec![(key::ADDR.to_string(), s(&j.addr)), (key::CARRIED.to_string(), Value::Obj(j.carried.clone())), (key::SINCE.to_string(), s(&j.since))])).collect())),
            (key::PROTOCOLS.to_string(), s(&self.protocols)),
            (key::TERMS_DRAFT.to_string(), self.terms_draft.value()),
            (
                key::VERIFIERS.to_string(),
                Value::Arr(self.verifiers.iter().map(|x| Value::Obj(vec![(key::ADDR.to_string(), s(&x.addr)), (key::CARRIED.to_string(), Value::Obj(x.carried.clone())), (key::NAME.to_string(), s(&x.name)), (key::PROTOCOLS.to_string(), s(&x.protocols))])).collect()),
            ),
        ];
        m.sort_by(|a, b| a.0.cmp(&b.0));
        Value::Obj(m)
    }

    pub fn of(v: &Value) -> Draft {
        let s = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let arr = |k: &str| match v.get(k) {
            Some(Value::Arr(a)) => a.clone(),
            _ => Vec::new(),
        };
        Draft {
            judges: arr(key::JUDGES).iter().map(|j| Judge { addr: s(j, key::ADDR), since: s(j, key::SINCE), carried: obj_of(j.get(key::CARRIED)) }).collect(),
            verifiers: arr(key::VERIFIERS).iter().map(|x| Verifier { addr: s(x, key::ADDR), name: s(x, key::NAME), protocols: s(x, key::PROTOCOLS), carried: obj_of(x.get(key::CARRIED)) }).collect(),
            protocols: s(v, key::PROTOCOLS),
            terms_draft: v.get(key::TERMS_DRAFT).map(amanah::Draft::of).unwrap_or_default(),
            carried: obj_of(v.get(key::CARRIED)),
            carried_quotes: obj_of(v.get(key::CARRIED_QUOTES)),
            covenant_carried: obj_of(v.get(key::COVENANT_CARRIED)),
            bench_carried: obj_of(v.get(key::BENCH_CARRIED)),
        }
    }

    pub fn covenant_venues(&self) -> Vec<Value> {
        self.terms_draft
            .items
            .iter()
            .filter(|i| !i.standard && !i.contract.trim().is_empty())
            .map(|i| {
                Value::Obj(vec![
                    (ro::key::CHAIN_ID.to_string(), Value::Int(i.chain_id)),
                    (ro::key::CODE_HASH.to_string(), Value::Str(amanah::canon_addr(&i.code_hash))),
                    (ro::key::CONTRACT.to_string(), Value::Str(amanah::canon_addr(&i.contract))),
                ])
            })
            .collect()
    }

    pub fn covenant_quotes(&self) -> Option<Value> {
        let mut quotes = amanah::quote_rows(&self.terms_draft.quotes);
        for (k, q) in &self.carried_quotes {
            if !quotes.iter().any(|(have, _)| have == k) {
                quotes.push((k.clone(), q.clone()));
            }
        }
        quotes.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
        (!quotes.is_empty()).then(|| terms_quotes(quotes))
    }

    pub fn covenant_bytes(&self, guild: &str, chain: u64, issued: u64) -> Result<Vec<u8>, String> {
        let guild = written_address(guild);
        let d = &self.terms_draft;
        let bytes = v4::covenant_doc(&guild, chain, issued, d.version, &d.text_md, self.covenant_venues(), self.covenant_quotes()).map_err(|t| t.name().to_string())?;
        let bytes = match json::read_open(&bytes) {
            Some(Value::Obj(mut m)) if !self.covenant_carried.is_empty() => {
                carry(&mut m, &self.covenant_carried);
                m.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
                json::canonical(&Value::Obj(m)).map_err(|t| t.name().to_string())?
            }
            _ => bytes,
        };
        match v4::covenant_refusal(&bytes, &guild, chain) {
            Some(token) => Err(token.to_string()),
            None => Ok(bytes),
        }
    }

    pub fn is_covenant(&self, current: &ro::Covenant, chain: u64) -> bool {
        self.covenant_bytes(&current.guild, chain, current.issued).ok().and_then(|b| json::read_open(&b)).is_some_and(|v| v == current.raw)
    }

    pub fn version_to_send(&self, now: Option<&ro::Covenant>, chain: u64) -> u64 {
        let held = self.terms_draft.version;
        match now {
            None => held.max(1),
            Some(c) if held > c.version || self.is_covenant(c, chain) => held,
            Some(c) => c.version.saturating_add(1),
        }
    }

    pub fn covenant_word(&self) -> String {
        ro::text_word(&self.terms_draft.text_md)
    }

    pub fn adopt_covenant(&mut self, c: &ro::Covenant) {
        let d = &mut self.terms_draft;
        d.version = c.version;
        d.text_md = c.text_md.clone();
        let quotes = c.quotes.clone().unwrap_or(Value::Obj(Vec::new()));
        let standard = standards_of(&quotes, &d.items);
        d.items = c
            .venues
            .iter()
            .flatten()
            .map(|v| amanah::Item { chain_id: v.chain_id, contract: v.contract.clone(), code_hash: v.code_hash.clone(), ..amanah::Item::default() })
            .chain(standard)
            .collect();
        self.carried_quotes = obj_of(Some(&quotes));
        d.quotes = amanah::quotes_of(&quotes, &d.quotes);
        self.type_quotes();
        self.covenant_carried = c.unknown_fields.iter().filter_map(|k| c.raw.get(k).map(|v| (k.clone(), v.clone()))).collect();
    }

    pub fn type_quotes(&mut self) {
        let d = &mut self.terms_draft;
        let mut left = Vec::new();
        for (key, v) in std::mem::take(&mut self.carried_quotes) {
            if d.quotes.iter().any(|q| q.key == key) {
                continue;
            }
            let read = quote_type_of(&key, &d.quotes).and_then(|ty| {
                let one = amanah::quotes_typed(&Value::Obj(vec![(key.clone(), v.clone())]), &ty).pop()?;
                let same = one.encode().ok().map(|b| galeed::hexform::encode(&b)) == v.as_str().map(str::to_ascii_lowercase);
                same.then_some(one)
            });
            match read {
                Some(q) => {
                    let bare = venue_part(&q.key).to_string();
                    d.quotes.retain(|x| !(x.key.eq_ignore_ascii_case(&bare) && crate::deskcore::studio::is_blank(x)));
                    d.quotes.push(q);
                }
                None => left.push((key, v)),
            }
        }
        self.carried_quotes = left;
    }

    pub fn doc(&self, guild: &str, chain: u64, issued: u64) -> Value {
        let s = |x: &str| Value::Str(x.to_string());
        let mut m: Vec<(String, Value)> = vec![
            (ro::key::KIND.to_string(), s(ro::KIND_ROSTER)),
            (ro::key::GUILD.to_string(), s(&written_address(guild))),
            (ro::key::CHAIN_ID.to_string(), Value::Int(chain)),
            (ro::key::ISSUED.to_string(), Value::Int(issued)),
            (ro::key::JUDGES.to_string(), Value::Arr(self.judges.iter().map(judge_value).collect())),
        ];
        if !self.verifiers.is_empty() || !self.protocols.trim().is_empty() {
            m.push((ro::key::BENCH.to_string(), self.bench_value()));
        }
        carry(&mut m, &self.out_carried());
        m.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
        Value::Obj(m)
    }

    fn out_carried(&self) -> Vec<(String, Value)> {
        let listed: Vec<String> = self.judges.iter().map(|j| written_address(&j.addr)).collect();
        self.carried
            .iter()
            .filter_map(|(k, v)| match (k.as_str(), v) {
                (crate::complaints::REMOVALS_MEMBER, Value::Obj(rows)) => {
                    let left: Vec<(String, Value)> = rows.iter().filter(|(row, _)| !listed.contains(&written_address(row))).cloned().collect();
                    (!left.is_empty()).then(|| (k.clone(), Value::Obj(left)))
                }
                _ => Some((k.clone(), v.clone())),
            })
            .collect()
    }

    fn bench_value(&self) -> Value {
        let verifiers = self
            .verifiers
            .iter()
            .map(|x| {
                if x.name.trim().is_empty() && x.carried.is_empty() {
                    Value::Str(written_address(&x.addr))
                } else {
                    let mut m = vec![(ro::key::ADDR.to_string(), Value::Str(written_address(&x.addr)))];
                    if !x.name.trim().is_empty() {
                        m.push((ro::key::NAME.to_string(), Value::Str(x.name.clone())));
                        m.push((ro::key::PROTOCOLS.to_string(), Value::Arr(strs_of(&x.protocols).into_iter().map(|p| Value::Str(p.to_lowercase())).collect())));
                    }
                    carried_obj(m, &x.carried)
                }
            })
            .collect();
        carried_obj(
            vec![
                (ro::key::PROTOCOLS.to_string(), Value::Arr(strs_of(&self.protocols).into_iter().map(|p| Value::Str(p.to_lowercase())).collect())),
                (ro::key::VERIFIERS.to_string(), Value::Arr(verifiers)),
            ],
            &self.bench_carried,
        )
    }

    pub fn adopt(&mut self, r: &ro::Roster) {
        galeed::marks::mark(galeed::marks::Feature::G1);
        let raw = &r.raw;
        self.judges = match raw.get(ro::key::JUDGES) {
            Some(Value::Arr(a)) => a
                .iter()
                .map(|e| match e {
                    Value::Obj(_) => Judge {
                        addr: e.get(ro::key::ADDR).and_then(Value::as_str).unwrap_or_default().to_string(),
                        since: match e.get(key::SINCE) {
                            Some(Value::Int(x)) => x.to_string(),
                            Some(Value::Str(x)) => x.clone(),
                            _ => String::new(),
                        },
                        carried: unknown_of(e, &[ro::key::ADDR, key::SINCE]),
                    },
                    other => Judge { addr: other.as_str().unwrap_or_default().to_string(), ..Judge::default() },
                })
                .collect(),
            _ => Vec::new(),
        };
        let bench = r.bench_view();
        self.verifiers = bench
            .as_ref()
            .map(|b| {
                b.verifiers
                    .iter()
                    .map(|v| {
                        let row = raw_verifiers(raw).into_iter().find(|r| r.get(ro::key::ADDR).and_then(Value::as_str).is_some_and(|a| a.eq_ignore_ascii_case(&v.addr)));
                        let carried = row.map(|r| unknown_of(&r, &[ro::key::ADDR, ro::key::NAME, ro::key::PROTOCOLS])).unwrap_or_default();
                        match &v.named {
                            Some((name, protocols)) => Verifier { addr: v.addr.clone(), name: name.clone(), protocols: protocols.join(" "), carried },
                            None => Verifier { addr: v.addr.clone(), carried, ..Verifier::default() },
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.bench_carried = raw.get(ro::key::BENCH).map(|b| unknown_of(b, &[ro::key::PROTOCOLS, ro::key::VERIFIERS])).unwrap_or_default();
        self.protocols = bench.map(|b| b.protocols.join(" ")).unwrap_or_default();
        self.carried = r.unknown_fields.iter().filter_map(|k| raw.get(k).map(|v| (k.clone(), v.clone()))).collect();
    }
}

fn judge_value(j: &Judge) -> Value {
    let addr = Value::Str(written_address(&j.addr));
    let since = match j.since.trim().parse::<u64>() {
        Ok(since) => Some(Value::Int(since)),
        Err(_) if j.since.trim().is_empty() => None,
        Err(_) => Some(Value::Str(j.since.trim().to_string())),
    };
    if since.is_none() && j.carried.is_empty() {
        return addr;
    }
    let mut m = vec![(ro::key::ADDR.to_string(), addr)];
    m.extend(since.map(|s| (key::SINCE.to_string(), s)));
    carried_obj(m, &j.carried)
}

fn carried_obj(mut m: Vec<(String, Value)>, carried: &[(String, Value)]) -> Value {
    carry(&mut m, carried);
    m.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    Value::Obj(m)
}

fn unknown_of(v: &Value, known: &[&str]) -> Vec<(String, Value)> {
    match v {
        Value::Obj(m) => m.iter().filter(|(k, _)| !known.contains(&k.as_str())).cloned().collect(),
        _ => Vec::new(),
    }
}

fn raw_verifiers(raw: &Value) -> Vec<Value> {
    match raw.get(ro::key::BENCH).and_then(|b| b.get(ro::key::VERIFIERS)) {
        Some(Value::Arr(a)) => a.clone(),
        _ => Vec::new(),
    }
}

fn terms_quotes(quotes: Vec<(String, Value)>) -> Value {
    Value::Obj(quotes)
}


fn carry(m: &mut Vec<(String, Value)>, carried: &[(String, Value)]) {
    for (k, v) in carried {
        if !m.iter().any(|(have, _)| have == k) {
            m.push((k.clone(), v.clone()));
        }
    }
}


#[derive(Clone, Debug, PartialEq)]
pub struct Built {
    pub from: Draft,
    pub face: Value,
    pub ok: bool,
    pub file: Value,
    pub doc: Value,
    pub hash: String,
    pub bytes: usize,
}

pub fn build(draft: &Draft, guild: &str, chain: u64, now: u64) -> Built {
    let guild = written_address(guild);
    let doc = draft.doc(&guild, chain, now);
    let b = v4::built_of(&doc, &guild);
    let (face, ok) = v4::build_face(&b, &guild, chain);
    galeed::marks::mark(galeed::marks::Feature::G1);
    Built { from: draft.clone(), face, ok, file: v4::build_file(&b), doc, hash: galeed::hexform::encode(&b.hash), bytes: b.bytes.len() }
}

pub fn build_now(data: &Path, guild: &str, chain: u64, now: u64) -> Result<Built, String> {
    let draft = Draft::read(data, guild).ok_or_else(|| crate::cli_app::R_NO_DRAFT.to_string())?;
    Ok(build(&draft, &on_chain(data, guild, None)?, chain, now))
}

pub fn build_refusal(built: &Built) -> Option<Value> {
    (!built.ok).then(|| v4::face_refused(&built.face))
}

pub fn failed_checks(built: &Built) -> Vec<String> {
    match built.face.get(n::K_CHECKS) {
        Some(Value::Obj(m)) => m.iter().filter(|(_, v)| *v != Value::Bool(true)).map(|(k, _)| k.clone()).collect(),
        _ => Vec::new(),
    }
}

pub fn buildable(built: &Built) -> bool {
    built.ok
}


fn track_final(data: &Path, guild: &str, logs: &ro::Logs) -> String {
    let acting = amanah::canon_addr(&crate::company::acting(data, guild));
    ro::resolve_identity(logs, &acting).final_addr
}

pub fn on_track(data: &Path, guild: &str, chain: u64, judge: &str, logs: &ro::Logs) -> bool {
    let final_addr = track_final(data, guild, logs);
    let ours = v4::guild_pointer_test(crate::panel::guild_chains(data, guild, chain), logs, &final_addr);
    member_copies(data, guild, judge).is_some_and(|pile| v4::has_guild_track_where(&pile, &ours))
}

pub fn confirmed(data: &Path, guild: &str, chain: u64, judge: &str, logs: &ro::Logs) -> bool {
    on_track(data, guild, chain, judge, logs)
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub listed: String,
    pub final_addr: String,
    pub trail: Vec<String>,
    pub pending: Option<String>,
    pub attempts: usize,
    pub keys: Vec<String>,
    pub code: galeed_cli::v4::CodeState,
}

pub fn seen_of(logs: &ro::Logs, listed: &str, code: galeed_cli::v4::CodeState) -> Seen {
    let listed = written_address(listed);
    let book = ro::Book::of(logs);
    let id = book.identity(&listed);
    let pending = book.pending(&id.final_addr).map(|d| d.to.clone());
    let attempts = id.attempts.len().saturating_sub(usize::from(pending.is_some()));
    Seen { keys: book.record_keys(&listed), listed, final_addr: id.final_addr, trail: id.trail, pending, attempts, code }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Confirmed,
    Pending,
    Unread,
}

pub fn standing(data: &Path, guild: &str, chain: u64, judge: &str, logs: &ro::Logs) -> Standing {
    if confirmed(data, guild, chain, judge, logs) {
        Standing::Confirmed
    } else if member_copies(data, guild, judge).is_none() {
        Standing::Unread
    } else {
        Standing::Pending
    }
}


pub(crate) fn leaf(stem: &str) -> String {
    format!("{stem}{}", galeed::json::FILE_EXT)
}

const FAST_MARK: &str = ".fast";

fn fast_leaf(stem: &str) -> String {
    leaf(&format!("{stem}{FAST_MARK}"))
}

fn members_dir(data: &Path, guild: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, &written_address(guild)).map(|p| p.join(MEMBERS_DIR))
}

pub fn member_pile(data: &Path, guild: &str, judge: &str) -> Option<Vec<Vec<u8>>> {
    pile_at(&members_dir(data, guild)?.join(leaf(&written_address(judge))), judge)
}

pub fn member_copies(data: &Path, guild: &str, judge: &str) -> Option<Vec<Vec<u8>>> {
    let dir = members_dir(data, guild)?;
    let stem = written_address(judge);
    let fast = dir.join(fast_leaf(&stem));
    if !galeed_store::local::is_file(&fast) {
        return member_pile(data, guild, judge);
    }
    let mut pile = raw_pile(&fast)?;
    if let Some(whole) = raw_pile(&dir.join(leaf(&stem))) {
        let mut held: std::collections::HashSet<Vec<u8>> = pile.iter().cloned().collect();
        pile.extend(whole.into_iter().filter(|e| held.insert(e.clone())));
    }
    lineage_of(pile, judge)
}

fn write_pile(at: &Path, entries: &[Vec<u8>]) -> Result<(), String> {
    let v = Value::Obj(vec![(n::I_PILE.to_string(), Value::Arr(entries.iter().map(|b| Value::Str(galeed::hexform::encode(b))).collect()))]);
    json::canonical(&v).map_err(|t| t.name().to_string()).and_then(|raw| galeed_store::local::write(at, &raw).map_err(|e| e.to_string()))
}

pub fn keep_whole(data: &Path, guild: &str, judge: &str, entries: &[Vec<u8>]) -> Result<(), String> {
    let dir = members_dir(data, guild).ok_or_else(|| guild.to_string())?;
    galeed_store::local::create_dir_all(&dir).map_err(|e| e.to_string())?;
    write_pile(&dir.join(leaf(&written_address(judge))), entries)
}

fn keep_fast(dir: &Path, judge: &str, entries: &[Vec<u8>]) -> Result<(), String> {
    write_pile(&dir.join(fast_leaf(&written_address(judge))), entries)
}

fn raw_pile(path: &Path) -> Option<Vec<Vec<u8>>> {
    let raw = galeed_store::local::read(path).ok()?;
    v4::pile_of(&json::read_open(&raw)?)
}

fn pile_at(path: &Path, judge: &str) -> Option<Vec<Vec<u8>>> {
    lineage_of(raw_pile(path)?, judge)
}

fn lineage_of(pile: Vec<Vec<u8>>, judge: &str) -> Option<Vec<Vec<u8>>> {
    let pile = v4::by_seq(pile);
    galeed_cli::ledger::of_member(&pile, &written_address(judge))
}

pub fn read_members(data: &Path, guild: &str, w: &crate::publish::Wire, judges: &[Judge]) -> Result<Vec<(String, Result<usize, String>)>, String> {
    read_members_on(data, guild, &crate::publish::Line::Wire(w), w.chain_id, &w.registry, judges)
}

pub fn read_members_on(data: &Path, guild: &str, line: &crate::publish::Line, chain: u64, registry: &str, judges: &[Judge]) -> Result<Vec<(String, Result<usize, String>)>, String> {
    let (net, eps) = line.open(chain)?;
    let _ = eps;
    let registry = registry.trim().to_lowercase();
    let logs = crate::panel::logs_for(line, chain, &registry, &on_chain(data, guild, None)?, judges)?;
    let dir = members_dir(data, guild).ok_or_else(|| guild.to_string())?;
    galeed_store::local::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    let _round = galeed_chain::phase::open();
    galeed_scan::scan::expect(&judges.iter().map(|j| written_address(&j.addr)).collect::<Vec<_>>());
    for j in judges {
        let listed = written_address(&j.addr);
        let id = ro::resolve_identity(&logs, &listed);
        let wants: v4::Wants = std::rc::Rc::new(|_: &str, b: Option<&[u8]>| b.is_some_and(guild_track_copy));
        let got = match v4::member_fast(&net, &logs, chain, &registry, &listed, &id, wants).map(|r| r.map(|f| f.ledger)) {
            Err(m) => Err(m.text()),
            Ok(Err(face)) => Err(reason_of(&face)),
            Ok(Ok(m)) => keep_fast(&dir, &listed, &m.entries).map(|()| m.entries.len()),
        };
        out.push((listed, got));
    }
    galeed::marks::mark(galeed::marks::Feature::G1);
    Ok(out)
}

fn guild_track_copy(bytes: &[u8]) -> bool {
    galeed::envelope::accept(bytes).ok().and_then(|e| e.body_of_type(galeed::body::AMANAH).and_then(|b| b.get(n::B_TRACK)).and_then(|t| t.get(n::T_KIND)).and_then(Value::as_str).map(|k| k == n::TRACK_GUILD)).unwrap_or(false)
}

fn labels_path(data: &Path, owner: &str) -> Option<std::path::PathBuf> {
    galeed_store::places::papers_dir(data, &written_address(owner)).map(|p| p.join(LABELS_FILE))
}

type Labels = std::sync::Arc<Vec<(String, String)>>;
type LabelsSeen = (std::path::PathBuf, Option<(std::time::SystemTime, u64)>, Labels);

static LABELS_SEEN: std::sync::Mutex<Vec<LabelsSeen>> = std::sync::Mutex::new(Vec::new());

fn labels_stamp(path: &Path) -> Option<(std::time::SystemTime, u64)> {
    std::fs::metadata(path).ok().and_then(|m| Some((m.modified().ok()?, m.len())))
}

pub fn labels_now(data: &Path, owner: &str) -> Result<Labels, String> {
    let Some(path) = labels_path(data, owner) else { return Ok(std::sync::Arc::default()) };
    let stamp = labels_stamp(&path);
    let seen = || LABELS_SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, _, l)) = seen().iter().find(|(p, s, _)| *p == path && *s == stamp) {
        return Ok(l.clone());
    }
    let _turn = crate::kept::changing();
    let stamp = labels_stamp(&path);
    let l = std::sync::Arc::new(labels_of(crate::kept::from_disk(&path)?));
    let mut all = seen();
    all.retain(|(p, _, _)| *p != path);
    all.push((path, stamp, l.clone()));
    Ok(l)
}

pub fn forget_labels() {
    LABELS_SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
}

pub fn labels(data: &Path, owner: &str) -> Result<Vec<(String, String)>, String> {
    Ok(labels_of(crate::kept::load(labels_path(data, owner).as_deref())?))
}

fn labels_of(v: Option<Value>) -> Vec<(String, String)> {
    match v {
        Some(Value::Obj(m)) => m.into_iter().filter_map(|(k, v)| v.as_str().map(|x| (k, x.to_string()))).collect(),
        _ => Vec::new(),
    }
}

pub fn set_labels(data: &Path, owner: &str, writes: &[(String, String)]) -> Result<(), String> {
    if writes.is_empty() {
        return Ok(());
    }
    let turn = crate::kept::changing();
    let mut rows = labels(data, owner)?;
    for (addr, label) in writes {
        rows.retain(|(a, _)| *a != written_address(addr));
        if !label.trim().is_empty() {
            rows.push((written_address(addr), label.trim().to_string()));
        }
    }
    rows.sort();
    let path = labels_path(data, owner).ok_or_else(|| owner.to_string())?;
    let wrote = crate::kept::rewrite(&turn, &path, &Value::Obj(rows.into_iter().map(|(a, l)| (a, Value::Str(l))).collect()));
    LABELS_SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).retain(|(p, _, _)| *p != path);
    wrote?;
    galeed::marks::mark(galeed::marks::Feature::G1);
    Ok(())
}

pub fn matches(query: &str, addr: &str, label: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty() || addr.to_lowercase().contains(&q) || label.to_lowercase().contains(&q)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub diff: Value,
    pub receipt: Value,
}

pub fn diff(built: &Built, logs: &ro::Logs, guild: &str) -> Shown {
    let guild = written_address(guild);
    let b = v4::built_of(&built.doc, &guild);
    let (diff, current) = v4::diff_of(&b, logs, &guild);
    let receipt = v4::receipt_of(&b, &diff, &current);
    galeed::marks::mark(galeed::marks::Feature::G2);
    Shown { diff, receipt }
}

pub fn publish_open(built: Option<&Built>, shown: Option<&Shown>, draft: Option<&Draft>) -> bool {
    let _ = shown;
    built.is_some_and(|b| draft.is_some_and(|d| d.same_stored(&b.from)) && buildable(b))
}

pub fn same_as_current(built: &Built, logs: &ro::Logs, guild: &str) -> bool {
    let guild = written_address(guild);
    let new = v4::built_of(&built.doc, &guild).reread;
    let current = logs.candidate_of(&guild, ro::Kind::Roster).and_then(|p| match ro::decode(p) {
        Ok(ro::Doc::Roster(r)) => Some(r),
        _ => None,
    });
    let bare = |v: &Value| match v {
        Value::Obj(m) => Value::Obj(m.iter().filter(|(k, _)| k != ro::key::ISSUED).cloned().collect()),
        other => other.clone(),
    };
    matches!((new, current), (Some(a), Some(b)) if bare(&a.raw) == bare(&b.raw))
}

pub const R_SAME_AS_CURRENT: &str = "roster-same-as-current";

pub fn standing_refusal(built: &Built, logs: &ro::Logs, whose: &str) -> Result<(), Value> {
    if same_as_current(built, logs, whose) {
        return Err(refused(R_SAME_AS_CURRENT));
    }
    Ok(())
}


pub fn diff_seen(built: Option<&Built>, shown: Option<&Shown>) -> bool {
    match (built, shown) {
        (Some(b), Some(s)) => s.receipt.get(n::K_BUILT).and_then(Value::as_str) == Some(b.hash.as_str()),
        _ => false,
    }
}


#[derive(Clone, Debug, PartialEq)]
pub struct Sent {
    pub face: Value,
    pub calls: Option<String>,
}

#[allow(clippy::too_many_arguments)]
pub fn on_chain(data: &Path, guild: &str, signer: Option<&galeed::cryptox::Privkey>) -> Result<String, String> {
    Ok(crate::company::mode_read(data, guild)?.map_or_else(|| signer.map_or_else(|| crate::moves::last_kept(data, guild), signed_from), |m| m.company))
}


pub fn signed_from(key: &galeed::cryptox::Privkey) -> String {
    galeed::hexform::encode(&key.address())
}

pub fn built_of_doc(doc: Value, guild: &str, chain: u64) -> Built {
    let guild = written_address(guild);
    let b = v4::built_of(&doc, &guild);
    let (face, ok) = v4::build_face(&b, &guild, chain);
    Built { from: Draft::default(), face, ok, file: v4::build_file(&b), doc, hash: galeed::hexform::encode(&b.hash), bytes: b.bytes.len() }
}

#[allow(clippy::too_many_arguments)]
pub fn publish_seen(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, w: &crate::publish::Wire, doc: &Value, receipt: &Value, now: u64, ask: crate::company::Ask) -> (Result<Sent, Value>, Built) {
    let at = match on_chain(data, guild, Some(key)) {
        Ok(at) => at,
        Err(e) => return (Err(refused(&e)), built_of_doc(doc.clone(), guild, w.chain_id)),
    };
    let built = built_of_doc(doc.clone(), &at, w.chain_id);
    let logs = match fetch(w, &at) {
        Ok(l) => l,
        Err(e) => return (Err(refused(&e)), built),
    };
    let shown = Shown { diff: diff(&built, &logs, &at).diff, receipt: receipt.clone() };
    (publish(data, guild, key, w, &built, &shown, &logs, now, ask), built)
}

pub fn publish(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, w: &crate::publish::Wire, built: &Built, shown: &Shown, logs: &ro::Logs, now: u64, ask: crate::company::Ask) -> Result<Sent, Value> {
    let (net, eps) = crate::publish::net_with_wire(w).map_err(|e| refused(&e))?;
    publish_on(&net, &eps, data, guild, key, w, built, shown, logs, now, ask)
}

#[allow(clippy::too_many_arguments)]
pub fn publish_on(net: &Net, eps: &Endpoints, data: &Path, guild: &str, key: &galeed::cryptox::Privkey, w: &crate::publish::Wire, built: &Built, shown: &Shown, logs: &ro::Logs, now: u64, ask: crate::company::Ask) -> Result<Sent, Value> {
    let mode = crate::company::mode_read(data, guild).map_err(|e| refused(&e))?;
    standing_refusal(built, logs, &mode.as_ref().map_or_else(|| signed_from(key), |cm| cm.company.clone()))?;
    if let Some(cm) = mode {
        let b = v4::built_of(&built.doc, &cm.company);
        let warnings = company_gate(&b, &shown.receipt, logs, &cm.company, w.chain_id)?;
        let registry = word20(&w.registry)?;
        v4::registry_checked(net, eps, w.chain_id, &registry, &word32(&crate::publish::registry_code_hash())?)?;
        let c = v4::Collect::new(Some(key));
        v4::route_with(&v4::Signer::Company(&c), net, eps, w.chain_id, &cm.company, galeed_anchor::tx::Call::Publish { registry, document: b.bytes.clone() }).map_err(|m| refused(&m.text()))?;
        let part = v4::company::part_publish(v4::company::gathered(&c.take())?, &b, &shown.diff, &warnings);
        galeed::marks::mark(galeed::marks::Feature::G2);
        return company_sent(crate::company::export(data, guild, &cm, Some(key), net, eps, w.chain_id, part, ask, now)).map(|s| Sent { face: galeed_cli::cmd::with(s.face, n::K_WARNINGS, v4::warnings_face(&warnings)), ..s });
    }
    let at = signed_from(key);
    let b = v4::built_of(&built.doc, &at);
    let warnings = v4::publish_gate(&b, &shown.receipt, logs, &at, w.chain_id)?;
    let registry = word20(&w.registry)?;
    let want = word32(&crate::publish::registry_code_hash())?;
    v4::registry_checked(net, eps, w.chain_id, &registry, &want)?;
    let call = galeed_anchor::tx::Call::Publish { registry, document: b.bytes.clone() };
    let routed = v4::route_key(route_key(Some(key)), net, eps, w.chain_id, &at, call).map_err(|m| refused(&m.text()))?;
    galeed::marks::mark(galeed::marks::Feature::G2);
    sent_of(data, &written_address(guild), routed, &galeed::hexform::encode(&b.hash)).map(|s| Sent { face: galeed_cli::cmd::with(s.face, n::K_WARNINGS, v4::warnings_face(&warnings)), ..s })
}

pub fn covenant_publish(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, w: &crate::publish::Wire, draft: &Draft, now: u64, ask: crate::company::Ask) -> Result<Sent, Value> {
    let (net, eps) = crate::publish::net_with_wire(w).map_err(|e| refused(&e))?;
    covenant_publish_on(&net, &eps, data, guild, key, w, draft, now, ask)
}

#[allow(clippy::too_many_arguments)]
pub fn covenant_publish_on(net: &Net, eps: &Endpoints, data: &Path, guild: &str, key: &galeed::cryptox::Privkey, w: &crate::publish::Wire, draft: &Draft, now: u64, ask: crate::company::Ask) -> Result<Sent, Value> {
    let at = written_address(&on_chain(data, guild, Some(key)).map_err(|e| refused(&e))?);
    let time = galeed_chain::chaintime::chain_time(&net.wire, eps, w.chain_id);
    let Some(issued) = time.seconds else { return Err(galeed_cli::cmd::refused(galeed_cli::codes::Reason::Read, vec![(n::K_ERROR, time.face())])) };
    let mut numbered = draft.clone();
    if numbered.terms_draft.version == 0 {
        let logs = record_logs(net, eps, w.chain_id, &w.registry, &at)?;
        numbered.terms_draft.version = draft.version_to_send(covenant_standing(&logs, w.chain_id, &at).as_ref(), w.chain_id);
    }
    let draft = &numbered;
    let bytes = draft.covenant_bytes(&at, w.chain_id, issued).map_err(|t| refused(&t))?;
    let registry = word20(&w.registry)?;
    v4::registry_checked(net, eps, w.chain_id, &registry, &word32(&crate::publish::registry_code_hash())?)?;
    let word = galeed::hexform::encode(&galeed::cryptox::keccak256(&bytes));
    let sha = draft.covenant_word();
    let said = |face: Value| galeed_cli::cmd::with(galeed_cli::cmd::with(face, n::K_SHA256, Value::Str(sha.clone())), n::K_WORD, Value::Str(word.clone()));
    let call = galeed_anchor::tx::Call::Publish { registry, document: bytes.clone() };
    galeed::marks::mark(galeed::marks::Feature::G2);
    if let Some(cm) = crate::company::mode_read(data, guild).map_err(|e| refused(&e))? {
        let c = v4::Collect::new(Some(key));
        v4::route_with(&v4::Signer::Company(&c), net, eps, w.chain_id, &cm.company, call).map_err(|m| refused(&m.text()))?;
        let part = v4::company::part_covenant(v4::company::gathered(&c.take())?, &bytes, draft.terms_draft.version, &sha);
        return company_sent(crate::company::export(data, guild, &cm, Some(key), net, eps, w.chain_id, part, ask, now)).map(|s| Sent { face: said(s.face), ..s });
    }
    let routed = v4::route_key(route_key(Some(key)), net, eps, w.chain_id, &at, call).map_err(|m| refused(&m.text()))?;
    sent_of(data, &at, routed, &word).map(|s| Sent { face: said(s.face), ..s })
}

pub fn covenant_and_members_on(net: &Net, eps: &Endpoints, chain: u64, registry: &str, guild: &str) -> Result<(Option<ro::Covenant>, Vec<String>), String> {
    let logs = record_logs(net, eps, chain, registry, guild).map_err(|face| crate::publish::says_of(&face))?;
    let mut ever: Vec<String> = Vec::new();
    for p in own_publications(&logs, guild) {
        if let Ok(ro::Doc::Roster(r)) = ro::decode(p) {
            for j in r.judges {
                let a = j.to_ascii_lowercase();
                if !ever.contains(&a) {
                    ever.push(a);
                }
            }
        }
    }
    Ok((covenant_in(&logs, chain, guild), ever))
}

pub fn covenant_in(logs: &ro::Logs, chain: u64, guild: &str) -> Option<ro::Covenant> {
    match ro::covenant_of(logs, chain, &written_address(guild)) {
        ro::CovenantReading::Covenant(f) => Some(f.covenant),
        _ => None,
    }
}

fn covenant_by(p: &ro::Publication, chain: u64) -> Option<ro::Covenant> {
    match ro::decode(p) {
        Ok(ro::Doc::Covenant(c)) if c.guild == p.emitter && c.chain_id == chain => Some(c),
        _ => None,
    }
}

pub fn covenant_standing(logs: &ro::Logs, chain: u64, guild: &str) -> Option<ro::Covenant> {
    record_standing(logs, guild, ro::Kind::Guildamanah).and_then(|p| covenant_by(p, chain))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PastCovenant {
    pub key: String,
    pub block: u64,
    pub covenant: ro::Covenant,
}

pub fn covenant_history(logs: &ro::Logs, chain: u64, guild: &str) -> Vec<PastCovenant> {
    own_publications(logs, guild)
        .into_iter()
        .filter(|p| ro::of_kind(p, ro::Kind::Guildamanah))
        .filter_map(|p| covenant_by(p, chain).map(|covenant| PastCovenant { key: format!("{}-{}", p.block_number, p.log_index), block: p.block_number, covenant }))
        .collect()
}

pub fn covenant_on(net: &Net, eps: &Endpoints, chain: u64, registry: &str, guild: &str) -> Result<Option<ro::Covenant>, String> {
    let (logs, _) = v4::registry_logs(net, eps, chain, &registry.trim().to_lowercase(), &history_who(guild), 0).map_err(|face| crate::publish::says_of(&face))?;
    Ok(covenant_in(&logs, chain, guild))
}

pub fn card_kept(data: &Path, guild: &str) -> Result<Option<amanah::Card>, String> {
    let Some(at) = galeed_store::places::seat_file(data, &written_address(guild), galeed_store::places::fixed::GUILD_CARD) else { return Err(n::R_NO_KEY.to_string()) };
    match galeed_store::local::read_opt(&at) {
        Ok(None) => Ok(None),
        Ok(Some(b)) => {
            let v = json::read_open(&b).ok_or_else(|| crate::lang::with_detail(amanah::R_UNREADABLE, at.display()))?;
            let cell = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
            Ok(Some(amanah::Card { name: cell(ro::key::NAME), home: cell(ro::key::HOME), note_md: cell(ro::key::NOTE_MD) }))
        }
        Err(e) => Err(e.to_string()),
    }
}

pub fn keep_card(data: &Path, guild: &str, card: &amanah::Card) -> Result<(), String> {
    let at = galeed_store::places::seat_file(data, &written_address(guild), galeed_store::places::fixed::GUILD_CARD).ok_or_else(|| n::R_NO_KEY.to_string())?;
    let v = Value::Obj(vec![(ro::key::HOME.to_string(), Value::Str(card.home.clone())), (ro::key::NAME.to_string(), Value::Str(card.name.clone())), (ro::key::NOTE_MD.to_string(), Value::Str(card.note_md.clone()))]);
    galeed_store::local::write_private(&at, &json::canonical(&v).map_err(|t| t.name().to_string())?).map_err(|e| e.to_string())
}

pub fn card_cells(r: &crate::namecard::Reading) -> Option<amanah::Card> {
    match r {
        crate::namecard::Reading::Card { name, home, note_md, .. } => Some(amanah::Card { name: name.clone().unwrap_or_default(), home: home.clone().unwrap_or_default(), note_md: note_md.clone().unwrap_or_default() }),
        _ => None,
    }
}

pub fn card_bytes(guild: &str, issued: u64, card: &amanah::Card) -> Result<Vec<u8>, String> {
    let guild = written_address(guild);
    let bytes = v4::guild_card_doc(&guild, issued, &card.to_v3()).map_err(|t| t.name().to_string())?;
    match v4::card_refusal(&bytes, &guild) {
        Some(token) => Err(token.to_string()),
        None => Ok(bytes),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn card_publish(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, w: &crate::publish::Wire, card: &amanah::Card, now: u64, ask: crate::company::Ask) -> Result<Sent, Value> {
    let (net, eps) = crate::publish::net_with_wire(w).map_err(|e| refused(&e))?;
    card_publish_on(&net, &eps, data, guild, key, w, card, now, ask)
}

#[allow(clippy::too_many_arguments)]
pub fn card_publish_on(net: &Net, eps: &Endpoints, data: &Path, guild: &str, key: &galeed::cryptox::Privkey, w: &crate::publish::Wire, card: &amanah::Card, now: u64, ask: crate::company::Ask) -> Result<Sent, Value> {
    let at = written_address(&on_chain(data, guild, Some(key)).map_err(|e| refused(&e))?);
    let time = galeed_chain::chaintime::chain_time(&net.wire, eps, w.chain_id);
    let Some(issued) = time.seconds else { return Err(galeed_cli::cmd::refused(galeed_cli::codes::Reason::Read, vec![(n::K_ERROR, time.face())])) };
    let bytes = card_bytes(&at, issued, card).map_err(|t| refused(&t))?;
    let registry = word20(&w.registry)?;
    v4::registry_checked(net, eps, w.chain_id, &registry, &word32(&crate::publish::registry_code_hash())?)?;
    let word = galeed::hexform::encode(&galeed::cryptox::keccak256(&bytes));
    let said = |face: Value| galeed_cli::cmd::with(face, n::K_WORD, Value::Str(word.clone()));
    let call = galeed_anchor::tx::Call::Publish { registry, document: bytes.clone() };
    galeed::marks::mark(galeed::marks::Feature::G2);
    if let Some(cm) = crate::company::mode_read(data, guild).map_err(|e| refused(&e))? {
        let c = v4::Collect::new(Some(key));
        v4::route_with(&v4::Signer::Company(&c), net, eps, w.chain_id, &cm.company, call).map_err(|m| refused(&m.text()))?;
        let part = v4::company::part_card(v4::company::gathered(&c.take())?, &bytes);
        return company_sent(crate::company::export(data, guild, &cm, Some(key), net, eps, w.chain_id, part, ask, now)).map(|s| Sent { face: said(s.face), ..s });
    }
    let routed = v4::route_key(route_key(Some(key)), net, eps, w.chain_id, &at, call).map_err(|m| refused(&m.text()))?;
    sent_of(data, &at, routed, &word).map(|s| Sent { face: said(s.face), ..s })
}

pub fn document_publish_on(net: &Net, eps: &Endpoints, data: &Path, at: &str, key: &galeed::cryptox::Privkey, w: &crate::publish::Wire, bytes: Vec<u8>) -> Result<Sent, Value> {
    let registry = word20(&w.registry)?;
    v4::registry_checked(net, eps, w.chain_id, &registry, &word32(&crate::publish::registry_code_hash())?)?;
    let word = galeed::hexform::encode(&galeed::cryptox::keccak256(&bytes));
    let said = |face: Value| galeed_cli::cmd::with(face, n::K_WORD, Value::Str(word.clone()));
    let call = galeed_anchor::tx::Call::Publish { registry, document: bytes };
    let routed = v4::route_key(route_key(Some(key)), net, eps, w.chain_id, at, call).map_err(|m| refused(&m.text()))?;
    sent_of(data, at, routed, &word).map(|s| Sent { face: said(s.face), ..s })
}

fn route_key(key: Option<&galeed::cryptox::Privkey>) -> Option<&galeed::cryptox::Privkey> {
    key
}


fn company_gate(b: &v4::Built, receipt: &Value, logs: &ro::Logs, company: &str, chain: u64) -> Result<Vec<(&'static str, Value)>, Value> {
    v4::publish_gate(b, receipt, logs, company, chain)
}


pub fn proposed(sent: &Sent) -> bool {
    [n::ROUTE_EXPORT, n::ROUTE_PROPOSE, crate::company::key::PARTS].contains(&sent.face.get(n::K_ROUTE).and_then(Value::as_str).unwrap_or_default())
}

pub(crate) fn company_sent(face: Value) -> Result<Sent, Value> {
    if face.get(n::K_OK) == Some(&Value::Bool(true)) && face.get(n::K_SENT).and_then(|x| x.get(n::K_OK)) != Some(&Value::Bool(false)) {
        Ok(Sent { face, calls: None })
    } else {
        Err(face)
    }
}

fn sent_of(data: &Path, guild: &str, routed: v4::Routed, hash: &str) -> Result<Sent, Value> {
    match routed {
        v4::Routed::Sent { face, .. } => {
            if face.get(n::K_OK) != Some(&Value::Bool(true)) {
                return Err(face);
            }
            Ok(Sent { face, calls: None })
        }
        v4::Routed::Calldata { call, face } => Ok(Sent { face, calls: Some(write_calls(data, guild, hash, &[call])?) }),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn anchor_carried(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, line: &crate::publish::Line, chain: u64, registry: &str, document: Vec<u8>) -> Result<Sent, Value> {
    let registry = word20(registry)?;
    let at = signed_from(key);
    let hash = galeed::cryptox::sha256(&document);
    let (net, eps) = line.open(chain).map_err(|e| refused(&e))?;
    let call = galeed_anchor::tx::Call::Anchor { registry, entries: vec![document] };
    let routed = v4::route_with(&v4::Signer::Key(Some(key)), &net, &eps, chain, &at, call).map_err(|m| refused(&m.text()))?;
    sent_of(data, &written_address(guild), routed, &galeed::hexform::encode(&hash))
}

pub(crate) fn write_calls(data: &Path, guild: &str, stem: &str, calls: &[Value]) -> Result<String, Value> {
    let dir = galeed_store::places::papers_dir(data, guild).map(|p| p.join(CALLS_DIR)).ok_or_else(|| refused(guild))?;
    galeed_store::local::create_dir_all(&dir).map_err(|e| refused(&e.to_string()))?;
    let leaf = leaf(stem.trim_start_matches("0x"));
    let body = Value::Obj(vec![(n::CALLS_KEY.to_string(), Value::Arr(calls.to_vec()))]);
    galeed_store::local::write(&dir.join(&leaf), &json::canonical(&body).map_err(|t| refused(&t.name().to_string()))?).map_err(|e| refused(&e.to_string()))?;
    Ok(format!("{CALLS_DIR}/{leaf}"))
}

pub(crate) fn refused(why: &str) -> Value {
    Value::Obj(vec![(n::K_OK.to_string(), Value::Bool(false)), (n::K_REASON.to_string(), Value::Str(why.to_string()))])
}

fn word20(s: &str) -> Result<[u8; 20], Value> {
    let a = amanah::canon_addr(s);
    galeed::hexform::is_hex20(&a).then(|| galeed::hexform::decode_form(&a).try_into().ok()).flatten().ok_or_else(|| refused(crate::publish::SHAPE))
}

fn word32(s: &str) -> Result<[u8; 32], Value> {
    let a = s.trim().to_lowercase();
    galeed::hexform::is_hex32(&a).then(|| galeed::hexform::decode_form(&a).try_into().ok()).flatten().ok_or_else(|| refused(crate::publish::SHAPE))
}

pub fn estimate(w: &crate::publish::Wire, guild: &str, built: &Built) -> Result<(u64, u128, bool), &'static str> {
    let b = v4::built_of(&built.doc, &written_address(guild));
    estimate_bytes(w, guild, b.bytes.clone())
}

pub fn estimate_bytes(w: &crate::publish::Wire, guild: &str, document: Vec<u8>) -> Result<(u64, u128, bool), &'static str> {
    let unread = crate::publish::CHAIN_UNREAD;
    let registry = word20(&w.registry).map_err(|_| unread)?;
    let sender = word20(guild).map_err(|_| unread)?;
    let call = galeed_anchor::tx::Call::Publish { registry, document };
    let (to, data) = call.to_and_data(&sender);
    estimate_call(w, &sender, &to, &data)
}

pub fn estimate_call(w: &crate::publish::Wire, sender: &[u8; 20], to: &[u8; 20], data: &[u8]) -> Result<(u64, u128, bool), &'static str> {
    let (net, eps) = crate::publish::net_with_wire(w).map_err(|_| crate::publish::CHAIN_UNREAD)?;
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    let (plan, fees) = net.plan_fees(&eps, w.chain_id, sender, to, data, &mut weakest).map_err(|face| estimate_refused(&face))?;
    Ok((plan.gas_limit, fees.cap_wei(), !fees.from_chain))
}

pub const ESTIMATE_REVERT: &str = galeed_cli::names::R_ESTIMATE_REVERT;
pub const GAS_OVER_CAP: &str = galeed_cli::names::R_GAS_OVER_CAP;

fn estimate_refused(face: &Value) -> &'static str {
    match galeed::answer::name_of(face).map(|n| galeed_cli::codes::word_of_str(&n).to_string()).as_deref() {
        Some(ESTIMATE_REVERT) => ESTIMATE_REVERT,
        Some(GAS_OVER_CAP) => GAS_OVER_CAP,
        _ => crate::publish::CHAIN_UNREAD,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub hash: String,
    pub route: String,
    pub tx: String,
    pub state: String,
    pub block: Option<u64>,
    pub calls: String,
    pub judges: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    pub rows: Vec<Row>,
}

impl Book {
    pub fn path(data: &Path, guild: &str) -> Option<PathBuf> {
        galeed_store::places::papers_dir(data, &written_address(guild)).map(|p| p.join(BOOK_FILE))
    }

    pub fn read(data: &Path, guild: &str) -> Result<Book, String> {
        let Some(v) = crate::kept::load(Book::path(data, guild).as_deref())? else { return Ok(Book::default()) };
        let s = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let rows = match v.get(key::ROWS) {
            Some(Value::Arr(a)) => a
                .iter()
                .map(|r| Row {
                    hash: s(r, key::HASH),
                    route: s(r, key::ROUTE),
                    tx: s(r, key::TX),
                    state: s(r, key::STATE),
                    block: match r.get(key::BLOCK) {
                        Some(Value::Int(b)) => Some(*b),
                        _ => None,
                    },
                    calls: s(r, key::CALLS),
                    judges: match r.get(key::JUDGE_COUNT) {
                        Some(Value::Int(j)) => *j,
                        _ => 0,
                    },
                })
                .collect(),
            _ => Vec::new(),
        };
        Ok(Book { rows })
    }

    pub fn write(&self, data: &Path, guild: &str) -> Result<(), String> {
        let path = Book::path(data, guild).ok_or_else(|| guild.to_string())?;
        if let Some(parent) = path.parent() {
            galeed_store::local::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let s = |x: &str| Value::Str(x.to_string());
        let rows = self
            .rows
            .iter()
            .map(|r| {
                Value::Obj(vec![
                    (key::BLOCK.to_string(), r.block.map_or(Value::Null, Value::Int)),
                    (key::CALLS.to_string(), s(&r.calls)),
                    (key::HASH.to_string(), s(&r.hash)),
                    (key::JUDGE_COUNT.to_string(), Value::Int(r.judges)),
                    (key::ROUTE.to_string(), s(&r.route)),
                    (key::STATE.to_string(), s(&r.state)),
                    (key::TX.to_string(), s(&r.tx)),
                ])
            })
            .collect();
        let v = Value::Obj(vec![(galeed_store::places::KEY_FORMAT_VERSION.to_string(), Value::Int(FORMAT_VERSION)), (key::ROWS.to_string(), Value::Arr(rows))]);
        crate::kept::rewrite(&crate::kept::changing(), &path, &v)
    }

    pub fn record_on_disk(data: &Path, guild: &str, built: &Built, sent: &Sent) -> Result<Book, String> {
        let _turn = crate::kept::changing();
        let mut book = Book::read(data, guild)?;
        book.record(built, sent);
        book.write(data, guild)?;
        Ok(book)
    }

    pub fn confirm_on_disk(data: &Path, guild: &str, logs: &ro::Logs) -> Result<(Book, usize), String> {
        let at = on_chain(data, guild, None)?;
        let _turn = crate::kept::changing();
        let mut book = Book::read(data, guild)?;
        let n_ = book.confirm(logs, guild) + if at.eq_ignore_ascii_case(guild) { 0 } else { book.confirm(logs, &at) };
        if n_ > 0 {
            book.write(data, guild)?;
        }
        Ok((book, n_))
    }

    pub fn record(&mut self, built: &Built, sent: &Sent) {
        let route = sent.face.get(n::K_ROUTE).and_then(Value::as_str).unwrap_or_default().to_string();
        let tx = sent.face.get(n::K_TX_HASH).and_then(Value::as_str).unwrap_or_default().to_string();
        let judges = built.doc.get(ro::key::JUDGES).and_then(|j| if let Value::Arr(a) = j { Some(a.len() as u64) } else { None }).unwrap_or(0);
        self.rows.push(Row { hash: built.hash.clone(), route, tx, state: STATE_PENDING.to_string(), block: None, calls: sent.calls.clone().unwrap_or_default(), judges });
    }

    pub fn confirm(&mut self, logs: &ro::Logs, guild: &str) -> usize {
        let pubs = own_publications(logs, guild);
        let mut n_ = 0;
        for r in self.rows.iter_mut().filter(|r| r.state == STATE_PENDING) {
            if let Some(block) = confirmed_at(&pubs, &r.hash) {
                r.state = STATE_CONFIRMED.to_string();
                r.block = Some(block);
                n_ += 1;
            }
        }
        if n_ > 0 {
            galeed::marks::mark(galeed::marks::Feature::G2);
        }
        n_
    }
}

fn confirmed_at(pubs: &[&ro::Publication], hash: &str) -> Option<u64> {
    pubs.iter().find(|p| p.word.to_lowercase() == hash.to_lowercase()).map(|p| p.block_number)
}


pub fn fetch(w: &crate::publish::Wire, guild: &str) -> Result<ro::Logs, String> {
    let (net, eps) = crate::publish::net_with_wire(w)?;
    fetch_on(&net, &eps, w, guild)
}

pub fn fetch_on(net: &Net, eps: &Endpoints, w: &crate::publish::Wire, guild: &str) -> Result<ro::Logs, String> {
    let logs = record_logs(net, eps, w.chain_id, &w.registry, guild).map_err(|face| read_said(&face))?;
    galeed::marks::mark(galeed::marks::Feature::G3);
    Ok(logs)
}

fn record_logs(net: &Net, eps: &Endpoints, chain: u64, registry: &str, guild: &str) -> Result<ro::Logs, Value> {
    v4::identity_logs(net, eps, chain, &registry.trim().to_lowercase(), 0, &history_who(guild)).map(|(logs, _)| logs)
}

pub fn record_of(w: &crate::publish::Wire, guild: &str) -> Result<ro::Logs, String> {
    let (net, eps) = crate::publish::net_with_wire(w)?;
    record_logs(&net, &eps, w.chain_id, &w.registry, guild).map_err(|face| reason_of(&face))
}

fn read_said(face: &Value) -> String {
    face.get(n::K_REASON).and_then(Value::as_str).map(galeed_cli::codes::word_of_str).unwrap_or(n::R_READ).to_string()
}

fn logs_of(net: &Net, eps: &Endpoints, w: &crate::publish::Wire, who: &[String]) -> Result<ro::Logs, String> {
    v4::registry_logs(net, eps, w.chain_id, &w.registry.trim().to_lowercase(), who, 0)
        .map(|(logs, _)| logs)
        .map_err(|face| read_said(&face))
}

pub fn active_now(w: &crate::publish::Wire, addr: &str) -> Result<bool, String> {
    let (net, eps) = crate::publish::net_with_wire(w)?;
    let who = written_address(addr);
    Ok(logs_of(&net, &eps, w, std::slice::from_ref(&who))?.active(&who))
}


fn history_who(guild: &str) -> Vec<String> {
    vec![written_address(guild)]
}

fn own_publications<'a>(logs: &'a ro::Logs, guild: &str) -> Vec<&'a ro::Publication> {
    let at = written_address(guild);
    v4::record_publications(logs, &at)
}


pub fn history(logs: &ro::Logs, guild: &str) -> Vec<(Value, Option<ro::Roster>)> {
    own_publications(logs, guild).into_iter().filter(|p| ro::of_kind(p, ro::Kind::Roster)).map(v4::version_row).collect()
}

pub fn published_removals(logs: &ro::Logs, at: &str) -> Vec<(String, String)> {
    own_publications(logs, at)
        .into_iter()
        .filter(|p| ro::of_kind(p, ro::Kind::Roster))
        .filter_map(|p| galeed::json::read_open(&p.document))
        .flat_map(|doc| crate::complaints::removals_of(&doc).into_iter().map(|(row, id, _)| (row, id)))
        .collect()
}

pub fn published_removals_on(data: &Path, guild: &str, w: &crate::publish::Wire) -> Result<Vec<(String, String)>, String> {
    let at = on_chain(data, guild, None)?;
    let logs = fetch(w, &at)?;
    Ok(published_removals(&logs, &at))
}

pub fn version_blocks(logs: &ro::Logs, guild: &str) -> Vec<Option<u64>> {
    history(logs, guild)
        .iter()
        .map(|(face, _)| match face.get(galeed_cli::names::L_BLOCK_NUMBER) {
            Some(Value::Int(n)) => Some(*n),
            _ => None,
        })
        .collect()
}

pub fn history_blocks(logs: &ro::Logs, guild: &str) -> Vec<u64> {
    version_blocks(logs, guild).into_iter().flatten().collect()
}

pub fn adopt_latest(data: &Path, guild: &str, w: &crate::publish::Wire) -> Result<usize, String> {
    let at = on_chain(data, guild, None)?;
    let logs = fetch(w, &at)?;
    Book::confirm_on_disk(data, guild, &logs)?;
    let _turn = crate::kept::changing();
    let mut draft = Draft::read(data, guild).ok_or_else(|| DRAFT_REFUSAL.to_string())?;
    adopt_into(&mut draft, &logs, w.chain_id, &at).map_err(str::to_string)?;
    draft.write(data, guild)?;
    Ok(draft.judges.len())
}

fn venue_part(key: &str) -> &str {
    key.match_indices(amanah::KEY_SEP).nth(1).map_or(key, |(i, _)| &key[..i])
}

fn quote_type_of(key: &str, typed: &[amanah::Quote]) -> Option<String> {
    let at = venue_part(key);
    let part = at.split(amanah::KEY_SEP).nth(1)?;
    typed
        .iter()
        .find(|q| venue_part(&q.key).eq_ignore_ascii_case(at) && !q.type_string.is_empty())
        .map(|q| q.type_string.clone())
        .or_else(|| amanah::kinds::by_code(part).map(|p| p.quote_type.clone()))
}

fn standards_of(quotes: &Value, held: &[amanah::Item]) -> Vec<amanah::Item> {
    let mut out: Vec<amanah::Item> = Vec::new();
    for (key, _) in obj_of(Some(quotes)) {
        let Ok(ro::QuoteKey { chain, item: ro::QuoteItem::Standard(hash), .. }) = ro::quote_key(&key) else { continue };
        let same = |i: &amanah::Item| i.standard && i.chain_id == chain && i.code_hash.eq_ignore_ascii_case(&hash);
        if out.iter().any(same) {
            continue;
        }
        out.push(held.iter().find(|i| same(i)).cloned().unwrap_or_else(|| amanah::Item {
            chain_id: chain,
            from_block: amanah::kinds::by_code(&hash).and_then(|p| p.on(chain)).map_or(0, |(_, first)| first),
            views: amanah::kinds::by_code(&hash).and_then(|p| amanah::kinds::all().into_iter().find(|k| k.name == p.kind)).map(|k| k.views).unwrap_or_default(),
            code_hash: hash.clone(),
            standard: true,
            ..amanah::Item::default()
        }));
    }
    out
}

pub fn adopt_into(draft: &mut Draft, logs: &ro::Logs, chain: u64, at: &str) -> Result<(), &'static str> {
    let covenant = covenant_standing(logs, chain, at);
    match (latest_roster(logs, at), &covenant) {
        (Ok(latest), _) => draft.adopt(&latest),
        (Err(ADOPT_NONE), Some(_)) => {}
        (Err(e), _) => return Err(e),
    }
    if let Some(c) = &covenant {
        draft.adopt_covenant(c);
    }
    Ok(())
}


pub const ADOPT_NONE: &str = "roster-adopt-none";
pub const ADOPT_UNREADABLE: &str = "roster-adopt-unreadable";

pub fn record_standing<'a>(logs: &'a ro::Logs, at: &str, kind: ro::Kind) -> Option<&'a ro::Publication> {
    own_publications(logs, at).into_iter().rev().find(|p| ro::of_kind(p, kind))
}

pub fn latest_roster(logs: &ro::Logs, guild: &str) -> Result<ro::Roster, &'static str> {
    match record_standing(logs, guild, ro::Kind::Roster).map(ro::decode) {
        None => Err(ADOPT_NONE),
        Some(Ok(ro::Doc::Roster(r))) => Ok(r),
        Some(_) => Err(ADOPT_UNREADABLE),
    }
}

pub fn diff_two(rows: &[(Value, Option<ro::Roster>)], a: usize, b: usize) -> Value {
    v4::diff_rosters(rows.get(a).and_then(|r| r.1.as_ref()), rows.get(b).and_then(|r| r.1.as_ref()))
}

pub fn verify(logs: &ro::Logs, chain: u64, guild: &str) -> Value {
    galeed::marks::mark(galeed::marks::Feature::G3);
    v4::verify_face(logs, chain, &written_address(guild))
}

pub fn active(logs: &ro::Logs, guild: &str) -> bool {
    logs.active(&written_address(guild))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Switch {
    pub asked: Option<bool>,
}

impl Switch {
    pub fn press(&mut self, active: bool, on_card: bool) -> Option<bool> {
        match (self.asked, on_card) {
            (Some(want), true) if want == active => {
                self.asked = None;
                Some(active)
            }
            _ => {
                self.asked = Some(active);
                None
            }
        }
    }


    pub fn cancel(&mut self) {
        self.asked = None;
    }
}

pub fn set_status(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, w: &crate::publish::Wire, active: bool, ask: crate::company::Ask, now: u64) -> Result<Sent, Value> {
    let (net, eps) = crate::publish::net_with_wire(w).map_err(|e| refused(&e))?;
    set_status_on(&net, &eps, data, guild, key, w, active, ask, now)
}

#[allow(clippy::too_many_arguments)]
pub fn set_status_on(net: &Net, eps: &Endpoints, data: &Path, guild: &str, key: &galeed::cryptox::Privkey, w: &crate::publish::Wire, active: bool, ask: crate::company::Ask, now: u64) -> Result<Sent, Value> {
    let cm = crate::company::mode_read(data, guild).map_err(|e| refused(&e))?;
    let registry = word20(&w.registry)?;
    let want = word32(&crate::publish::registry_code_hash())?;
    v4::registry_checked(net, eps, w.chain_id, &registry, &want)?;
    if let Some(cm) = cm {
        let c = v4::Collect::new(Some(key));
        v4::route_with(&v4::Signer::Company(&c), net, eps, w.chain_id, &cm.company, v4::status_call(active, registry)).map_err(|m| refused(&m.text()))?;
        let part = v4::company::part_status(v4::company::gathered(&c.take())?, active);
        galeed::marks::mark(galeed::marks::Feature::G4);
        return company_sent(crate::company::export(data, guild, &cm, Some(key), net, eps, w.chain_id, part, ask, now));
    }
    let routed = v4::route_key(Some(key), net, eps, w.chain_id, &signed_from(key), v4::status_call(active, registry)).map_err(|m| refused(&m.text()))?;
    galeed::marks::mark(galeed::marks::Feature::G4);
    sent_of(data, &written_address(guild), routed, if active { n::STATUS_RESUME } else { n::STATUS_RETIRE })
}

pub fn status_calldata(guild: &str, registry: &str, active: bool) -> Option<(String, String)> {
    let registry = word20(registry).ok()?;
    let sender = word20(guild).ok()?;
    let (to, data) = v4::status_call(active, registry).to_and_data(&sender);
    Some((galeed::hexform::encode(&to), galeed::hexform::encode(&data)))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Track {
    pub judge: String,
    pub read: bool,
    pub latest: Option<(u64, String)>,
}

impl Track {
    pub fn current(&self, sha: &str) -> bool {
        self.latest.as_ref().is_some_and(|(_, s)| s == sha)
    }
}

pub fn tracks(data: &Path, guild: &str, chain: u64, judges: &[Judge], logs: &ro::Logs) -> Vec<Track> {
    let final_addr = track_final(data, guild, logs);
    let ours = v4::guild_pointer_test(crate::panel::guild_chains(data, guild, chain), logs, &final_addr);
    judges
        .iter()
        .map(|j| {
            let pile = member_copies(data, guild, &j.addr);
            Track { judge: written_address(&j.addr), read: pile.is_some(), latest: pile.and_then(|p| v4::guild_track_latest_where(&p, &ours)) }
        })
        .collect()
}

impl Desk {
    pub fn add_from_sheet(&mut self, draft: &mut Draft) -> bool {
        if let Err(name) = crate::desk_action::drafts::add_judge(draft, &self.adding) {
            self.adding_said = Some(crate::lang::Key::of_refusal(name).map_or(name, crate::lang::t).to_string());
            return false;
        }
        self.adding.clear();
        self.adding_said = None;
        self.adding_open = false;
        true
    }
}

#[cfg(test)]
mod add_sheet_tests {
    use super::*;

    #[test]
    fn a_judge_already_listed_stays_on_the_sheet_with_the_command_lines_reason() {
        let listed = crate::lang::t(crate::lang::Key::RefusalRosterJudgeListed);
        let a = "0x00000000000000000000000000000000000000aa";
        let mut desk = Desk { adding_open: true, adding: a.to_string(), ..Desk::default() };
        let mut draft = Draft::default();
        assert!(desk.add_from_sheet(&mut draft));
        assert!(!desk.adding_open && desk.adding.is_empty() && desk.adding_said.is_none());
        desk.adding_open = true;
        desk.adding = a.to_ascii_uppercase().replacen("0X", "0x", 1);
        assert!(!desk.add_from_sheet(&mut draft));
        assert_eq!(draft.judges.len(), 1);
        assert!(desk.adding_open);
        assert_eq!(desk.adding_said.as_deref(), Some(listed));
        assert_eq!(crate::lang::Key::of_refusal(crate::desk_action::drafts::R_JUDGE_LISTED), Some(crate::lang::Key::RefusalRosterJudgeListed));
        desk.adding = "0x00aa".to_string();
        assert!(!desk.add_from_sheet(&mut draft), "an address not in its form is not added");
        assert_eq!(draft.judges.len(), 1);
        assert_eq!(desk.adding_said.as_deref(), Some(crate::lang::t(crate::lang::Key::RefusalShape)), "the same refusal the command line's one place gives");
        assert_eq!(crate::desk_action::drafts::add_judge(&mut draft, "not an address"), Err(crate::publish::SHAPE));
    }
}

pub const R_DRAFT_MOVED: &str = "roster.draft-moved";

pub const TERMS_DRAFT_KEY: &str = key::TERMS_DRAFT;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemoveDue {
    Roster { guild: String, listed: String },
    Watch { guild: String, listed: String },
}

#[derive(Clone, Debug, Default)]
pub struct Desk {
    pub for_guild: String,
    pub wire_at: (u64, String),
    pub unreadable: bool,
    pub draft: Option<Draft>,
    pub disk_moved: bool,
    pub tab: usize,
    pub section: usize,
    pub built: Option<Built>,
    pub estimate: Option<Result<(u64, u128, bool), &'static str>>,
    pub shown: Option<Shown>,
    pub logs: Option<ro::Logs>,
    pub read_says: Option<String>,
    pub book: Book,
    pub adopt_asked: bool,
    pub verify: Option<Value>,
    pub switch: Switch,
    pub adding: String,
    pub adding_open: bool,
    pub adding_said: Option<String>,
    pub removing: Option<usize>,
    pub confirming: bool,
    pub covenant_confirming: bool,
    pub version_typed: Option<u64>,
    pub covenant_sent: Option<crate::kept::Sent<Draft>>,
    pub roster_sent: Option<crate::kept::Sent<Draft>>,
    pub card: Option<Result<crate::namecard::Reading, String>>,
    pub card_standing: Option<crate::namecard::Reading>,
    pub diff_due: Option<String>,
    pub remove_due: Option<RemoveDue>,
    pub card_at: String,
    pub card_found: Option<(String, Result<crate::namecard::Reading, String>)>,
    pub card_draft: Option<amanah::Card>,
    pub card_saved: Option<amanah::Card>,
    pub card_confirming: bool,
    pub query: String,
    pub history_q: String,
}

pub fn sent_line(sent: &Sent) -> String {
    let v = Value::Obj(vec![(key::CALLS.to_string(), sent.calls.clone().map_or(Value::Null, Value::Str)), (n::K_OK.to_string(), sent.face.clone())]);
    json::canonical(&v).ok().and_then(|b| String::from_utf8(b).ok()).unwrap_or_default()
}

pub fn sent_of_line(line: &str) -> Option<Sent> {
    let v = json::read_open(line.as_bytes())?;
    Some(Sent { face: v.get(n::K_OK)?.clone(), calls: v.get(key::CALLS).and_then(Value::as_str).map(str::to_string) })
}

pub fn reason_of(face: &Value) -> String {
    crate::moves::short_of(face).or_else(|| galeed_cli::codes::said_by(face)).unwrap_or_else(|| n::R_SEND.to_string())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn an_estimate_the_chain_refuses_says_why_and_only_an_unread_one_says_unread() {
        use galeed_cli::codes::Reason;
        let face = |r: Reason| galeed_cli::cmd::refused(r, vec![]);
        assert_eq!(estimate_refused(&face(Reason::EstimateRevert)), ESTIMATE_REVERT, "试算回退具名");
        assert_eq!(estimate_refused(&face(Reason::GasOverCap)), GAS_OVER_CAP, "超上限具名");
        assert_eq!(estimate_refused(&face(Reason::Read)), crate::publish::CHAIN_UNREAD, "读不成才说读不成");
        assert!(crate::actions::refusal_key(ESTIMATE_REVERT).is_some(), "回退一名有句,窗上不露名");
    }

    #[test]
    fn a_roster_already_standing_is_refused_by_the_publish_itself() {
        let guild = format!("0x{}", "9a".repeat(20));
        let judges = |a: &str| Draft::of(&Value::Obj(vec![("judges".into(), Value::Arr(vec![Value::Obj(vec![("addr".into(), Value::Str(a.to_string())), ("since".into(), Value::Str(String::new()))])]))]));
        let standing = build(&judges(&format!("0x{}", "a1".repeat(20))), &guild, 1, 1_700_000_000);
        let mut logs = ro::Logs::default();
        logs.publications.push(ro::Publication::of(&written_address(&guild), 5, 0, &v4::built_of(&standing.doc, &written_address(&guild)).bytes));
        let again = build(&judges(&format!("0x{}", "a1".repeat(20))), &guild, 1, 1_700_000_100);
        let refused = standing_refusal(&again, &logs, &guild).expect_err("the same roster");
        assert_eq!(refused.get(n::K_REASON).and_then(Value::as_str), Some(R_SAME_AS_CURRENT));
        let changed = build(&judges(&format!("0x{}", "b2".repeat(20))), &guild, 1, 1_700_000_100);
        assert!(standing_refusal(&changed, &logs, &guild).is_ok(), "改了判官照发");
        assert!(standing_refusal(&again, &ro::Logs::default(), &guild).is_ok(), "链上还没有名单照发");
    }

    #[test]
    fn a_roster_built_for_the_address_on_chain_is_judged_by_its_own_build_for_a_rotated_key_and_for_a_company() {
        let root = format!("0x{}", "9a".repeat(20));
        let judges = Draft::of(&Value::Obj(vec![("judges".into(), Value::Arr(vec![Value::Obj(vec![("addr".into(), Value::Str(format!("0x{}", "a1".repeat(20)))), ("since".into(), Value::Str(String::new()))])]))]));
        for (form, at) in [("a guild whose key was rotated", format!("0x{}", "7c".repeat(20))), ("a company-form guild", format!("0x{}", "c0".repeat(20)))] {
            let built = build(&judges, &at, 1, 1_700_000_000);
            assert!(built.ok, "{form}: {:?}", built.face);
            assert!(build_refusal(&built).is_none(), "{form}: the build's own judgment stands; victim: a guild that rotated its key or runs as a company, refused an estimate of a roster it may publish");
            let rechecked = v4::built_of(&built.doc, &written_address(&root));
            assert!(v4::build_refused(&rechecked, &root, 1).is_some(), "{form}: a second check against the identity root refuses it, the judgment the estimate takes no more");
        }
        let empty = build(&Draft::default(), &root, 1, 1_700_000_000);
        assert_eq!(build_refusal(&empty).is_some(), !empty.ok, "a build that fails its checks is refused by its own face");
    }

    #[test]
    fn a_rotated_member_moves_to_the_new_address_once() {
        let j = |a: &str, since: &str| Judge { addr: a.into(), since: since.into(), carried: Vec::new() };
        let mut d = Draft { judges: vec![j("0xAA00000000000000000000000000000000000001", "1"), j("0x00000000000000000000000000000000000000b2", "2")], ..Draft::default() };
        assert!(d.move_listed("0xaa00000000000000000000000000000000000001", "0x00000000000000000000000000000000000000c3"));
        assert_eq!((d.judges[0].addr.as_str(), d.judges[0].since.as_str()), ("0x00000000000000000000000000000000000000c3", "1"));
        assert!(!d.move_listed("0x00000000000000000000000000000000000000d4", "0x00000000000000000000000000000000000000e5"), "名单上没有那一行");
        assert!(!d.move_listed("0x00000000000000000000000000000000000000c3", "0x00000000000000000000000000000000000000C3"), "新旧同址");
        assert!(d.move_listed("0x00000000000000000000000000000000000000c3", "0x00000000000000000000000000000000000000b2"));
        assert_eq!(d.judges.len(), 1, "新址已在名单上:并成一行");
    }

    #[test]
    fn a_venue_row_without_a_contract_stays_out_of_the_covenant() {
        let item = |contract: &str, standard: bool| amanah::Item { chain_id: 1, contract: contract.into(), code_hash: format!("0x{}", "11".repeat(32)), standard, ..amanah::Item::default() };
        let mut d = Draft::default();
        d.terms_draft.items = vec![item("0x0000000000000000000000000000000000001234", false), item("  ", false), item("", true)];
        let venues = d.covenant_venues();
        assert_eq!(venues.len(), 1, "{venues:?}");
        assert_eq!(venues[0].get(ro::key::CONTRACT).and_then(Value::as_str), Some("0x0000000000000000000000000000000000001234"));
    }

    #[test]
    fn adopting_carries_unknown_members_at_every_level_back() {
        let (g, j1, j2, v) = ("0x1111111111111111111111111111111111111111", "0x2222222222222222222222222222222222222222", "0x3333333333333333333333333333333333333333", "0x4444444444444444444444444444444444444444");
        let doc = format!(
            r#"{{"bench":{{"protocols":["{p}"],"verifiers":[{{"addr":"{v}","name":"V","protocols":["{p}"],"x-row":1}}],"x-bench":true}},"chainId":1,"guild":"{g}","issued":5,"judges":[{{"addr":"{j1}","x-seat":"A"}},"{j2}"],"kind":"galeed.roster/1","x-root":[1]}}"#,
            p = format!("0x{}", "55".repeat(32))
        );
        let bytes = galeed::json::canonical(&galeed::json::read_open(doc.as_bytes()).unwrap()).unwrap();
        let ro::Doc::Roster(r) = ro::decode(&ro::Publication::of(g, 1, 0, &bytes)).expect("读成名录") else { panic!("不是名录") };
        let mut d = Draft::default();
        d.adopt(&r);
        assert_eq!(d.judges[0].carried, vec![("x-seat".to_string(), Value::Str("A".into()))]);
        assert_eq!(d.verifiers[0].carried, vec![("x-row".to_string(), Value::Int(1))]);
        assert_eq!(d.bench_carried, vec![("x-bench".to_string(), Value::Bool(true))]);
        let again = galeed::json::canonical(&d.doc(g, 1, 5)).unwrap();
        assert_eq!(String::from_utf8(again).unwrap(), String::from_utf8(bytes).unwrap(), "不改一字即原字节");
    }

    #[test]
    fn a_covenant_that_did_not_read_is_never_no_covenant() {
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let dir = std::env::temp_dir().join(format!("galeed-covenant-unread-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("replay.json");
        std::fs::write(&file, r#"{"rpc":{"rpc-1":[],"rpc-2":[]}}"#).unwrap();
        let args: Vec<std::ffi::OsString> = ["--replay", file.to_str().unwrap(), "--rpc", "rpc-1", "--rpc", "rpc-2"].iter().map(std::ffi::OsString::from).collect();
        let (net, eps) = crate::publish::net_with(&args, 1).unwrap();
        let got = covenant_on(&net, &eps, 1, "0x5fbdb2315678afecb367f032d93f642f64180aa3", "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf");
        assert!(matches!(&got, Err(w) if !w.is_empty()), "读不成即其拒,不当没有判法:{got:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_draft_changed_on_another_page_closes_the_publish_gate() {
        let seed = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/seed-live.json")).expect("the G2 seed reads");
        let d1 = Draft::of(&json::read_open(&seed).expect("the seed is json"));
        let g = "0x1eff47bc3a10a45d4b230b5d10e37751fe6aa718";
        let b = build(&d1, g, 1, 1_790_211_961);
        let shown = diff(&b, &ro::Logs::default(), g);
        assert!(publish_open(Some(&b), Some(&shown), Some(&d1)), "看过差异、草稿未动即开: {}", String::from_utf8_lossy(&json::canon_bytes(&b.face)));
        let mut d2 = d1.clone();
        d2.judges.pop();
        assert!(!publish_open(Some(&b), Some(&shown), Some(&d2)), "别页改了草稿而未重建即关");
        assert!(!publish_open(Some(&b), Some(&shown), None), "手上没有草稿即关");
    }

    #[test]
    fn the_latest_publication_or_nothing() {
        let g = "0x1eff47bc3a10a45d4b230b5d10e37751fe6aa718";
        let doc = |judges: &[&str]| {
            let v = Value::Obj(vec![
                ("chainId".into(), Value::Int(31337)),
                ("expires".into(), Value::Int(1_900_000_000)),
                ("guild".into(), Value::Str(g.into())),
                ("issued".into(), Value::Int(1_790_000_000)),
                ("judges".into(), Value::Arr(judges.iter().map(|j| Value::Str((*j).into())).collect())),
                ("kind".into(), Value::Str("galeed.roster/1".into())),
            ]);
            let bytes = json::canonical(&v).unwrap();
            bytes
        };
        let publication = |block: u64, bytes: Vec<u8>| ro::Publication::of(g, block, 0, &bytes);
        let old = publication(5, doc(&["0x7e5f4552091a69125d5dfcb7b8c2659029395bdf", "0x2b5ad5c4795c026514f8317c7a215e218dccd6cf"]));
        let new = publication(9, doc(&["0x7e5f4552091a69125d5dfcb7b8c2659029395bdf"]));
        let bad = ro::Publication { emitter: g.into(), block_number: 12, log_index: 0, document: b"not-a-roster".to_vec(), word: format!("0x{}", "00".repeat(32)) };
        let logs = |ps: Vec<ro::Publication>| ro::Logs { publications: ps, ..ro::Logs::default() };
        assert_eq!(latest_roster(&logs(vec![]), g).err(), Some(ADOPT_NONE));
        assert_eq!(latest_roster(&logs(vec![new.clone(), old.clone()]), g).map(|r| r.judges.len()), Ok(1), "取块号最大那一版,不看列的先后");
        assert_eq!(latest_roster(&logs(vec![old.clone(), new.clone(), bad.clone()]), g).err(), Some(ADOPT_UNREADABLE), "最新一条读不懂即整会不认,不回落");
        let mut draft = Draft::default();
        assert_eq!(adopt_into(&mut draft, &logs(vec![old.clone(), new.clone()]), 31337, g), Ok(()));
        assert_eq!(draft.judges.iter().map(|j| written_address(&j.addr)).collect::<Vec<_>>(), vec!["0x7e5f4552091a69125d5dfcb7b8c2659029395bdf".to_string()]);
        let before = draft.clone();
        assert_eq!(adopt_into(&mut draft, &logs(vec![old, new, bad]), 31337, g), Err(ADOPT_UNREADABLE));
        assert_eq!(draft, before, "refused: the draft as it was");
        assert_eq!(adopt_into(&mut Draft::default(), &logs(vec![]), 31337, g), Err(ADOPT_NONE));
    }

    #[test]
    fn a_member_never_read_is_unread_never_pending() {
        let d = std::env::temp_dir().join(format!("gl-standing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let guild = "0x3333333333333333333333333333333333333333";
        let judge = "0xd99fe5db8c992c2df6a5c37f1cb00c854218eda3";
        galeed_store::identity::bed(&d, guild).unwrap();
        assert_eq!(standing(&d, guild, 1, judge, &ro::Logs::default()), Standing::Unread, "never read");
        let dir = members_dir(&d, guild).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(leaf(&written_address(judge))), b"not a pile").unwrap();
        assert_eq!(standing(&d, guild, 1, judge, &ro::Logs::default()), Standing::Unread, "a file that does not read is unread");
        let pile = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/member-pile.json")).unwrap();
        std::fs::write(dir.join(leaf(&written_address(judge))), &pile).unwrap();
        assert_eq!(standing(&d, guild, 1, judge, &ro::Logs::default()), Standing::Pending, "read, no track of this guild");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_confirmation_never_writes_the_whole_ledger_file() {
        let d = std::env::temp_dir().join(format!("gl-copies-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let guild = "0x3333333333333333333333333333333333333333";
        let judge = "0xd99fe5db8c992c2df6a5c37f1cb00c854218eda3";
        galeed_store::identity::bed(&d, guild).unwrap();
        let raw = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/member-pile.json")).unwrap();
        let whole = v4::pile_of(&json::read_open(&raw).unwrap()).unwrap();
        let tested: Vec<Vec<u8>> = whole.iter().filter(|b| galeed_scan::fast::always(b)).cloned().collect();
        assert!(tested.len() < whole.len(), "场:快读测的比整本少");
        let dir = members_dir(&d, guild).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        keep_fast(&dir, judge, &tested).unwrap();
        assert!(member_pile(&d, guild, judge).is_none(), "没有审计即没有整本账本档");
        assert_eq!(member_copies(&d, guild, judge).map(|p| p.len()), Some(tested.len()), "名录的判读快读档");
        keep_whole(&d, guild, judge, &whole).unwrap();
        let kept = std::fs::read(dir.join(leaf(&written_address(judge)))).unwrap();
        assert_eq!(member_pile(&d, guild, judge).map(|p| p.len()), Some(whole.len()), "整本由审计落");
        assert_eq!(member_copies(&d, guild, judge).map(|p| p.len()), Some(whole.len()), "名录的判读两份的并集");
        keep_fast(&dir, judge, &tested).unwrap();
        assert_eq!(std::fs::read(dir.join(leaf(&written_address(judge)))).unwrap(), kept, "名录确认不动整本账本档");
        assert_eq!(member_copies(&d, guild, judge).map(|p| p.len()), Some(whole.len()), "确认之后仍是两份的并集");
        let _ = std::fs::remove_dir_all(&d);
        let src = include_str!("roster.rs");
        let body = &src[src.find("pub fn read_members_on(").unwrap()..];
        let body = &body[..body.find("\n}\n").unwrap()];
        assert!(body.contains("keep_fast(") && !body.contains("keep_whole(") && !body.contains("local::write("), "名录确认只落快读档");
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        walk(&root, &mut files);
        let mut callers: Vec<String> = files.iter().filter(|p| p.file_name().is_some_and(|f| f != "roster.rs")).filter(|p| std::fs::read_to_string(p).is_ok_and(|t| t.contains("keep_whole("))).map(|p| p.strip_prefix(&root).unwrap().display().to_string()).collect();
        callers.sort();
        assert_eq!(callers, vec!["guildaudit.rs".to_string()], "整本账本档只由审计的落地写(扫全 src)");
    }

    #[test]
    fn an_audit_landing_never_takes_back_a_later_confirmation() {
        let d = std::env::temp_dir().join(format!("gl-copies-order-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let guild = "0x3333333333333333333333333333333333333333";
        let judge = "0xd99fe5db8c992c2df6a5c37f1cb00c854218eda3";
        galeed_store::identity::bed(&d, guild).unwrap();
        let raw = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/member-pile.json")).unwrap();
        let whole = v4::by_seq(v4::pile_of(&json::read_open(&raw).unwrap()).unwrap());
        assert!(whole.len() > 1, "场:账本不止根条");
        let newer = whole.last().cloned().unwrap();
        let older: Vec<Vec<u8>> = whole[..whole.len() - 1].to_vec();
        let mut tested: Vec<Vec<u8>> = whole.iter().filter(|b| galeed_scan::fast::always(b)).cloned().collect();
        if !tested.contains(&newer) {
            tested.push(newer.clone());
        }
        let dir = members_dir(&d, guild).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        keep_whole(&d, guild, judge, &older).unwrap();
        assert!(!member_copies(&d, guild, judge).unwrap().contains(&newer), "场:较旧的审计没读到那条");
        keep_fast(&dir, judge, &tested).unwrap();
        assert!(member_copies(&d, guild, judge).unwrap().contains(&newer), "名录确认带进新副本");
        keep_whole(&d, guild, judge, &older).unwrap();
        assert!(member_copies(&d, guild, judge).unwrap().contains(&newer), "再一回落地,名录的判不退");
        assert!(galeed_store::local::is_file(&dir.join(fast_leaf(&written_address(judge)))), "落地不删快读档");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_covenant_read_back_republishes_what_this_tool_does_not_know() {
        let g = "0x1eff47bc3a10a45d4b230b5d10e37751fe6aa718";
        let text = "行会判法:别家工具写的正文。";
        let theirs = v4::covenant_doc(g, 31337, 1_790_000_000, 3, text, vec![], Some(Value::Obj(vec![("31337:0x0000000000000000000000000000000000000abc".into(), Value::Str("0x01".into()))]))).unwrap();
        let mut v = json::read_open(&theirs).unwrap();
        if let Value::Obj(m) = &mut v {
            m.push(("x-other".into(), Value::Obj(vec![("nested".into(), Value::Arr(vec![Value::Int(1)]))])));
            m.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
        }
        let bytes = json::canonical(&v).unwrap();
        let ro::Doc::Covenant(c) = ro::decode(&ro::Publication::of(g, 7, 0, &bytes)).unwrap() else { panic!("a covenant") };
        let mut d = Draft::default();
        d.adopt_covenant(&c);
        assert_eq!((d.terms_draft.version, d.terms_draft.text_md.as_str()), (3, text));
        let again = d.covenant_bytes(g, 31337, 1_790_000_000).unwrap();
        assert_eq!(again, bytes, "再发布逐字节同原件:正文、未识报价、未识成员原样");
        assert_eq!(d.covenant_word(), amanah::text_sha256(text));
        assert_eq!(d.covenant_bytes("0x7e5f4552091a69125d5dfcb7b8c2659029395bdf", 31337, 1).err(), None, "换了行会址即以那一会写成");
        let mut wrong = d.clone();
        wrong.covenant_carried = vec![("guild".into(), Value::Str("0x7e5f4552091a69125d5dfcb7b8c2659029395bdf".into()))];
        assert!(wrong.covenant_bytes(g, 31337, 1).is_ok(), "已有的格不被携带项盖过");
    }

    #[test]
    fn a_covenant_taken_into_an_empty_draft_lists_the_standard_venues_and_quotes_it_was_published_with() {
        let g = "0x1eff47bc3a10a45d4b230b5d10e37751fe6aa718";
        let p = amanah::kinds::presets().iter().find(|p| p.standard && p.on(1).is_some()).expect("a standard on the first chain");
        let hash = p.on(1).expect("its code").0.to_string();
        let mut q = amanah::Quote::blank(&amanah::quote_key(1, &hash, Some("0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48")), &p.quote_type);
        q.set(&[amanah::field::TOKEN], "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48");
        let other = format!("1:0x{}", "7c".repeat(32));
        let mut rows = vec![(q.key.clone(), Value::Str(galeed::hexform::encode(&q.encode().expect("encodes")))), (other.clone(), Value::Str("0x01".into()))];
        rows.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
        let bytes = v4::covenant_doc(g, 1, 1_790_000_000, 2, "terms", vec![], Some(Value::Obj(rows))).unwrap();
        let ro::Doc::Covenant(c) = ro::decode(&ro::Publication::of(g, 7, 0, &bytes)).unwrap() else { panic!("a covenant") };
        let mut d = Draft::default();
        d.adopt_covenant(&c);
        let mut items: Vec<(bool, u64, String)> = d.terms_draft.items.iter().map(|i| (i.standard, i.chain_id, i.code_hash.clone())).collect();
        items.sort();
        let mut want = vec![(true, 1, hash), (true, 1, format!("0x{}", "7c".repeat(32)))];
        want.sort();
        assert_eq!(items, want, "victim: a guild on a new computer that reads its own covenant as having no venue and no quote");
        assert_eq!(d.terms_draft.quotes.iter().map(|x| (x.key.clone(), x.cells.clone())).collect::<Vec<_>>(), vec![(q.key.clone(), q.cells.clone())], "a type known here reads whole");
        assert_eq!(d.carried_quotes.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>(), vec![other], "one whose type is not known is kept as it is");
        assert_eq!(d.covenant_bytes(g, 1, 1_790_000_000).unwrap(), bytes, "published again byte for byte");
    }

    pub(crate) const K1: &str = "0x1111111111111111111111111111111111111111";
    pub(crate) const K2: &str = "0x2222222222222222222222222222222222222222";

    pub(crate) fn said_by(p: &ro::Publication, guild: &str) -> Value {
        let mut v = json::read_open(&p.document).expect("a paper");
        if let Value::Obj(m) = &mut v {
            for (_, x) in m.iter_mut().filter(|(k, _)| k == "guild") {
                *x = Value::Str(guild.into());
            }
        }
        v
    }

    pub(crate) fn moved_record(chain: u64) -> ro::Logs {
        let roster = |g: &str, n: usize| {
            let judges: Vec<Value> = (0..n).map(|k| Value::Str(format!("0x{:040x}", 0x7e00 + k))).collect();
            json::canonical(&Value::Obj(vec![("chainId".into(), Value::Int(chain)), ("guild".into(), Value::Str(g.into())), ("issued".into(), Value::Int(1_790_000_000 + n as u64)), ("judges".into(), Value::Arr(judges)), ("kind".into(), Value::Str("galeed.roster/1".into()))])).unwrap()
        };
        let covenant = |g: &str, version: u64| json::canonical(&Value::Obj(vec![("chainId".into(), Value::Int(chain)), ("guild".into(), Value::Str(g.into())), ("issued".into(), Value::Int(1_790_000_000)), ("kind".into(), Value::Str(ro::KIND_GUILDAMANAH.into())), ("text_md".into(), Value::Str(format!("约法 {version}"))), ("version".into(), Value::Int(version))])).unwrap();
        let card = |g: &str, name: &str| json::canonical(&Value::Obj(vec![("guild".into(), Value::Str(g.into())), ("issued".into(), Value::Int(1_790_000_000)), ("kind".into(), Value::Str(ro::KIND_GUILDCARD.into())), ("name".into(), Value::Str(name.into()))])).unwrap();
        ro::Logs {
            publications: vec![
                ro::Publication::of(K1, 10, 0, &roster(K1, 1)),
                ro::Publication::of(K1, 20, 0, &roster(K1, 3)),
                ro::Publication::of(K1, 21, 0, &covenant(K1, 1)),
                ro::Publication::of(K1, 22, 0, &covenant(K1, 2)),
                ro::Publication::of(K1, 23, 0, &card(K1, "老行会")),
                ro::Publication::of(K1, 50, 0, &roster(K1, 5)),
                ro::Publication::of(K1, 51, 0, &covenant(K1, 9)),
                ro::Publication::of(K1, 52, 0, &card(K1, "冒名")),
            ],
            declarations: vec![ro::Declaration { emitter: K1.into(), block_number: 30, log_index: 0, to: K2.into() }],
            accessions: vec![ro::Accession { emitter: K2.into(), block_number: 40, log_index: 0, holder: K1.into(), root: K1.into() }],
            ..ro::Logs::default()
        }
    }

    #[test]
    fn every_version_of_the_record_is_listed_under_its_new_key() {
        let mut logs = moved_record(31337);
        let sizes = |l: &ro::Logs, g: &str| history(l, g).iter().map(|(_, r)| r.as_ref().map_or(0, |r| r.judges.len())).collect::<Vec<_>>();
        assert_eq!(sizes(&logs, K2), vec![1, 3], "victim: a guild on a new machine whose history reads no version; what the retired key put out after it was succeeded counts for nothing");
        assert_eq!(sizes(&logs, K1), sizes(&logs, K2), "one record, asked by either key");
        assert_eq!(version_blocks(&logs, K2), vec![Some(10), Some(20)]);
        assert_eq!(latest_roster(&logs, K2).map(|r| r.judges.len()), Ok(3), "the one in force is the last row of the same list");
        assert_eq!(covenant_history(&logs, 31337, K2).iter().map(|c| c.covenant.version).collect::<Vec<_>>(), vec![1, 2]);
        assert_eq!(covenant_standing(&logs, 31337, K2).map(|c| c.version), Some(2));
        assert_eq!(card_cells(&crate::namecard::standing_card(&logs, K2)).map(|c| c.name), Some("老行会".into()), "the card the record stood on, not one the retired key laid after");
        let mut draft = Draft::default();
        assert_eq!(adopt_into(&mut draft, &logs, 31337, K2), Ok(()));
        assert_eq!((draft.judges.len(), draft.terms_draft.version), (3, 2), "adopted from the same row");
        let own = build(&draft, K2, 31337, 1_790_000_100);
        assert_eq!(diff(&own, &logs, K2).diff.get(n::K_REMOVED), Some(&Value::Arr(vec![])), "compared with the same row");
        logs.publications.push(ro::Publication::of(K2, 60, 0, &v4::built_of(&own.doc, K2).bytes));
        assert_eq!(sizes(&logs, K2), vec![1, 3, 3], "the new key's own goes on after them");
    }

    #[test]
    fn removals_a_predecessor_published_are_this_records() {
        let mut logs = moved_record(31337);
        let doc = Value::Obj(vec![("chainId".into(), Value::Int(31337)), ("guild".into(), Value::Str(K1.into())), ("issued".into(), Value::Int(1)), ("judges".into(), Value::Arr(vec![])), ("kind".into(), Value::Str("galeed.roster/1".into())), (crate::complaints::REMOVALS_MEMBER.into(), Value::Obj(vec![(K2.replace('2', "3"), Value::Obj(vec![("complaint".into(), Value::Str("c1".into())), ("reason".into(), Value::Str("x".into()))]))]))]);
        logs.publications.push(ro::Publication::of(K1, 25, 0, &json::canonical(&doc).unwrap()));
        assert_eq!(published_removals(&logs, K2), vec![(K2.replace('2', "3"), "c1".to_string())], "victim: a guild on its new key whose removal, carried out under the old one, reads as never published");
    }

    #[test]
    fn the_history_lists_roster_candidates_alone() {
        let g = "0x3333333333333333333333333333333333333333";
        let roster = format!(r#"{{"chainId":31337,"guild":"{g}","issued":1,"judges":[],"kind":"galeed.roster/1"}}"#);
        let declared = galeed_payout::doc::document_bytes(Some(&galeed_payout::doc::Issue { guild: g.into(), issued: 2 }), &galeed_payout::doc::Body::Referral(galeed_payout::doc::Referral { chain_id: 31337, broker: "0x1111111111111111111111111111111111111111".into(), from: 1, until: 2, schedule: vec![galeed_payout::doc::Segment { bps: 1250, days: Some(90) }], to: galeed_payout::doc::ReferralTo::Split { guild: None }, replaces: None, note_md: None })).unwrap();
        let card = format!(r#"{{"guild":"{g}","kind":"galeed.guildcard/1"}}"#);
        let unknown = format!(r#"{{"guild":"{g}","kind":"example.other/1"}}"#);
        let logs = ro::Logs {
            publications: vec![
                ro::Publication::of(g, 5, 0, roster.as_bytes()),
                ro::Publication::of(g, 6, 0, &declared),
                ro::Publication::of(g, 7, 0, card.as_bytes()),
                ro::Publication::of(g, 8, 0, unknown.as_bytes()),
                ro::Publication::of(g, 9, 0, b"not json"),
            ],
            ..ro::Logs::default()
        };
        assert_eq!(version_blocks(&logs, g), vec![Some(5), Some(9)], "名单候选只有名单与读不出的那一条");
        assert_eq!(history(&logs, g).len(), 2);
        assert_eq!(galeed_cli::v4::versions(&logs, g).len(), 2, "命令行的名单历史同一判");
        assert!(history(&logs, g)[0].1.is_some(), "第一行读成名单");
        assert!(history(&logs, g)[1].1.is_none(), "读不出的一行仍列着");
    }
}
