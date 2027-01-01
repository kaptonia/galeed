use crate::lang::Key;
use crate::publish::{Step, Wire};
use crate::roles::Role;
use crate::publish::referral::Issued;
use galeed::json::Value;
use galeed_payout::doc::{Body, Client, Dues, Referral};
use galeed_payout::law;
use galeed_seal::ground::{Chain, Standing};
use std::path::{Path, PathBuf};

pub const R_NO_HOME: &str = "align.no-home";
pub const R_NO_NODE: &str = "align.no-node";
pub const R_NOT_SENT: &str = "align.not-sent";
pub const R_NO_CHAIN: &str = "align.no-chain";
pub const R_TEST_MODE: &str = "align.test-mode";
pub const R_IN_FLIGHT: &str = "align.in-flight";
pub const R_CARRY_OTHER: &str = "align.carry-other";
pub const R_NO_GAS: &str = "align.no-gas";
pub const R_FIRST_CHAIN: &str = "align.first-chain";
pub const R_LISTED: &str = "align.listed";
pub const R_CONTRACTS: &str = "align.contracts";
pub const R_NOT_ADDED: &str = "align.not-added";
pub const R_FEW_NODES: &str = "align.few-nodes";
pub const R_LEFT: &str = "align.left";
pub const R_START_UNFOUND: &str = "align.start-unfound";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Thing {
    Moves,
    Amanah,
    Doc,
    Status,
    Card,
    Roster,
    Covenant,
    Service,
    Members,
    Referral,
    Rulings,
}

impl Thing {
    pub const ALL: [Thing; 11] = [Thing::Moves, Thing::Amanah, Thing::Doc, Thing::Status, Thing::Card, Thing::Roster, Thing::Covenant, Thing::Service, Thing::Members, Thing::Referral, Thing::Rulings];

    pub fn of(seat: Role) -> &'static [Thing] {
        match seat {
            Role::Judge => &[Thing::Moves, Thing::Amanah, Thing::Doc, Thing::Status, Thing::Rulings, Thing::Referral],
            Role::Guild => &[Thing::Moves, Thing::Card, Thing::Roster, Thing::Covenant, Thing::Status, Thing::Members, Thing::Referral],
            Role::Verifier => &[Thing::Moves, Thing::Service],
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Thing::Moves => "moves",
            Thing::Amanah => "amanah",
            Thing::Doc => "doc",
            Thing::Status => "status",
            Thing::Card => "card",
            Thing::Roster => "roster",
            Thing::Covenant => "covenant",
            Thing::Service => "service",
            Thing::Members => "members",
            Thing::Referral => "referral",
            Thing::Rulings => "rulings",
        }
    }

    pub fn of_word(w: &str) -> Option<Thing> {
        Thing::ALL.into_iter().find(|t| t.word() == w)
    }

    pub fn label(self) -> Key {
        match self {
            Thing::Moves => Key::AlignMoves,
            Thing::Amanah => Key::AlignAmanah,
            Thing::Doc => Key::AlignDoc,
            Thing::Status => Key::AlignStatus,
            Thing::Card => Key::ToolsCard,
            Thing::Roster => Key::AlignRoster,
            Thing::Covenant => Key::GuildTabTerms,
            Thing::Service => Key::AlignService,
            Thing::Members => Key::AlignMembers,
            Thing::Referral => Key::RefDetailTitle,
            Thing::Rulings => Key::RailVerdicts,
        }
    }

    pub fn sends(self) -> bool {
        self.along() != Along::Unsent
    }

    pub fn along(self) -> Along {
        match self {
            Thing::Moves => Along::Carry,
            Thing::Amanah => Along::Press(&[("Anchor", Role::Judge), ("JoinGuild", Role::Judge)]),
            Thing::Doc => Along::Press(&[("Register", Role::Judge), ("DocRepublish", Role::Judge)]),
            Thing::Status => Along::Press(&[("SetStatus", Role::Judge), ("RosterStatus", Role::Guild)]),
            Thing::Card => Along::Press(&[("CardPublish", Role::Guild)]),
            Thing::Roster => Along::Press(&[("RosterPublish", Role::Guild)]),
            Thing::Covenant => Along::Press(&[("CovenantPublish", Role::Guild)]),
            Thing::Service => Along::Service,
            Thing::Members => Along::Unsent,
            Thing::Rulings => Along::ByHand,
            Thing::Referral => Along::Press(&[("ReferralDeclare", Role::Judge), ("ReferralClient", Role::Judge), ("ReferralPublish", Role::Guild), ("ReferralClientPublish", Role::Guild), ("DuesPublish", Role::Guild)]),
        }
    }

    pub fn pressed_by(name: &str) -> Option<(Thing, Role)> {
        Thing::ALL.into_iter().find_map(|t| match t.along() {
            Along::Press(by) => by.iter().find(|(n, _)| *n == name).map(|(_, r)| (t, *r)),
            _ => None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Along {
    Press(&'static [(&'static str, Role)]),
    Carry,
    Service,
    Unsent,
    ByHand,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Have {
    In,
    Absent,
    Lack(Vec<String>),
    Unread(String),
}

impl Have {
    pub fn word(&self) -> &'static str {
        match self {
            Have::In => "in",
            Have::Absent => "absent",
            Have::Lack(_) => "lack",
            Have::Unread(_) => "unread",
        }
    }

    pub fn owed(&self) -> bool {
        matches!(self, Have::Absent | Have::Lack(_))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub chain: u64,
    pub thing: Thing,
    pub have: Have,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub rows: Vec<Row>,
    pub sent: Vec<(u64, Thing, Step)>,
    pub unquoted: Vec<(u64, String)>,
    pub twins: Vec<(u64, Vec<(String, String)>)>,
}

impl Shown {
    pub fn lacking(&self) -> Vec<&Row> {
        self.rows.iter().filter(|r| r.have.owed() && r.thing.sends()).collect()
    }

    pub fn named(&self) -> Vec<&Row> {
        self.rows.iter().filter(|r| r.have.owed() && !r.thing.sends()).collect()
    }

    pub fn unread(&self) -> Vec<&Row> {
        self.rows.iter().filter(|r| matches!(r.have, Have::Unread(_))).collect()
    }

    pub fn aligned(&self) -> bool {
        self.rows.iter().all(|r| r.have == Have::In)
    }

    pub fn face(&self) -> Value {
        let row = |r: &Row| {
            let mut m = vec![
                ("chain".to_string(), Value::Int(r.chain)),
                ("item".to_string(), Value::Str(r.thing.word().to_string())),
                ("state".to_string(), Value::Str(r.have.word().to_string())),
            ];
            match &r.have {
                Have::Lack(ids) if !ids.is_empty() => m.push(("missing".to_string(), Value::Arr(ids.iter().map(|x| Value::Str(x.clone())).collect()))),
                Have::Unread(why) => m.push(("why".to_string(), Value::Str(why.clone()))),
                _ => {}
            }
            Value::Obj(m)
        };
        let sent = |(c, t, s): &(u64, Thing, Step)| {
            let mut m = vec![("chain".to_string(), Value::Int(*c)), ("item".to_string(), Value::Str(t.word().to_string())), ("ok".to_string(), Value::Bool(s.ok))];
            if !s.ok {
                m.push(("why".to_string(), Value::Str(s.says.clone())));
            }
            Value::Obj(m)
        };
        Value::Obj(vec![
            ("aligned".to_string(), Value::Bool(self.aligned())),
            ("rows".to_string(), Value::Arr(self.rows.iter().map(row).collect())),
            ("sent".to_string(), Value::Arr(self.sent.iter().map(sent).collect())),
            (UNQUOTED.to_string(), Value::Arr(self.unquoted.iter().map(|(c, v)| Value::Obj(vec![("chain".to_string(), Value::Int(*c)), ("venue".to_string(), Value::Str(v.clone())), (galeed_cli::names::K_THEN.to_string(), Value::Str(quote_redo(*c)))])).collect())),
        ])
    }

    pub fn left(&self, entry: Option<&str>) -> usize {
        let went = self.sent.iter().any(|(_, _, s)| s.ok);
        let short = |h: &Have| match (h, entry) {
            (Have::In, _) => false,
            (Have::Lack(ids), Some(id)) => ids.iter().any(|x| x.eq_ignore_ascii_case(id)),
            (Have::Unread(_), Some(_)) => !went,
            _ => true,
        };
        self.rows.iter().filter(|r| short(&r.have)).count()
    }

    pub fn of_face(v: &Value) -> Option<Shown> {
        let Value::Arr(rows) = v.get("rows")? else { return None };
        let text = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).map(str::to_string);
        let chain = |x: &Value| match x.get("chain") {
            Some(Value::Int(c)) => Some(*c),
            _ => None,
        };
        let rows = rows
            .iter()
            .filter_map(|x| {
                let thing = Thing::of_word(&text(x, "item")?)?;
                let have = match text(x, "state")?.as_str() {
                    "in" => Have::In,
                    "absent" => Have::Absent,
                    "lack" => Have::Lack(match x.get("missing") {
                        Some(Value::Arr(a)) => a.iter().filter_map(|i| i.as_str().map(str::to_string)).collect(),
                        _ => Vec::new(),
                    }),
                    _ => Have::Unread(text(x, "why").unwrap_or_default()),
                };
                Some(Row { chain: chain(x)?, thing, have })
            })
            .collect();
        let sent = match v.get("sent") {
            Some(Value::Arr(a)) => a
                .iter()
                .filter_map(|x| {
                    let ok = x.get("ok") == Some(&Value::Bool(true));
                    Some((chain(x)?, Thing::of_word(&text(x, "item")?)?, Step { ok, says: text(x, "why").unwrap_or_default(), entry_id: String::new() }))
                })
                .collect(),
            _ => Vec::new(),
        };
        let unquoted = match v.get(UNQUOTED) {
            Some(Value::Arr(a)) => a.iter().filter_map(|x| Some((chain(x)?, text(x, "venue")?))).collect(),
            _ => Vec::new(),
        };
        Some(Shown { rows, sent, unquoted, twins: Vec::new() })
    }
}

pub const UNQUOTED: &str = "unquoted";

pub fn unquoted_in(body: &Value, chains: &[u64]) -> Vec<(u64, String)> {
    let keys: Vec<(u64, String)> = match body.get(crate::amanah::member::QUOTES) {
        Some(Value::Obj(q)) => q.iter().filter_map(|(k, _)| {
            let mut parts = k.split(crate::amanah::KEY_SEP);
            Some((parts.next()?.parse().ok()?, parts.next()?.to_ascii_lowercase()))
        }).collect(),
        _ => Vec::new(),
    };
    let mut out = Vec::new();
    for key in ITEMS {
        let Some(Value::Arr(items)) = body.get(key) else { continue };
        for i in items {
            let Some(c) = int_of(i, "chainId").filter(|c| chains.contains(c)) else { continue };
            let member = if key == crate::amanah::member::STANDARDS { "codeHash" } else { "contract" };
            let Some(id) = i.get(member).and_then(Value::as_str).map(str::to_ascii_lowercase) else { continue };
            if !keys.iter().any(|(kc, kid)| *kc == c && *kid == id) && !out.contains(&(c, id.clone())) {
                out.push((c, id));
            }
        }
    }
    out
}

fn unquoted_on(seat: &Seat, chains: &[u64]) -> Vec<(u64, String)> {
    if seat.role != Role::Judge {
        return Vec::new();
    }
    let personal = crate::amanah::versions(&seat.ledger()).into_iter().filter(|v| v.track == galeed_cli::names::TRACK_PERSONAL).max_by_key(|v| v.seq);
    personal.map_or_else(Vec::new, |v| unquoted_in(&v.body, chains))
}

#[derive(Clone, Debug)]
pub struct Seat {
    pub data: PathBuf,
    pub account: String,
    pub me: String,
    pub role: Role,
}

impl Seat {
    pub fn of(data: &Path, key: &str, role: Role) -> Seat {
        Seat { data: data.to_path_buf(), account: crate::account::root_of(data, key), me: key.to_ascii_lowercase(), role }
    }

    pub fn here(data: &Path, key: &str) -> Seat {
        let mut seat = Seat::of(data, key, Role::Judge);
        let held = galeed_cli::vault_own::port().identities().ok().and_then(|ids| ids.into_iter().find(|i| i.address.eq_ignore_ascii_case(key) || i.current.eq_ignore_ascii_case(key)).map(|i| i.seat));
        match held.and_then(|s| Role::ALL.into_iter().find(|r| r.as_str() == s)) {
            Some(r) => seat.role = r,
            None => {
                if let Some(s) = seat.settings() {
                    seat.role = s.role;
                }
            }
        }
        seat
    }

    fn home(&self) -> Option<crate::home::Home> {
        crate::endpoints::family_home(&self.data, &self.account)
    }

    pub fn settings(&self) -> Option<crate::settings::Settings> {
        crate::settings::Settings::read(&self.home()?).ok()
    }

    pub fn set(&self) -> Vec<u64> {
        self.settings().map(|s| crate::placing::set_of(&s)).unwrap_or_default()
    }

    pub fn line(&self, chain: u64) -> Option<Wire> {
        crate::endpoints::chain_line(&self.data, &self.account, chain)
    }

    fn ledger(&self) -> Vec<crate::ledger::Row> {
        crate::ledger::read(&self.data, &self.account).rows().map(|r| r.to_vec()).unwrap_or_default()
    }
}

fn kind_of(r: &crate::ledger::Row) -> Option<galeed::tokens::EntryType> {
    galeed::entry::check(&r.bytes).ok().map(|e| e.kind)
}

pub fn moves(rows: &[crate::ledger::Row]) -> Vec<String> {
    let mut out: Vec<&crate::ledger::Row> = rows.iter().filter(|r| matches!(kind_of(r), Some(galeed::tokens::EntryType::Succession | galeed::tokens::EntryType::Migration))).collect();
    out.sort_by_key(|r| r.seq);
    out.into_iter().map(|r| r.entry_id.to_ascii_lowercase()).collect()
}

pub fn versions(rows: &[crate::ledger::Row]) -> Vec<String> {
    let mut out: Vec<&crate::ledger::Row> = rows.iter().filter(|r| matches!(kind_of(r), Some(galeed::tokens::EntryType::Amanah))).collect();
    out.sort_by_key(|r| r.seq);
    out.into_iter().map(|r| r.entry_id.to_ascii_lowercase()).collect()
}

pub fn doc_bytes(data: &Path, account: &str) -> Option<Vec<u8>> {
    galeed_store::local::read_opt(&crate::amanah::doc_path(data, account)?).ok().flatten()
}

fn kept_entry(seat: &Seat) -> Option<String> {
    crate::publish::republish_entry(&seat.data, &seat.account).ok().flatten()
}

pub fn doc_owed(seat: &Seat) -> Option<String> {
    if seat.role != Role::Judge || doc_bytes(&seat.data, &seat.account).is_some() {
        return None;
    }
    let entries: Vec<Vec<u8>> = seat.ledger().iter().map(|r| r.bytes.clone()).collect();
    if galeed_cli::v3::latest_personal(&entries).is_some() || galeed_cli::v3::guild_copies(&entries).is_empty() {
        return None;
    }
    galeed_cli::v3::doc_entry(&entries, galeed_cli::v3::DocPick::Kept(None)).ok()
}

fn all_of(set: &[u64], chain: u64) -> Vec<u64> {
    let mut all = set.to_vec();
    if !all.contains(&chain) {
        all.push(chain);
    }
    all
}

fn doc_or_owed(seat: &Seat, set: &[u64]) -> Option<Vec<u8>> {
    if let Some(doc) = doc_bytes(&seat.data, &seat.account) {
        return Some(doc);
    }
    let entry = doc_owed(seat)?;
    let entries: Vec<Vec<u8>> = seat.ledger().iter().map(|r| r.bytes.clone()).collect();
    let material = galeed_cli::basisgen::SeatMaterial::of(&seat.account, &entries);
    let parts: Vec<Value> = set.iter().filter_map(|c| seat.line(*c).map(|l| material.window(*c, Some(&l.registry), 0))).collect();
    let basis = galeed_cli::basisgen::merge(&parts, &std::collections::BTreeMap::new());
    crate::amanah::judge_doc(&seat.me, 0, &entry, &seat.account, basis, &crate::amanah::Card::read(&seat.data, &seat.account)).ok()
}

fn word_of(bytes: &[u8]) -> String {
    galeed::hexform::encode(&galeed::cryptox::keccak256(bytes))
}

#[derive(Clone, Debug, Default)]
struct Want {
    moves: Vec<String>,
    moved: bool,
    versions: Vec<String>,
    rulings: Vec<String>,
    doc: Option<String>,
    doc_owed: bool,
    status: Option<bool>,
    card: Option<(Option<String>, Option<String>, Option<String>)>,
    roster: Option<(Vec<String>, Option<Value>)>,
    covenant: Option<(u64, String)>,
    service: Option<Vec<String>>,
    members: Vec<(String, String)>,
    referral: Option<Vec<Said>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub id: String,
    pub body: Body,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct There {
    pub placed: Vec<Said>,
    pub minted: Vec<Said>,
    pub now: u64,
    pub dues: Option<Dues>,
}

pub fn carried_on(replaces: Option<&str>) -> bool {
    replaces.map(str::trim).is_none_or(str::is_empty)
}

fn declared_for(b: &Body, now: u64) -> bool {
    matches!(b, Body::Referral(r) if carried_on(r.replaces.as_deref()) && r.until >= now)
}

pub fn wants(i: &Issued, now: u64) -> Vec<Said> {
    let chain = i.publisher.chain;
    let said = |id: &str, body: Body| Said { id: id.to_string(), body };
    let mut out: Vec<Said> = i.publisher.declarations.iter().filter(|d| d.doc.chain_id == chain).map(|d| said(&d.id, Body::Referral(d.doc.clone()))).chain(i.unplaced.iter().map(|(id, b)| said(id, b.clone()))).filter(|x| declared_for(&x.body, now)).collect();
    let noted = i.publisher.notes.iter().filter(|x| i.running(x, now).is_some()).map(|x| said(&x.id, Body::Client(x.doc.clone()))).chain(i.unplaced.iter().map(|(id, b)| said(id, b.clone())));
    let under: Vec<Said> = noted.filter(|x| matches!(&x.body, Body::Client(c) if out.iter().any(|d| d.id == c.declaration))).collect();
    out.extend(under);
    if let Some((id, d)) = law::dues_current(&i.publisher, None).and_then(|d| Some((&d.id, d.doc.as_ref()?))).filter(|(_, d)| d.chain_id == chain) {
        out.push(said(id, Body::Dues(d.clone())));
    }
    out
}

pub fn there(i: &Issued, now: u64) -> There {
    let placed = |id: &str, body: Body| Said { id: id.to_string(), body };
    let p = &i.publisher;
    There {
        placed: p.declarations.iter().filter(|d| i.lines.stands(&d.id).is_some()).map(|d| placed(&d.id, Body::Referral(d.doc.clone()))).chain(p.notes.iter().filter(|d| i.running(d, now).is_some()).map(|d| placed(&d.id, Body::Client(d.doc.clone())))).chain(p.dues.iter().filter_map(|d| Some(placed(&d.id, Body::Dues(d.doc.clone()?))))).collect(),
        minted: i.unplaced.iter().map(|(id, b)| placed(id, b.clone())).collect(),
        now,
        dues: law::dues_current(p, None).and_then(|d| d.doc.clone()),
    }
}

pub fn twin_on(b: &Body, chain: u64, declaration: Option<&str>) -> Body {
    match b.clone() {
        Body::Referral(r) => Body::Referral(Referral { chain_id: chain, ..r }),
        Body::Dues(d) => Body::Dues(Dues { chain_id: chain, ..d }),
        Body::Client(c) => Body::Client(Client { declaration: declaration.map_or(c.declaration, str::to_string), ..c }),
        other => other,
    }
}

fn alike(a: &Body, b: &Body) -> bool {
    match (a, b) {
        (Body::Referral(x), Body::Referral(y)) => Referral { chain_id: 0, note_md: None, ..x.clone() } == Referral { chain_id: 0, note_md: None, ..y.clone() },
        (Body::Dues(x), Body::Dues(y)) => Dues { chain_id: 0, note_md: None, ..x.clone() } == Dues { chain_id: 0, note_md: None, ..y.clone() },
        _ => false,
    }
}

fn twin_in<'a>(all: &'a [Said], want: &Body) -> Option<&'a Said> {
    all.iter().find(|x| alike(&x.body, want))
}

fn note_in<'a>(all: &'a [Said], twin: &str, client: &Client) -> Option<&'a Said> {
    all.iter().find(|x| matches!(&x.body, Body::Client(c) if c.declaration == twin && c.client == client.client && c.until >= client.until))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Noted {
    pub chain: u64,
    pub id: Option<String>,
    pub tx: Option<String>,
    pub block: Option<u64>,
    pub at: Option<u64>,
}

pub fn noted_on(all: &[&Issued], declaration: &str, note: &str) -> Vec<Noted> {
    let declared = |i: &Issued| -> Vec<Said> { i.publisher.declarations.iter().map(|d| Said { id: d.id.clone(), body: Body::Referral(d.doc.clone()) }).chain(i.unplaced.iter().map(|(id, body)| Said { id: id.clone(), body: body.clone() })).collect() };
    let Some(under) = all.iter().find_map(|i| declared(i).into_iter().find(|d| d.id.eq_ignore_ascii_case(declaration))) else { return Vec::new() };
    let twin = |i: &Issued| declared(i).into_iter().find(|d| d.id == under.id || alike(&d.body, &under.body)).map(|d| d.id);
    let notes = |i: &Issued, on: &str| -> Vec<(Client, Noted)> {
        let chain = i.publisher.chain;
        let placed = i.clients_under(on).map(|x| (x.doc.clone(), Noted { chain, id: Some(x.id.clone()), tx: i.txs.get(&x.id).cloned(), block: Some(x.position.0), at: Some(x.time) }));
        let waiting = i.unplaced.iter().filter_map(|(id, b)| match b {
            Body::Client(c) if c.declaration == on => Some((c.clone(), Noted { chain, id: Some(id.clone()), tx: None, block: None, at: None })),
            _ => None,
        });
        placed.chain(waiting).collect()
    };
    let same = |a: &Client, b: &Client| a.client.eq_ignore_ascii_case(&b.client) && a.until == b.until;
    let of = |x: &Noted| x.id.as_deref().is_some_and(|id| id.eq_ignore_ascii_case(note));
    let Some((asked, nth)) = all.iter().find_map(|i| {
        let mine = notes(i, &twin(i)?);
        let at = mine.iter().position(|(_, x)| of(x))?;
        let asked = mine[at].0.clone();
        let nth = mine[..at].iter().filter(|(c, _)| same(c, &asked)).count();
        Some((asked, nth))
    }) else { return Vec::new() };
    all.iter()
        .map(|i| {
            let here = twin(i).map(|on| notes(i, &on)).unwrap_or_default();
            let exact = here.iter().filter(|(c, _)| same(c, &asked)).nth(nth);
            let longer = || here.iter().find(|(c, _)| c.client.eq_ignore_ascii_case(&asked.client) && c.until > asked.until);
            exact.or_else(longer).map_or(Noted { chain: i.publisher.chain, id: None, tx: None, block: None, at: None }, |(_, x)| x.clone())
        })
        .collect()
}

fn placed_twin<'a>(want: &[Said], on: &'a There, w: &Said) -> Option<&'a str> {
    let id = match &w.body {
        Body::Client(c) => {
            let under = want.iter().find(|d| d.id == c.declaration).and_then(|d| twin_in(&on.placed, &d.body))?;
            note_in(&on.placed, &under.id, c)?
        }
        b => twin_in(&on.placed, b)?,
    };
    Some(&id.id)
}

fn twins(want: &[Said], on: &There) -> Vec<(String, String)> {
    want.iter().filter_map(|w| Some((w.id.clone(), placed_twin(want, on, w)?.to_string()))).collect()
}

fn said_before(want: &[Said], at: usize) -> bool {
    let of = |id: &str| want.iter().find(|d| d.id == id).map(|d| &d.body);
    want[..at].iter().any(|e| match (&e.body, &want[at].body) {
        (Body::Client(x), Body::Client(y)) => x.client == y.client && x.until >= y.until && of(&x.declaration).zip(of(&y.declaration)).is_some_and(|(a, b)| alike(a, b)),
        (a, b) => alike(a, b),
    })
}

pub fn lack(want: &[Said], on: &There) -> Vec<String> {
    let landed = |id: &str| want.iter().find(|w| w.id == id).and_then(|w| twin_in(&on.placed, &w.body)).map(|t| t.id.clone());
    let none_run = on.dues.as_ref().is_none_or(|x| x.until < on.now);
    want.iter()
        .enumerate()
        .filter(|(at, _)| !said_before(want, *at))
        .filter_map(|(_, w)| match &w.body {
            Body::Client(c) => match landed(&c.declaration) {
                Some(t) if note_in(&on.placed, &t, c).is_some() => None,
                Some(t) => Some(note_in(&on.minted, &t, c).map_or_else(|| w.id.clone(), |n| n.id.clone())),
                None => Some(w.id.clone()),
            },
            Body::Dues(d) if d.until <= on.now.saturating_add(crate::publish::referral::STOP_MARGIN) && none_run => None,
            b @ Body::Dues(_) if on.dues.as_ref().is_some_and(|x| !alike(&Body::Dues(x.clone()), b)) => Some(w.id.clone()),
            b if twin_in(&on.placed, b).is_some() => None,
            b => Some(twin_in(&on.minted, b).map_or_else(|| w.id.clone(), |t| t.id.clone())),
        })
        .collect()
}

fn issued_on(seat: &Seat, w: &Wire) -> Result<Issued, String> {
    let (net, eps) = net_of(w)?;
    let registry = w.registry.trim().to_ascii_lowercase();
    if seat.role == Role::Guild {
        return crate::publish::referral::guild_issued_now(Some((&seat.data, &seat.account)), &net, &eps, w.chain_id, &registry, &seat.me);
    }
    let src = crate::publish::payout::Sources::open(&seat.data, &seat.account, &net, &eps, w.chain_id, &registry)?;
    crate::publish::referral::own_issued(&src, &seat.data, &seat.account)
}

fn nothing_reached(seat: &Seat, chain: u64, i: &Issued) -> bool {
    if seat.role == Role::Guild {
        return i.publisher.reaches() == Some(false);
    }
    crate::publish::referral::version_in_force(&seat.data, &seat.account).is_ok_and(|v| !galeed_payout::publisher::covenant_reaches(&v.body, chain))
}

fn wanted(seat: &Seat, first: &Wire) -> Result<Vec<Said>, String> {
    if seat.role == Role::Judge && !seat.ledger().iter().any(|r| r.kind == galeed_payout::KIND) {
        return Ok(Vec::new());
    }
    Ok(wants(&issued_on(seat, first)?, wall_now()))
}

struct Read {
    logs: Result<galeed_roster::Logs, String>,
    held: Result<Vec<String>, String>,
    book: Result<Option<String>, String>,
    service: Result<Vec<String>, String>,
    members: Vec<(String, Result<String, String>)>,
    referral: Result<Reached, String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Reached {
    lack: Vec<String>,
    twins: Option<Vec<(String, String)>>,
}

impl Read {
    fn failed(e: &str, want: &Want) -> Read {
        Read { logs: Err(e.to_string()), held: Err(e.to_string()), book: Err(e.to_string()), service: Err(e.to_string()), members: want.members.iter().map(|(m, _)| (m.clone(), Err(e.to_string()))).collect(), referral: Err(e.to_string()) }
    }
}

fn wall_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn net_of(w: &Wire) -> Result<(galeed_cli::net::Net, galeed_chain::endpoints::Endpoints), String> {
    crate::publish::net_with_wire(w)
}

fn senders(seat: &Seat) -> Vec<[u8; 20]> {
    let mut out: Vec<[u8; 20]> = Vec::new();
    let mut add = |a: &str| {
        if let Some(b) = galeed::hexform::decode(a).and_then(|b| <[u8; 20]>::try_from(b).ok()) {
            if !out.contains(&b) {
                out.push(b);
            }
        }
    };
    add(&seat.me);
    add(&seat.account);
    if let Some((root, dir)) = crate::publish::ledger_at(&seat.data, &seat.account) {
        for k in galeed_cli::ledger::lineage_keys(&dir, &root) {
            add(&k);
        }
    }
    out
}

fn held_on(seat: &Seat, w: &Wire, ids: &[String]) -> Result<Vec<String>, String> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let (net, eps) = net_of(w)?;
    let registry = galeed::hexform::decode(&w.registry).and_then(|b| <[u8; 20]>::try_from(b).ok()).ok_or_else(|| crate::publish::SHAPE.to_string())?;
    let hashes: Vec<[u8; 32]> = ids.iter().filter_map(|i| galeed::hexform::decode(i).and_then(|b| <[u8; 32]>::try_from(b).ok())).collect();
    let items: Vec<Vec<u8>> = seat.ledger().into_iter().map(|r| r.bytes).collect();
    let all = senders(seat);
    let me = all.first().copied().unwrap_or([0u8; 20]);
    crate::retire::held_on_chain(&net, &eps, w.chain_id, &registry, &me, &all, &items, &hashes, None).map(|h| h.into_iter().map(|(id, _)| id.to_ascii_lowercase()).collect())
}

fn read_on(seat: &Seat, w: &Wire, things: &[Thing], want: &Want) -> Read {
    let mut r = Read { logs: Err(String::new()), held: Ok(Vec::new()), book: Ok(None), service: Ok(Vec::new()), members: Vec::new(), referral: Ok(Reached::default()) };
    let opened = net_of(w);
    let (net, eps) = match opened {
        Ok(x) => x,
        Err(e) => {
            return Read::failed(&e, want);
        }
    };
    if let Some(said) = want.referral.as_ref().filter(|w| things.contains(&Thing::Referral) && !w.is_empty()) {
        r.referral = issued_on(seat, w).map(|i| {
            let on = there(&i, wall_now());
            if nothing_reached(seat, w.chain_id, &i) { Reached::default() } else { Reached { lack: lack(said, &on), twins: Some(twins(said, &on)) } }
        });
    }
    if things.iter().any(|t| matches!(t, Thing::Doc | Thing::Status | Thing::Card | Thing::Roster | Thing::Covenant)) {
        r.logs = galeed_cli::v4::identity_logs(&net, &eps, w.chain_id, &w.registry.trim().to_ascii_lowercase(), 0, std::slice::from_ref(&seat.me)).map(|(l, _)| l).map_err(|f| crate::roster::reason_of(&f));
    }
    if things.iter().any(|t| matches!(t, Thing::Moves | Thing::Amanah | Thing::Rulings)) {
        let ids: Vec<String> = want.moves.iter().chain(want.versions.iter()).chain(want.rulings.iter()).cloned().collect();
        r.held = held_on(seat, w, &ids);
    }
    if want.moved && things.contains(&Thing::Moves) {
        r.book = crate::moves::left_on_book(&seat.data, &seat.account, &net, &eps, w);
    }
    if things.contains(&Thing::Service) {
        r.service = galeed_cli::service::reading(&net, &eps, w.chain_id, &w.registry, &seat.me).map(|(x, _, _)| crate::served::Said::of(&x).serves().to_vec()).map_err(|f| crate::roster::reason_of(&f));
    }
    if things.contains(&Thing::Members) {
        r.members = want.members.iter().map(|(m, _)| (m.clone(), galeed_cli::v4::current_of(&net, &eps, w.chain_id, m).map(|c| c.to_ascii_lowercase()).map_err(|f| crate::roster::reason_of(&f)))).collect();
    }
    r
}

fn card_of(logs: &galeed_roster::Logs, me: &str) -> Option<(Option<String>, Option<String>, Option<String>)> {
    match galeed_roster::decode(logs.candidate_of(me, galeed_roster::Kind::Guildcard)?) {
        Ok(galeed_roster::Doc::GuildCard(c)) => Some((c.name, c.home, c.note_md)),
        _ => None,
    }
}

fn roster_of(logs: &galeed_roster::Logs, me: &str) -> Option<(Vec<String>, Option<Value>)> {
    match galeed_roster::decode(logs.candidate_of(me, galeed_roster::Kind::Roster)?) {
        Ok(galeed_roster::Doc::Roster(r)) => {
            let mut judges: Vec<String> = r.judges.iter().map(|j| j.to_ascii_lowercase()).collect();
            judges.sort();
            Some((judges, r.bench))
        }
        _ => None,
    }
}

fn covenant_of(logs: &galeed_roster::Logs, me: &str) -> Option<(u64, String)> {
    match galeed_roster::decode(logs.candidate_of(me, galeed_roster::Kind::Guildamanah)?) {
        Ok(galeed_roster::Doc::Covenant(c)) => Some((c.version, c.sha256)),
        _ => None,
    }
}

fn judged(thing: Thing, want: &Want, read: &Read, me: &str) -> Option<Have> {
    let logs = || read.logs.as_ref().map_err(|e| Have::Unread(e.clone()));
    let pick = |ids: &[String]| -> Have {
        match &read.held {
            Err(e) => Have::Unread(e.clone()),
            Ok(held) => {
                let lack: Vec<String> = ids.iter().filter(|i| !held.contains(i)).cloned().collect();
                if lack.is_empty() { Have::In } else { Have::Lack(lack) }
            }
        }
    };
    let same = |ok: bool| if ok { Have::In } else { Have::Lack(Vec::new()) };
    let held = |got: Option<bool>| match got {
        None => Have::Absent,
        Some(ok) => same(ok),
    };
    Some(match thing {
        Thing::Moves => {
            if want.moves.is_empty() && !want.moved {
                return None;
            }
            match (&read.book, pick(&want.moves)) {
                (Err(why), _) => Have::Unread(why.clone()),
                (Ok(None), entries) => entries,
                (Ok(Some(_)), Have::Unread(why)) => Have::Unread(why),
                (Ok(Some(old)), Have::Lack(entries)) => Have::Lack(std::iter::once(old.clone()).chain(entries).collect()),
                (Ok(Some(old)), _) => Have::Lack(vec![old.clone()]),
            }
        }
        Thing::Amanah => {
            if want.versions.is_empty() {
                return None;
            }
            pick(&want.versions)
        }
        Thing::Rulings => {
            if want.rulings.is_empty() {
                return None;
            }
            pick(&want.rulings)
        }
        Thing::Doc => {
            if want.doc.is_none() && !want.doc_owed {
                return None;
            }
            match logs() {
                Err(h) => h,
                Ok(l) => {
                    let got = l.candidate_of(me, galeed_roster::Kind::Judge).map(|p| want.doc.as_ref().is_some_and(|doc| p.word.eq_ignore_ascii_case(doc)));
                    held(got)
                }
            }
        }
        Thing::Status => {
            let active = want.status?;
            match logs() {
                Err(h) => h,
                Ok(l) => same(l.active(me) == active),
            }
        }
        Thing::Card => {
            let card = want.card.as_ref()?;
            match logs() {
                Err(h) => h,
                Ok(l) => held(card_of(l, me).map(|c| &c == card)),
            }
        }
        Thing::Roster => {
            let roster = want.roster.as_ref()?;
            match logs() {
                Err(h) => h,
                Ok(l) => held(roster_of(l, me).map(|r| &r == roster)),
            }
        }
        Thing::Covenant => {
            let c = want.covenant.as_ref()?;
            match logs() {
                Err(h) => h,
                Ok(l) => held(covenant_of(l, me).map(|x| &x == c)),
            }
        }
        Thing::Service => {
            let serves = want.service.as_ref()?;
            match &read.service {
                Err(e) => Have::Unread(e.clone()),
                Ok(s) if s.is_empty() => Have::Absent,
                Ok(s) => {
                    let mut got = s.clone();
                    got.sort();
                    same(&got == serves)
                }
            }
        }
        Thing::Members => {
            if want.members.is_empty() {
                return None;
            }
            let mut lack = Vec::new();
            for (m, now) in &want.members {
                match read.members.iter().find(|(x, _)| x == m).map(|(_, r)| r) {
                    Some(Ok(c)) if c == now => {}
                    Some(Ok(_)) => lack.push(m.clone()),
                    Some(Err(e)) => return Some(Have::Unread(e.clone())),
                    None => lack.push(m.clone()),
                }
            }
            if lack.is_empty() { Have::In } else { Have::Lack(lack) }
        }
        Thing::Referral => {
            if want.referral.as_ref()?.is_empty() {
                return None;
            }
            match &read.referral {
                Err(e) => Have::Unread(e.clone()),
                Ok(r) if r.lack.is_empty() => Have::In,
                Ok(r) => Have::Lack(r.lack.clone()),
            }
        }
    })
}

fn rulings_left_out(seat: &Seat) -> Vec<String> {
    let Some((s, home)) = seat.settings().zip(seat.home()) else { return Vec::new() };
    let set = crate::placing::set_of(&s);
    let (Some(first), true) = (set.first().copied(), crate::placing::rulings_on_home(&s)) else { return Vec::new() };
    use crate::queue::Kept;
    let (Ok(q), Ok(pile)) = (crate::queue::Queue::read(&home), home.ledger().and_then(|l| l.pile())) else { return Vec::new() };
    let waits = |id: &String| q.items.iter().any(|i| i.id.eq_ignore_ascii_case(id) && (if i.chain == 0 { q.chain } else { i.chain }) == first);
    crate::placing::rulings_off_home(&pile.items, &set).into_iter().filter(|id| !waits(id)).collect()
}

fn want_of(seat: &Seat, first: &Wire, things: &[Thing]) -> Result<Want, String> {
    let rows = seat.ledger();
    let mut want = Want::default();
    if things.contains(&Thing::Moves) {
        want.moves = if seat.role == Role::Judge { moves(&rows) } else { Vec::new() };
        want.moved = crate::moves::record_of(&seat.data, &seat.account).len() > 1;
    }
    if things.contains(&Thing::Amanah) {
        want.versions = versions(&rows);
    }
    if things.contains(&Thing::Rulings) {
        want.rulings = rulings_left_out(seat);
    }
    if things.contains(&Thing::Doc) {
        let set = seat.set();
        want.doc = doc_bytes(&seat.data, &seat.account).filter(|_| doc_stands(seat, &set)).map(|b| word_of(&b));
        want.doc_owed = doc_due(seat, &set);
    }
    if things.contains(&Thing::Referral) {
        want.referral = Some(wanted(seat, first)?);
    }
    let shared = things.iter().any(|t| matches!(t, Thing::Status | Thing::Card | Thing::Roster | Thing::Covenant | Thing::Service | Thing::Members));
    if !shared {
        return Ok(want);
    }
    let (net, eps) = net_of(first)?;
    let logs = galeed_cli::v4::identity_logs(&net, &eps, first.chain_id, &first.registry.trim().to_ascii_lowercase(), 0, std::slice::from_ref(&seat.me)).map(|(l, _)| l).map_err(|f| crate::roster::reason_of(&f))?;
    if things.contains(&Thing::Status) {
        want.status = Some(logs.active(&seat.me));
    }
    if things.contains(&Thing::Card) {
        want.card = card_of(&logs, &seat.me);
    }
    if things.contains(&Thing::Roster) {
        want.roster = roster_of(&logs, &seat.me);
    }
    if things.contains(&Thing::Covenant) {
        want.covenant = covenant_of(&logs, &seat.me);
    }
    if things.contains(&Thing::Service) {
        let (said, _, _) = galeed_cli::service::reading(&net, &eps, first.chain_id, &first.registry, &seat.me).map_err(|f| crate::roster::reason_of(&f))?;
        want.service = Some(crate::served::Said::of(&said).serves().to_vec())
            .filter(|s| !s.is_empty())
            .map(|mut s| {
                s.sort();
                s
            });
    }
    if things.contains(&Thing::Members) {
        let listed = want.roster.as_ref().map(|(j, _)| j.clone()).unwrap_or_default();
        for m in listed {
            let c = galeed_cli::v4::current_of(&net, &eps, first.chain_id, &m).map_err(|f| crate::roster::reason_of(&f))?;
            want.members.push((m, c.to_ascii_lowercase()));
        }
    }
    Ok(want)
}

pub fn check_on(seat: &Seat, chains: &[u64], only: &[Thing]) -> Shown {
    let set = seat.set();
    let things: Vec<Thing> = Thing::of(seat.role).iter().copied().filter(|t| only.is_empty() || only.contains(t)).collect();
    let Some(first) = set.first().copied() else { return Shown::default() };
    let unread_all = |why: &str| Shown { rows: chains.iter().flat_map(|c| things.iter().map(move |t| Row { chain: *c, thing: *t, have: Have::Unread(why.to_string()) })).collect(), sent: Vec::new(), unquoted: unquoted_on(seat, chains), twins: Vec::new() };
    let Some(first_line) = seat.line(first) else { return unread_all(R_NO_NODE) };
    let want = match want_of(seat, &first_line, &things) {
        Ok(w) => w,
        Err(e) => {
            let local: Vec<Thing> = things.iter().copied().filter(|t| matches!(t, Thing::Moves | Thing::Amanah | Thing::Doc | Thing::Rulings)).collect();
            let mut s = unread_all(&e);
            if !local.is_empty() {
                s.rows.retain(|r| !local.contains(&r.thing));
                s.rows.extend(check_on(seat, chains, &local).rows);
            }
            return s;
        }
    };
    let action = galeed_chain::action::current().map(|a| a.worker());
    let reads: Vec<(u64, Read)> = std::thread::scope(|sc| {
        let hands: Vec<(u64, std::thread::ScopedJoinHandle<Read>)> = chains
            .iter()
            .map(|c| {
                let (c, want, things, action) = (*c, &want, &things, action.clone());
                (c, sc.spawn(move || galeed_chain::action::within(action, || match seat.line(c) {
                    Some(w) => read_on(seat, &w, things, want),
                    None => Read::failed(R_NO_NODE, want),
                })))
            })
            .collect();
        hands.into_iter().map(|(c, h)| (c, h.join().unwrap_or_else(|_| Read::failed(R_NOT_SENT, &want)))).collect()
    });
    let mut rows = Vec::new();
    for (c, read) in &reads {
        for t in &things {
            let shared = matches!(t, Thing::Status | Thing::Card | Thing::Roster | Thing::Covenant | Thing::Service | Thing::Members | Thing::Referral);
            if (shared && *c == first) || (*t == Thing::Rulings && *c != first) {
                continue;
            }
            if let Some(have) = judged(*t, &want, read, &seat.me) {
                rows.push(Row { chain: *c, thing: *t, have });
            }
        }
    }
    let twins = reads.into_iter().filter_map(|(c, read)| Some((c, read.referral.ok()?.twins?))).collect();
    Shown { rows, sent: Vec::new(), unquoted: unquoted_on(seat, chains), twins }
}

pub fn check(seat: &Seat) -> Shown {
    check_on(seat, &seat.set(), &[])
}

fn key_of(data: &Path, signer: &crate::account::Signer) -> Result<galeed::cryptox::Privkey, String> {
    crate::publish::signing_key(data, signer).map_err(|r| r.name())
}

fn sent_step(got: Result<crate::roster::Sent, Value>) -> Step {
    match got {
        Ok(s) => Step { ok: !crate::roster::proposed(&s), says: crate::roster::sent_line(&s), entry_id: String::new() },
        Err(face) => Step { ok: false, says: crate::publish::says_of(&face), entry_id: String::new() },
    }
}

pub fn fix_row(seat: &Seat, signer: &crate::account::Signer, row: &Row, now: u64) -> Step {
    let bad = |says: &str| Step { ok: false, says: says.to_string(), entry_id: String::new() };
    let Some(w) = seat.line(row.chain) else { return bad(R_NO_NODE) };
    let key = match key_of(&seat.data, signer) {
        Ok(k) => k,
        Err(e) => return bad(&e),
    };
    let first = seat.set().first().copied().unwrap_or(0);
    let first_line = seat.line(first);
    let first_logs = || -> Result<galeed_roster::Logs, String> {
        let f = first_line.as_ref().ok_or_else(|| R_NO_NODE.to_string())?;
        let (net, eps) = net_of(f)?;
        galeed_cli::v4::identity_logs(&net, &eps, f.chain_id, &f.registry.trim().to_ascii_lowercase(), 0, std::slice::from_ref(&seat.me)).map(|(l, _)| l).map_err(|f| crate::roster::reason_of(&f))
    };
    let ask = crate::company::Ask::Export;
    match row.thing {
        Thing::Moves | Thing::Amanah | Thing::Rulings => {
            let ids = match &row.have {
                Have::Lack(ids) => ids.clone(),
                _ => Vec::new(),
            };
            let mut last = Step { ok: true, says: String::new(), entry_id: String::new() };
            for id in ids {
                if galeed::hexform::is_hex20(&id) {
                    match crate::moves::catch_up(&seat.data, &seat.account, row.chain) {
                        crate::moves::Carried::Owed(why) => return bad(&why),
                        _ => continue,
                    }
                }
                let (s, _) = crate::publish::anchor(&seat.data, &seat.account, &key, &w, &id);
                if !s.ok {
                    return s;
                }
                last = s;
            }
            last
        }
        Thing::Doc => {
            let mut all = seat.set();
            if !all.contains(&row.chain) {
                all.push(row.chain);
            }
            if doc_due(seat, &all) {
                if let Err(e) = doc_now(seat, signer, &all) {
                    return bad(&e);
                }
            }
            match doc_bytes(&seat.data, &seat.account) {
                Some(doc) => crate::publish::register(&seat.data, &seat.account, &key, &w, &doc),
                None => bad(crate::publish::R_NO_VERSION),
            }
        }
        Thing::Status => {
            let active = match first_logs() {
                Ok(l) => l.active(&seat.me),
                Err(e) => return bad(&e),
            };
            match seat.role {
                Role::Judge => crate::publish::set_status(&seat.data, signer, &w, active),
                _ => sent_step(crate::roster::set_status(&seat.data, &seat.account, &key, &w, active, ask, now)),
            }
        }
        Thing::Card => match first_logs().map(|l| card_of(&l, &seat.me)) {
            Ok(Some((name, home, note))) => {
                let card = crate::amanah::Card { name: name.unwrap_or_default(), home: home.unwrap_or_default(), note_md: note.unwrap_or_default() };
                sent_step(crate::roster::card_publish(&seat.data, &seat.account, &key, &w, &card, now, ask))
            }
            Ok(None) => bad(R_NOT_SENT),
            Err(e) => bad(&e),
        },
        Thing::Roster => {
            let logs = match first_logs() {
                Ok(l) => l,
                Err(e) => return bad(&e),
            };
            let latest = match crate::roster::latest_roster(&logs, &seat.me) {
                Ok(r) => r,
                Err(e) => return bad(e),
            };
            let mut draft = crate::roster::Draft::default();
            draft.adopt(&latest);
            let built = crate::roster::build(&draft, &seat.me, row.chain, now);
            let here = match crate::roster::fetch(&w, &seat.me) {
                Ok(l) => l,
                Err(e) => return bad(&e),
            };
            let shown = crate::roster::Shown { diff: crate::roster::diff(&built, &here, &seat.me).diff, receipt: Value::Null };
            sent_step(crate::roster::publish(&seat.data, &seat.account, &key, &w, &built, &shown, &here, now, ask))
        }
        Thing::Covenant => {
            let logs = match first_logs() {
                Ok(l) => l,
                Err(e) => return bad(&e),
            };
            let Some(c) = crate::roster::covenant_in(&logs, first, &seat.me) else { return bad(R_NOT_SENT) };
            let mut draft = crate::roster::Draft::default();
            draft.adopt_covenant(&c);
            sent_step(crate::roster::covenant_publish(&seat.data, &seat.account, &key, &w, &draft, now, ask))
        }
        Thing::Service => {
            let Some(f) = first_line.as_ref() else { return bad(R_NO_NODE) };
            let serves = match net_of(f).and_then(|(net, eps)| galeed_cli::service::reading(&net, &eps, f.chain_id, &f.registry, &seat.me).map_err(|x| crate::roster::reason_of(&x))) {
                Ok((x, _, _)) => crate::served::Said::of(&x).serves().to_vec(),
                Err(e) => return bad(&e),
            };
            let (net, eps) = match net_of(&w) {
                Ok(x) => x,
                Err(e) => return bad(&e),
            };
            let (Some(registry), Some(want)) = (crate::panel::hex20(&w.registry), crate::panel::hex32(&crate::publish::registry_code_hash())) else { return bad(crate::publish::SHAPE) };
            let face = galeed_cli::service::publish(&net, &eps, w.chain_id, &registry, &want, &key, &serves, now);
            let ok = face.get(galeed_cli::names::K_OK) == Some(&Value::Bool(true));
            Step { ok, says: if ok { face.get(galeed_cli::names::K_TX_HASH).and_then(Value::as_str).unwrap_or_default().to_string() } else { crate::publish::says_of(&face) }, entry_id: String::new() }
        }
        Thing::Members => bad(R_NOT_SENT),
        Thing::Referral => match &row.have {
            Have::Lack(ids) => send_lacking(seat, signer, &key, &w, first_line.as_ref(), ids),
            _ => Step { ok: true, says: String::new(), entry_id: String::new() },
        },
    }
}

fn send_lacking(seat: &Seat, signer: &crate::account::Signer, key: &galeed::cryptox::Privkey, w: &Wire, first: Option<&Wire>, ids: &[String]) -> Step {
    use crate::publish::referral::{guild_send_body, judge_send_body};
    let bad = |says: &str| Step { ok: false, says: says.to_string(), entry_id: String::new() };
    let Some(want) = first.map(|f| wanted(seat, f)) else { return bad(R_NO_NODE) };
    let want = match want {
        Ok(x) => x,
        Err(e) => return bad(&e),
    };
    let mut last = Step { ok: true, says: String::new(), entry_id: String::new() };
    let mut held: Option<String> = None;
    for id in ids {
        let step = match want.iter().find(|x| x.id == *id) {
            None => crate::publish::anchor_with_owed(&seat.data, &seat.account, key, w, id).0,
            Some(x) => {
                let twin = match &x.body {
                    Body::Client(c) => match issued_on(seat, w).map(|i| want.iter().find(|d| d.id == c.declaration).and_then(|d| twin_in(&there(&i, wall_now()).placed, &d.body).map(|t| t.id.clone()))) {
                        Ok(Some(t)) => Some(t),
                        Ok(None) => {
                            held.get_or_insert_with(|| R_NOT_SENT.to_string());
                            continue;
                        }
                        Err(e) => return bad(&e),
                    },
                    _ => None,
                };
                let body = twin_on(&x.body, w.chain_id, twin.as_deref());
                if seat.role == Role::Guild { guild_send_body(&seat.data, &seat.account, key, w, &body) } else { judge_send_body(&seat.data, signer, w, &body) }.step
            }
        };
        if step.ok {
            last = step;
        } else if stays_behind(&step.says) {
            held = Some(step.says);
        } else {
            return Step { entry_id: last.entry_id, ..step };
        }
    }
    held.map_or(last.clone(), |says| Step { ok: false, says, entry_id: last.entry_id })
}

fn goes_to(w: &Wire, want: &[Said], ids: Vec<String>) -> Vec<String> {
    let Ok((net, eps)) = net_of(w) else { return ids };
    let bare = |at: &str| crate::publish::referral::payout_code(&net, &eps, w.chain_id, at).is_ok_and(|v| v.get(galeed_cli::names::S_CODE_HASH) == Some(&Value::Null));
    let held: Vec<&str> = want
        .iter()
        .filter(|d| ids.contains(&d.id))
        .filter(|d| match &d.body {
            Body::Referral(Referral { to: galeed_payout::doc::ReferralTo::Address(a), .. }) | Body::Dues(Dues { to: galeed_payout::doc::DuesTo::Address(a), .. }) => bare(a),
            _ => false,
        })
        .map(|d| d.id.as_str())
        .collect();
    let under = |id: &str| want.iter().any(|d| d.id == id && matches!(&d.body, Body::Client(c) if held.contains(&c.declaration.as_str())));
    ids.iter().filter(|id| !held.contains(&id.as_str()) && !under(id)).cloned().collect()
}

fn stays_behind(says: &str) -> bool {
    use galeed_cli::names as n;
    [n::R_PAYOUT_NO_CONTRACT, n::R_SPLIT_ABSENT, n::R_SPLIT_CODE].contains(&says.split(crate::lang::DETAIL_JOIN).next().unwrap_or(says))
}

pub fn fix(seat: &Seat, signer: &crate::account::Signer, only: Option<u64>, things: &[Thing], now: u64) -> Shown {
    let chains: Vec<u64> = seat.set().into_iter().filter(|c| only.is_none_or(|o| o == *c)).collect();
    let before = check_on(seat, &chains, things);
    let mut sent = Vec::new();
    for row in before.lacking() {
        let s = fix_row(seat, signer, row, now);
        sent.push((row.chain, row.thing, s));
    }
    let mut after = if sent.is_empty() { before } else { check_on(seat, &chains, things) };
    after.sent = sent;
    after
}

pub fn fix_entry(seat: &Seat, signer: &crate::account::Signer, entry: &str, now: u64) -> Shown {
    let (chains, things) = (seat.set(), [Thing::Amanah]);
    let before = check_on(seat, &chains, &things);
    let mut sent = Vec::new();
    for row in before.lacking() {
        let Have::Lack(ids) = &row.have else { continue };
        if !ids.iter().any(|x| x.eq_ignore_ascii_case(entry)) {
            continue;
        }
        let one = Row { have: Have::Lack(vec![entry.to_string()]), ..row.clone() };
        sent.push((row.chain, row.thing, fix_row(seat, signer, &one, now)));
    }
    let mut after = if sent.is_empty() { before } else { check_on(seat, &chains, &things) };
    after.sent = sent;
    after
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Followed {
    pub on: Vec<(u64, crate::moves::Carried)>,
    pub twins: Vec<(u64, String)>,
    pub sent: Vec<u64>,
}


pub fn follow(data: &Path, signer: &crate::account::Signer, role: Role, thing: Thing, now: u64, pressed: Option<&str>) -> Followed {
    use crate::moves::Carried;
    let seat = Seat::of(data, signer.key(), role);
    let set = seat.set();
    if set.len() < 2 {
        return Followed::default();
    }
    let shown = fix(&seat, signer, None, &[thing], now);
    let on: Vec<(u64, Carried)> = set
        .iter()
        .skip(1)
        .filter_map(|c| {
            if let Some((_, _, s)) = shown.sent.iter().find(|(x, t, s)| x == c && *t == thing && !s.ok) {
                return Some((*c, Carried::Owed(s.says.clone())));
            }
            shown.rows.iter().find(|r| r.chain == *c && r.thing == thing).map(|r| {
                (*c, match &r.have {
                    Have::In => Carried::Landed,
                    Have::Unread(w) => Carried::Owed(w.clone()),
                    Have::Absent | Have::Lack(_) => Carried::Owed(R_NOT_SENT.to_string()),
                })
            })
        })
        .collect();
    let sent = shown.sent.iter().filter(|(_, _, s)| s.ok || !s.entry_id.is_empty()).map(|(c, _, _)| *c).collect();
    let Some(id) = pressed else { return Followed { on, twins: Vec::new(), sent } };
    let twins: Vec<(u64, String)> = shown.twins.iter().filter(|(c, _)| Some(c) != set.first()).filter_map(|(c, all)| Some((*c, all.iter().find(|(w, _)| w.eq_ignore_ascii_case(id))?.1.clone()))).collect();
    let reached = |c: &u64| shown.twins.iter().any(|(x, _)| x == c);
    let on = on
        .into_iter()
        .filter(|(c, got)| *got != Carried::Landed || reached(c))
        .map(|(c, got)| match (twins.iter().any(|(x, _)| *x == c), got) {
            (true, _) => (c, Carried::Landed),
            (false, Carried::Landed) => (c, Carried::Owed(R_NOT_SENT.to_string())),
            (false, owed) => (c, owed),
        })
        .collect();
    Followed { on, twins, sent }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Begin {
    pub chain: u64,
    pub declaration: Option<String>,
    pub had: Option<String>,
    pub carried: bool,
}

fn whole_alike(a: &Body, b: &Body) -> bool {
    let note = |x: &Body| match x {
        Body::Referral(r) => r.note_md.clone(),
        Body::Dues(d) => d.note_md.clone(),
        _ => None,
    };
    alike(a, b) && note(a) == note(b)
}

pub fn begin(seat: &Seat, on: u64, draft: &crate::publish::referral::Draft) -> Result<Option<Begin>, String> {
    use crate::publish::referral::Draft;
    let set = seat.set();
    let Some(first) = set.first().copied().filter(|_| set.len() > 1 && set.contains(&on)) else { return Ok(None) };
    let issued = |c: u64| seat.line(c).ok_or_else(|| crate::endpoints::R_NO_NODES.to_string()).and_then(|w| issued_on(seat, &w));
    let now = wall_now();
    let pressed = |body: Body, i: &Issued| there(i, now).placed.iter().find(|x| whole_alike(&x.body, &body)).map(|x| x.id.clone());
    match draft {
        Draft::Client(ask) => {
            let id = ask.declaration.trim().to_ascii_lowercase();
            let mut unread = None;
            let mut held = None;
            for c in std::iter::once(on).chain(set.iter().copied().filter(|c| *c != on)) {
                match issued(c) {
                    Ok(i) if i.publisher.declarations.iter().any(|d| d.id == id) => {
                        held = Some((c, i));
                        break;
                    }
                    Ok(_) => {}
                    Err(why) => unread = unread.or(Some(why)),
                }
            }
            let Some((c, i)) = held else { return unread.map_or(Ok(None), Err) };
            let (chain, at, under) = if c == first {
                (c, there(&i, now), id)
            } else {
                let root = there(&issued(first)?, now);
                let twin = there(&i, now).placed.iter().find(|d| d.id == id).and_then(|d| twin_in(&root.placed, &d.body)).map(|t| t.id.clone());
                match twin {
                    Some(t) => (first, root, t),
                    None => (c, there(&i, now), id),
                }
            };
            let had = galeed_cli::addressing::read_address(&ask.client, false).ok().and_then(|client| note_in(&at.placed, &under, &Client { declaration: under.clone(), client, until: ask.until }).map(|x| x.id.clone()));
            let carried = chain == first && at.placed.iter().any(|d| d.id == under && declared_for(&d.body, now));
            Ok(Some(Begin { chain, declaration: Some(under), had, carried }))
        }
        Draft::Declaration(ask) if on == first && carried_on(ask.replaces.as_deref()) => {
            let i = issued(first)?;
            let had = crate::publish::referral::referral_of(ask, first, now, &i).ok().and_then(|r| pressed(Body::Referral(r), &i));
            Ok(Some(Begin { chain: first, declaration: None, had, carried: true }))
        }
        Draft::Dues(ask) if on == first => {
            let i = issued(first)?;
            let current = law::dues_current(&i.publisher, None).and_then(|d| Some((d.id.clone(), d.doc.clone()?)));
            let had = current.filter(|(_, d)| if ask.stop { d.until <= now.saturating_add(crate::publish::referral::STOP_MARGIN) } else { crate::publish::referral::dues_of(ask, first, now, &i).is_ok_and(|x| whole_alike(&Body::Dues(x), &Body::Dues(d.clone()))) }).map(|(id, _)| id);
            Ok(Some(Begin { chain: first, declaration: None, had, carried: true }))
        }
        _ => Ok(None),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pre {
    Contracts,
    Nodes,
    Queue,
    FirstChain,
    Gas,
}

impl Pre {
    pub const ALL: [Pre; 5] = [Pre::Contracts, Pre::Nodes, Pre::Queue, Pre::FirstChain, Pre::Gas];

    pub fn word(self) -> &'static str {
        match self {
            Pre::Contracts => "contracts",
            Pre::Nodes => "nodes",
            Pre::Queue => "queue",
            Pre::FirstChain => "firstChain",
            Pre::Gas => "gas",
        }
    }

    pub fn of_word(w: &str) -> Option<Pre> {
        Pre::ALL.into_iter().find(|p| p.word() == w)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leg {
    Moves,
    Amanah,
    Set,
    Doc,
    Status,
    Card,
    Roster,
    Covenant,
    Service,
    Referral,
}

impl Leg {
    pub fn of(seat: Role) -> &'static [Leg] {
        match seat {
            Role::Judge => &[Leg::Moves, Leg::Amanah, Leg::Set, Leg::Doc, Leg::Status, Leg::Referral],
            Role::Guild => &[Leg::Card, Leg::Roster, Leg::Covenant, Leg::Status, Leg::Referral, Leg::Set],
            Role::Verifier => &[Leg::Service, Leg::Set],
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Leg::Moves => "moves",
            Leg::Amanah => "amanah",
            Leg::Set => "set",
            Leg::Doc => "doc",
            Leg::Status => "status",
            Leg::Card => "card",
            Leg::Roster => "roster",
            Leg::Covenant => "covenant",
            Leg::Service => "service",
            Leg::Referral => "referral",
        }
    }

    pub fn of_word(w: &str) -> Option<Leg> {
        [Leg::Moves, Leg::Amanah, Leg::Set, Leg::Doc, Leg::Status, Leg::Card, Leg::Roster, Leg::Covenant, Leg::Service, Leg::Referral].into_iter().find(|l| l.word() == w)
    }

    fn thing(self) -> Option<Thing> {
        match self {
            Leg::Moves => Some(Thing::Moves),
            Leg::Amanah => Some(Thing::Amanah),
            Leg::Doc => Some(Thing::Doc),
            Leg::Status => Some(Thing::Status),
            Leg::Card => Some(Thing::Card),
            Leg::Roster => Some(Thing::Roster),
            Leg::Covenant => Some(Thing::Covenant),
            Leg::Service => Some(Thing::Service),
            Leg::Referral => Some(Thing::Referral),
            Leg::Set => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LegState {
    Done,
    Held(String),
    Todo,
    Unread(String),
    Failed(String),
}

impl LegState {
    pub fn settled(&self) -> bool {
        matches!(self, LegState::Done | LegState::Held(_))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fee {
    pub chain: u64,
    pub leg: Leg,
    pub count: usize,
    pub wei: Result<u128, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub pre: Vec<(Pre, Result<(), String>)>,
    pub nodes: usize,
    pub gas: Option<u128>,
    pub fees: Vec<Fee>,
    pub left: Vec<String>,
    pub quotes_left: Vec<crate::amanah::LeftQuote>,
    pub earlier: Vec<crate::moves::Earlier>,
    pub given: Given,
    pub fresh: Vec<galeed_store::global::TokenRow>,
    pub refused: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked {
    pub pre: Vec<(Pre, Result<(), String>)>,
    pub nodes: usize,
    pub gas: Option<u128>,
}

impl Plan {
    pub fn ready(&self) -> bool {
        self.pre.iter().all(|(_, r)| r.is_ok()) && self.refused.is_none()
    }

    pub fn total(&self) -> (usize, u128, usize) {
        let count = self.fees.iter().map(|f| f.count).sum();
        let wei = self.fees.iter().filter_map(|f| f.wei.as_ref().ok()).sum();
        let unread = self.fees.iter().filter(|f| f.wei.is_err()).count();
        (count, wei, unread)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Carry {
    pub record: Chain,
    pub role: Role,
    pub plan: Option<Plan>,
    pub legs: Vec<(Leg, LegState)>,
    pub running: bool,
    pub asked: bool,
    pub said: Option<String>,
    pub heard: crate::work::Legs,
}

impl Carry {
    pub fn new(record: Chain, role: Role) -> Carry {
        Carry { record, role, plan: None, legs: Leg::of(role).iter().map(|l| (*l, LegState::Todo)).collect(), running: false, asked: false, said: None, heard: crate::work::Legs::default() }
    }

    pub fn hear(&mut self) {
        if !self.running {
            return;
        }
        let legs = self.heard.read();
        if !legs.is_empty() && legs != self.legs {
            self.legs = legs;
        }
    }

    pub fn started(&self) -> bool {
        self.legs.iter().any(|(_, s)| *s != LegState::Todo)
    }

    pub fn done(&self) -> bool {
        self.legs.iter().all(|(_, s)| s.settled())
    }

    pub fn unfinished(&self) -> bool {
        self.legs.iter().any(|(_, s)| !s.settled())
    }

    pub fn stopped(&self) -> Option<(Leg, &str)> {
        self.legs.iter().find_map(|(l, s)| match s {
            LegState::Failed(w) | LegState::Unread(w) => Some((*l, w.as_str())),
            _ => None,
        })
    }
}

fn pending(seat: &Seat, chain: u64) -> Option<Chain> {
    seat.settings()?.chain(chain).cloned()
}

fn keep_watch(seat: &Seat, record: &Chain) -> Result<(), String> {
    let home = seat.home().ok_or_else(|| R_NO_HOME.to_string())?;
    let s = crate::settings::Settings::read(&home).map_err(|f| f.said().to_string())?;
    if s.chain(record.chain_id).is_some() {
        return Ok(());
    }
    let wrote = crate::settings::Settings::amend(&home, |s| {
        if s.chain(record.chain_id).is_none() {
            s.put_chain(Chain { standing: Standing::Watch, ..record.clone() });
        }
    });
    crate::endpoints::chains_moved();
    wrote.map(|_| ()).map_err(|f| f.said().to_string())
}

fn promote(seat: &Seat, chain: u64) -> Result<(), String> {
    let home = seat.home().ok_or_else(|| R_NO_HOME.to_string())?;
    crate::settings::Settings::amend(&home, |s| {
        if let Some(c) = s.chain_mut(chain) {
            if c.standing == Standing::Watch {
                c.standing = Standing::Earlier;
            }
        }
    })
    .map(|_| ())
    .map_err(|f| f.said().to_string())
}

fn standing_of(seat: &Seat, chain: u64) -> Option<Standing> {
    pending(seat, chain).map(|c| c.standing)
}

pub fn nodes_answering(record: &Chain) -> usize {
    record.nodes.iter().filter(|n| crate::endpoints::record_line(&Chain { nodes: vec![(*n).clone()], ..record.clone() }).is_some_and(|w| head_of(&w).is_ok())).count()
}

pub fn sendable_on(w: &Wire) -> Result<(), String> {
    let (net, eps) = net_of(w)?;
    let (Some(registry), Some(want)) = (word20(&w.registry), galeed::hexform::decode(&crate::publish::registry_code_hash()).and_then(|b| <[u8; 32]>::try_from(b).ok())) else { return Err(crate::publish::SHAPE.to_string()) };
    match galeed_cli::v3::registry_confirmed(&net, &eps, w.chain_id, &registry, &want) {
        Some(face) => Err(crate::publish::says_of(&face)),
        None => Ok(()),
    }
}

fn contracts_refused(checked: &crate::own::Verdicts) -> Option<String> {
    crate::own::said_of(checked).map(|(_, w)| crate::lang::with_detail(R_CONTRACTS, w))
}

fn registry_unfound(e: &galeed_venue::deployment::NoFirst, contracts: impl FnOnce() -> crate::own::Verdicts) -> String {
    if !e.absent() {
        return crate::lang::with_detail(R_START_UNFOUND, e.code());
    }
    contracts_refused(&contracts()).unwrap_or_else(|| crate::lang::with_detail(R_CONTRACTS, crate::own::verdict_word(&crate::own::Check::Read(crate::chainx::Checked::NoContract)).unwrap_or_default()))
}

pub fn precheck(seat: &Seat, record: &Chain, contracts: Option<&crate::own::Verdicts>) -> Checked {
    let set = seat.set();
    let mut out = Vec::new();
    let nodes: Vec<String> = record.nodes.clone();
    let checked = match contracts {
        Some(v) => v.clone(),
        None => crate::own::check_contracts(record, &nodes),
    };
    out.push((Pre::Contracts, contracts_refused(&checked).map_or(Ok(()), Err)));
    let w = crate::endpoints::record_line(record);
    let answering = nodes_answering(record);
    out.push((Pre::Nodes, match &w {
        None => Err(R_NO_NODE.to_string()),
        Some(_) if answering < 2 => Err(crate::lang::with_detail(R_FEW_NODES, answering.to_string())),
        Some(w) => sendable_on(w),
    }));
    let in_flight = seat.home().and_then(|h| <crate::queue::Queue as crate::queue::Kept>::read(&h).ok()).is_some_and(|q| q.items.iter().any(|i| i.step.in_flight()));
    out.push((Pre::Queue, if in_flight { Err(R_IN_FLIGHT.to_string()) } else { Ok(()) }));
    let first = match set.first().and_then(|c| seat.line(*c)) {
        None => Err(R_FIRST_CHAIN.to_string()),
        Some(f) if seat.role == Role::Judge => crate::exit::gate(&seat.data, &seat.account, crate::exit::Act::Anchor, &crate::exit::of(&f), &|| Ok(())).map_err(|r| r.name()),
        Some(f) => head_of(&f).map(|_| ()),
    };
    out.push((Pre::FirstChain, first));
    let held = w.as_ref().map(|w| crate::publish::gas_of(w, &seat.me).map_err(str::to_string));
    let gas = held.as_ref().and_then(|g| g.as_ref().ok().copied());
    out.push((Pre::Gas, match held {
        Some(Ok(g)) if g > 0 => Ok(()),
        Some(Ok(_)) => Err(R_NO_GAS.to_string()),
        Some(Err(e)) => Err(e),
        None => Err(R_NO_NODE.to_string()),
    }));
    Checked { pre: out, nodes: answering, gas }
}

fn head_of(w: &Wire) -> Result<u64, String> {
    let (net, eps) = net_of(w)?;
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    net.read_value(&eps, w.chain_id, galeed_cli::names::M_BLOCK_NUMBER, Value::Arr(vec![]), &mut weakest).ok().and_then(|v| v.as_str().and_then(galeed_chain::chaintime::hex_quantity)).ok_or_else(|| crate::publish::CHAIN_UNREAD.to_string())
}

fn fee_of(w: &Wire, sender: &[u8; 20], call: galeed_anchor::tx::Call) -> Result<u128, String> {
    let (net, eps) = net_of(w)?;
    let (to, data) = call.to_and_data(sender);
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    net.plan_fees(&eps, w.chain_id, sender, &to, &data, &mut weakest).map(|f| f.cap_wei()).map_err(|f| crate::publish::says_of(&f))
}

fn word20(s: &str) -> Option<[u8; 20]> {
    galeed::hexform::decode(s.trim()).and_then(|b| <[u8; 20]>::try_from(b).ok())
}

pub struct Moved {
    pub body: Value,
    pub left: Vec<String>,
    pub quotes_left: Vec<crate::amanah::LeftQuote>,
    pub fresh: Vec<galeed_store::global::TokenRow>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FromBlock(u64);

impl FromBlock {
    pub fn of(n: u64) -> Option<FromBlock> {
        (1..=galeed::json::INT_MAX).contains(&n).then_some(FromBlock(n))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Given {
    pub from_blocks: Vec<(String, FromBlock)>,
    pub venues: Vec<(String, String)>,
    pub tokens: Vec<(String, String)>,
}

pub const KEPT_GIVEN: &str = "carryGiven";
pub const GIVEN: &str = "given";
pub const FRESH_TOKENS: &str = "freshTokens";
pub const GIVEN_REFUSED: &str = "givenRefused";
pub const G_FROM_BLOCKS: &str = "standardFromBlocks";
pub const G_VENUES: &str = "venueAddresses";
pub const G_TOKENS: &str = "tokenAddresses";
const G_CODE: &str = "codeHash";
const G_BLOCK: &str = "fromBlock";
const G_FROM: &str = "from";
const G_TO: &str = "to";
const G_CHAIN: &str = "chainId";

impl Given {
    pub fn is_empty(&self) -> bool {
        self.from_blocks.is_empty() && self.venues.is_empty() && self.tokens.is_empty()
    }

    fn settled(&self) -> Given {
        let mut g = Given::of_face(&self.face());
        g.from_blocks.sort();
        g.venues.sort();
        g.tokens.sort();
        g
    }

    pub fn same_as(&self, other: &Given) -> bool {
        self.settled() == other.settled()
    }

    pub fn face(&self) -> Value {
        let pair = |a: &str, b: &str| Value::Obj(vec![(G_FROM.to_string(), Value::Str(a.trim().to_ascii_lowercase())), (G_TO.to_string(), Value::Str(b.trim().to_ascii_lowercase()))]);
        Value::Obj(vec![
            (G_FROM_BLOCKS.to_string(), Value::Arr(self.from_blocks.iter().map(|(c, b)| Value::Obj(vec![(G_CODE.to_string(), Value::Str(c.trim().to_ascii_lowercase())), (G_BLOCK.to_string(), Value::Int(b.get()))])).collect())),
            (G_TOKENS.to_string(), Value::Arr(self.tokens.iter().map(|(a, b)| pair(a, b)).collect())),
            (G_VENUES.to_string(), Value::Arr(self.venues.iter().map(|(a, b)| pair(a, b)).collect())),
        ])
    }

    pub fn of_face(v: &Value) -> Given {
        let rows = |k: &str| match v.get(k) {
            Some(Value::Arr(a)) => a.clone(),
            _ => Vec::new(),
        };
        let text = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).map(str::to_string);
        let pairs = |k: &str| rows(k).iter().filter_map(|x| Some((text(x, G_FROM)?, text(x, G_TO)?))).collect();
        Given {
            from_blocks: rows(G_FROM_BLOCKS).iter().filter_map(|x| Some((text(x, G_CODE)?, FromBlock::of(int_of(x, G_BLOCK)?)?))).collect(),
            venues: pairs(G_VENUES),
            tokens: pairs(G_TOKENS),
        }
    }

    fn from_block(&self, code: &str) -> Option<u64> {
        self.from_blocks.iter().find(|(c, _)| c.trim().eq_ignore_ascii_case(code)).map(|(_, b)| b.get())
    }

    fn venue(&self, contract: &str) -> Option<String> {
        self.venues.iter().find(|(a, _)| a.trim().eq_ignore_ascii_case(contract)).map(|(_, b)| b.trim().to_ascii_lowercase())
    }

    fn token(&self, token: &str) -> Option<String> {
        self.tokens.iter().find(|(a, _)| a.trim().eq_ignore_ascii_case(token)).map(|(_, b)| b.trim().to_ascii_lowercase())
    }
}

pub trait Reads {
    fn code_hash(&self, at: &str) -> Result<Option<String>, String>;
    fn first_code(&self, at: &str) -> Result<u64, galeed_venue::deployment::NoFirst>;
    fn quote_type(&self, at: &str) -> Option<String>;
    fn token(&self, at: &str) -> crate::tokens::Reading;
}

pub struct OnWire<'a>(pub &'a Wire);

impl Reads for OnWire<'_> {
    fn code_hash(&self, at: &str) -> Result<Option<String>, String> {
        crate::publish::venue_code_at(self.0, at)
    }

    fn first_code(&self, at: &str) -> Result<u64, galeed_venue::deployment::NoFirst> {
        crate::publish::first_code_at(self.0, at)
    }

    fn quote_type(&self, at: &str) -> Option<String> {
        crate::publish::read_type_strings(self.0, at).ok().map(|(qt, _)| qt)
    }

    fn token(&self, at: &str) -> crate::tokens::Reading {
        crate::tokens::read_chain(self.0, at)
    }
}

const ITEMS: [&str; 2] = [crate::amanah::member::VENUES, crate::amanah::member::STANDARDS];

struct Finder<'a> {
    data: &'a Path,
    reads: &'a dyn Reads,
    given: &'a Given,
    to: u64,
    tables: std::cell::RefCell<Vec<(u64, crate::tokens::Coins)>>,
    found: std::cell::RefCell<Vec<((u64, String), Option<String>)>>,
    fresh: std::cell::RefCell<Vec<galeed_store::global::TokenRow>>,
    refused: std::cell::RefCell<Option<String>>,
}

impl Finder<'_> {
    fn table(&self, chain: u64) -> crate::tokens::Coins {
        if let Some((_, t)) = self.tables.borrow().iter().find(|(c, _)| *c == chain) {
            return t.clone();
        }
        let t = crate::tokens::list(self.data, chain);
        self.tables.borrow_mut().push((chain, t.clone()));
        t
    }

    fn same(&self, from: u64, token: &str) -> Option<String> {
        let key = (from, token.trim().to_ascii_lowercase());
        if let Some((_, got)) = self.found.borrow().iter().find(|(k, _)| *k == key) {
            return got.clone();
        }
        let got = self.look(from, &key.1);
        self.found.borrow_mut().push((key, got.clone()));
        got
    }

    fn look(&self, from: u64, token: &str) -> Option<String> {
        let (from_rows, to_rows) = (self.table(from), self.table(self.to));
        let known = from_rows.iter().find(|r| r.address.eq_ignore_ascii_case(token)).and_then(|r| Some((r.label.clone(), r.decimals?)));
        let (Some((label, decimals)), Some(new)) = (known, self.given.token(token)) else { return crate::tokens::same_in(&from_rows, token, &to_rows) };
        let checked = if galeed::hexform::is_hex20(&new) { crate::tokens::checked_as(self.reads.token(&new), decimals) } else { Err(crate::tokens::R_BAD_ADDRESS.to_string()) };
        match checked {
            Ok(single) => {
                if !to_rows.iter().any(|r| r.address.eq_ignore_ascii_case(&new)) && !self.fresh.borrow().iter().any(|r| r.address == new) {
                    self.fresh.borrow_mut().push(galeed_store::global::TokenRow { chain: self.to, address: new.clone(), label, decimals: Some(decimals), decimals_source: galeed_store::global::DECIMALS_CHAIN.to_string(), single_source: single });
                }
                Some(new)
            }
            Err(why) => {
                self.refused.borrow_mut().get_or_insert(why);
                None
            }
        }
    }
}

pub fn carry_venues(data: &Path, reads: &dyn Reads, body: &Value, to: u64, given: &Given) -> Result<Moved, String> {
    let finder = Finder { data, reads, given, to, tables: Default::default(), found: Default::default(), fresh: Default::default(), refused: Default::default() };
    let mut body = body.clone();
    let mut left = Vec::new();
    let mut quotes_left = Vec::new();
    let mut used: Vec<String> = Vec::new();
    let mut carried: Vec<(String, String, Option<String>)> = Vec::new();
    if let Value::Obj(m) = &mut body {
        for key in ITEMS {
            let Some((_, Value::Arr(items))) = m.iter_mut().find(|(k, _)| k == key) else { continue };
            let standard = key == crate::amanah::member::STANDARDS;
            let part_of = |i: &Value| i.get(if standard { crate::amanah::member::CODE_HASH } else { crate::amanah::member::CONTRACT }).and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
            let have: Vec<(u64, String)> = items.iter().filter_map(|i| Some((int_of(i, "chainId")?, part_of(i)))).collect();
            let mut more: Vec<Value> = Vec::new();
            for i in items.iter() {
                let Some(chain) = int_of(i, "chainId") else { continue };
                if chain == to {
                    continue;
                }
                let contract = i.get("contract").and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
                let code = i.get("codeHash").and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
                let there = |at: &str| have.iter().any(|(c, a)| *c == to && a == at) || more.iter().any(|x| part_of(x) == at);
                if there(&part_of(i)) {
                    continue;
                }
                let here = if standard {
                    crate::amanah::kinds::by_code(&code).and_then(|p| p.deployed_at(&code, to)).or_else(|| given.from_block(&code)).map(|b| (contract.clone(), b))
                } else {
                    let same_code = |at: &str| match reads.code_hash(at) {
                        Ok(h) => h.is_some_and(|h| h.eq_ignore_ascii_case(&code)),
                        Err(why) => {
                            finder.refused.borrow_mut().get_or_insert(why);
                            false
                        }
                    };
                    if same_code(&contract) {
                        Some((contract.clone(), 0))
                    } else {
                        given.venue(&contract).filter(|new| galeed::hexform::is_hex20(new) && same_code(new)).map(|new| (new, 0))
                    }
                };
                let Some((at, from)) = here else {
                    left.push(if contract.is_empty() { code.clone() } else { contract.clone() });
                    continue;
                };
                if !standard && at != contract && there(&at) {
                    continue;
                }
                let mut copy = i.clone();
                if let Value::Obj(c) = &mut copy {
                    for (k, v) in c.iter_mut() {
                        match k.as_str() {
                            "chainId" => *v = Value::Int(to),
                            "fromBlock" if standard => *v = Value::Int(from),
                            "codeHash" if standard => *v = Value::Str(code.clone()),
                            "contract" if !standard && at != contract => *v = Value::Str(at.clone()),
                            _ => {}
                        }
                    }
                }
                let typed = if standard { crate::amanah::kinds::by_code(&code).map(|p| p.quote_type.clone()) } else { reads.quote_type(&at) };
                carried.push(if standard { (code.clone(), code.clone(), typed) } else { (contract.clone(), at, typed) });
                more.push(copy);
            }
            items.extend(more);
        }
        if let Some((_, Value::Obj(quotes))) = m.iter_mut().find(|(k, _)| k == "quotes") {
            let mut more: Vec<(String, Value)> = Vec::new();
            for (k, v) in quotes.iter() {
                let Some(venue) = k.split(crate::amanah::KEY_SEP).nth(1) else { continue };
                let Some((_, id_to, typed)) = carried.iter().find(|(a, ..)| a.eq_ignore_ascii_case(venue)) else { continue };
                let unread = || crate::amanah::LeftQuote { chain: to, key: k.clone(), token: k.split(crate::amanah::KEY_SEP).nth(2).unwrap_or_default().to_ascii_lowercase() };
                let quote = typed.as_ref().and_then(|ty| Some(crate::amanah::Quote { key: k.clone(), type_string: ty.clone(), cells: galeed_venue::quote::cells_of(ty, &galeed::hexform::decode_form(v.as_str()?))? }));
                let Some(quote) = quote else {
                    if k.split(crate::amanah::KEY_SEP).next().and_then(|c| c.parse::<u64>().ok()).is_some_and(|c| c != to) {
                        quotes_left.push(unread());
                    }
                    continue;
                };
                match crate::amanah::carry_quote(&quote, to, id_to, &|from, t| finder.same(from, t)).map(|r| r.and_then(|c| c.encode().map(|b| (c.key.clone(), b, c)).map_err(|_| unread()))) {
                    Some(Ok((key, bytes, c))) => {
                        used.extend(c.key.split(crate::amanah::KEY_SEP).chain(c.cells.iter().map(String::as_str)).map(str::to_ascii_lowercase));
                        if !quotes.iter().any(|(x, _)| *x == key) && !more.iter().any(|(x, _)| *x == key) {
                            more.push((key, Value::Str(galeed::hexform::encode(&bytes))));
                        }
                    }
                    Some(Err(l)) => quotes_left.push(l),
                    None => {}
                }
            }
            quotes.extend(more);
            quotes.sort_by(|a, b| a.0.cmp(&b.0));
        }
        for (k, v) in m.iter_mut() {
            if k == "version" {
                if let Value::Int(n) = v {
                    *n += 1;
                }
            }
        }
    }
    if let Some(why) = finder.refused.into_inner() {
        return Err(why);
    }
    left.sort();
    left.dedup();
    let fresh = finder.fresh.into_inner().into_iter().filter(|r| used.contains(&r.address)).collect();
    Ok(Moved { body, left, quotes_left, fresh })
}

pub struct DraftMoved {
    pub draft: crate::amanah::Draft,
    pub venue: String,
    pub wrote: usize,
    pub moved: Moved,
    pub given: Given,
}

pub fn standard_found(reads: &dyn Reads, code: &str, to: u64) -> Option<Result<FromBlock, galeed_venue::deployment::NoFirst>> {
    let p = crate::amanah::kinds::by_code(code)?;
    if p.deployed_at(code, to).is_some() {
        return None;
    }
    Some(reads.first_code(&p.logic).and_then(|b| FromBlock::of(b).ok_or(galeed_venue::deployment::NoFirst::NoCode)))
}

pub fn standard_there(reads: &dyn Reads, code: &str, to: u64) -> Result<(), galeed_venue::deployment::NoFirst> {
    use galeed_venue::deployment::NoFirst;
    let p = crate::amanah::kinds::by_code(code).ok_or(NoFirst::Head)?;
    if p.deployed_at(code, to).is_some() {
        return Ok(());
    }
    match reads.code_hash(&p.logic) {
        Ok(Some(_)) => Ok(()),
        Ok(None) => Err(NoFirst::NoCode),
        Err(_) => Err(NoFirst::Head),
    }
}


pub const R_STANDARD_ABSENT: &str = "align.standard-absent";
pub const R_STANDARD_UNREAD: &str = "align.standard-unread";

fn given_unconfirmed(given: &Given, missed: &[(String, galeed_venue::deployment::NoFirst)]) -> Option<String> {
    let (code, e) = missed.iter().find(|(c, _)| given.from_block(c).is_some())?;
    Some(crate::lang::with_detail(if e.absent() { R_STANDARD_ABSENT } else { R_STANDARD_UNREAD }, code))
}

pub fn found_given(reads: &dyn Reads, codes: &[String], to: u64, given: &Given) -> (Given, Vec<(String, galeed_venue::deployment::NoFirst)>) {
    let mut out = given.clone();
    let mut missed: Vec<(String, galeed_venue::deployment::NoFirst)> = Vec::new();
    for code in codes {
        if missed.iter().any(|(c, _)| c.eq_ignore_ascii_case(code)) {
            continue;
        }
        if out.from_block(code).is_some() {
            if let Err(e) = given.from_block(code).map_or(Ok(()), |_| standard_there(reads, code, to)) {
                out.from_blocks.retain(|(c, _)| !c.trim().eq_ignore_ascii_case(code));
                missed.push((code.clone(), e));
            }
            continue;
        }
        match standard_found(reads, code, to) {
            Some(Ok(b)) => out.from_blocks.push((code.clone(), b)),
            Some(Err(e)) => missed.push((code.clone(), e)),
            None => {}
        }
    }
    (out, missed)
}

fn standard_codes(body: &Value, to: u64) -> Vec<String> {
    let Some(Value::Arr(items)) = body.get(crate::amanah::member::STANDARDS) else { return Vec::new() };
    let code = |i: &Value| i.get(crate::amanah::member::CODE_HASH).and_then(Value::as_str).map(|c| c.trim().to_ascii_lowercase());
    let there: Vec<String> = items.iter().filter(|i| int_of(i, crate::amanah::member::CHAIN_ID) == Some(to)).filter_map(code).collect();
    let mut out: Vec<String> = items.iter().filter(|i| int_of(i, crate::amanah::member::CHAIN_ID) != Some(to)).filter_map(code).filter(|c| !there.contains(c)).collect();
    out.sort();
    out.dedup();
    out
}

fn missed_face(missed: &[(String, galeed_venue::deployment::NoFirst)]) -> Value {
    Value::Arr(missed.iter().map(|(c, e)| Value::Obj(vec![(G_CODE.to_string(), Value::Str(c.clone())), ("why".to_string(), Value::Str(e.code()))])).collect())
}

pub const START_NOT_FOUND: &str = "startNotFound";

pub const FROM_FOUND: &str = "fromBlock";

pub fn carry_draft(data: &Path, reads: &dyn Reads, draft: &crate::amanah::Draft, venue: &str, to: u64, given: &Given) -> Result<DraftMoved, String> {
    use crate::amanah::{member, Quote, KEY_SEP};
    let venue = venue.trim().to_ascii_lowercase();
    let (from, part) = match venue.split_once(KEY_SEP) {
        Some((c, p)) if c.parse::<u64>().is_ok() => (c.parse::<u64>().ok(), p.to_string()),
        _ => (None, venue.clone()),
    };
    let here = |chain: u64, part: &str| draft.items.iter().any(|it| it.chain_id == chain && it.key_part().eq_ignore_ascii_case(part));
    if here(to, &part) {
        return Err(crate::amanah::R_VENUE_EXISTS.to_string());
    }
    let item = draft.items.iter().find(|it| it.key_part().eq_ignore_ascii_case(&part) && it.chain_id != to && from.is_none_or(|f| it.chain_id == f)).ok_or_else(|| crate::lang::with_detail(galeed_cli::names::R_NOT_DECLARED, &venue))?;
    let of_venue = |q: &&Quote| q.chain() == item.chain_id && q.key.split(KEY_SEP).nth(1).is_some_and(|p| p.eq_ignore_ascii_case(&part));
    let quotes: Vec<&Quote> = draft.quotes.iter().filter(of_venue).collect();
    let encoded: Vec<(String, Value)> = quotes.iter().filter_map(|q| q.encode().ok().map(|b| (q.key.clone(), Value::Str(galeed::hexform::encode(&b))))).collect();
    let list = if item.standard { member::STANDARDS } else { member::VENUES };
    let body = Value::Obj(vec![(list.to_string(), Value::Arr(vec![item.value()])), (member::QUOTES.to_string(), Value::Obj(encoded))]);
    let moved = carry_venues(data, reads, &body, to, given)?;
    let carried = match moved.body.get(list) {
        Some(Value::Arr(a)) => a.iter().find(|i| int_of(i, member::CHAIN_ID) == Some(to)).cloned(),
        _ => None,
    };
    let Some(carried) = carried else { return Err(crate::lang::with_detail(crate::panel::R_NO_TARGET, &venue)) };
    let mut new = item.clone();
    new.chain_id = to;
    if item.standard {
        new.from_block = int_of(&carried, member::FROM_BLOCK).unwrap_or(item.from_block);
    } else {
        new.contract = carried.get(member::CONTRACT).and_then(Value::as_str).unwrap_or(&item.contract).to_string();
    }
    if here(to, new.key_part()) {
        return Err(crate::amanah::R_VENUE_EXISTS.to_string());
    }
    let mut out = draft.clone();
    let mut wrote = 1;
    let type_string = quotes.first().map(|q| q.type_string.clone()).unwrap_or_default();
    let mut quotes_left = moved.quotes_left.clone();
    if let Some(Value::Obj(rows)) = moved.body.get(member::QUOTES) {
        for (k, v) in rows.iter().filter(|(k, _)| k.split(KEY_SEP).next().and_then(|c| c.parse::<u64>().ok()) == Some(to)) {
            let Some(cells) = v.as_str().and_then(|h| galeed_venue::quote::cells_of(&type_string, &galeed::hexform::decode_form(h))) else { continue };
            if !out.quotes.iter().any(|q| q.key == *k) {
                out.quotes.push(Quote { key: k.clone(), type_string: type_string.clone(), cells });
                wrote += 1;
            }
        }
    }
    for q in quotes.iter().filter(|q| q.encode().is_err()) {
        match q.key.split(KEY_SEP).nth(2) {
            None => {
                let key = crate::amanah::quote_key(to, new.key_part(), None);
                if !out.quotes.iter().any(|x| x.key == key) {
                    out.quotes.push(Quote::blank(&key, &q.type_string));
                    wrote += 1;
                }
            }
            Some(t) => quotes_left.push(crate::amanah::LeftQuote { chain: to, key: q.key.clone(), token: t.to_ascii_lowercase() }),
        }
    }
    let venue_to = crate::amanah::quote_key(to, new.key_part(), None);
    out.items.push(new);
    Ok(DraftMoved { draft: out, venue: venue_to, wrote, moved: Moved { quotes_left, ..moved }, given: given.clone() })
}

fn draft_there(data: &Path, account: &str, guild: bool) -> Result<crate::amanah::Draft, String> {
    let unread = || crate::desk_action::drafts::R_DRAFT_UNREAD.to_string();
    if guild {
        return crate::roster::Draft::read(data, account).map(|r| r.terms_draft).ok_or_else(unread);
    }
    crate::amanah::Draft::look(data, account).map_err(|_| unread())
}

fn draft_onto(data: &Path, account: &str, guild: bool, was: &crate::amanah::Draft, now: &crate::amanah::Draft) -> Result<bool, String> {
    let _turn = crate::kept::changing();
    if draft_there(data, account, guild)? != *was {
        return Ok(false);
    }
    if !guild {
        return crate::desk_action::drafts::keep_judge(data, account, now).map(|()| true);
    }
    let mut r = crate::roster::Draft::read(data, account).ok_or_else(|| crate::desk_action::drafts::R_DRAFT_UNREAD.to_string())?;
    r.terms_draft = now.clone();
    crate::desk_action::drafts::keep_roster(data, account, &mut r).map(|()| true)
}

pub fn carry_in_draft(data: &Path, account: &str, reads: &dyn Reads, venue: &str, to: u64, given: &Given) -> Result<DraftMoved, String> {
    let guild = Seat::here(data, account).role == Role::Guild;
    let low = venue.trim().to_ascii_lowercase();
    loop {
        let draft = draft_there(data, account, guild)?;
        let codes: Vec<String> = draft.items.iter().filter(|it| it.standard && it.chain_id != to && low.ends_with(&it.key_part().trim().to_ascii_lowercase())).map(|it| it.code_hash.trim().to_ascii_lowercase()).collect();
        let asked = given;
        let (given, missed) = found_given(reads, &codes, to, asked);
        if let Some(why) = given_unconfirmed(asked, &missed) {
            return Err(why);
        }
        let m = match carry_draft(data, reads, &draft, venue, to, &given) {
            Err(why) if why.split(crate::lang::DETAIL_JOIN).next() == Some(crate::panel::R_NO_TARGET) && missed.iter().any(|(_, e)| !e.absent()) => return Err(crate::lang::with_detail(R_START_UNFOUND, missed.iter().filter(|(_, e)| !e.absent()).map(|(_, e)| e.code()).collect::<Vec<_>>().join(" "))),
            other => other?,
        };
        if draft_onto(data, account, guild, &draft, &m.draft)? {
            crate::tokens::register(data, &m.moved.fresh)?;
            return Ok(m);
        }
    }
}

pub fn draft_moved_face(m: &DraftMoved, to: u64, given: &Given) -> Vec<(&'static str, Value)> {
    vec![
        ("venue", Value::Str(m.venue.clone())),
        ("chain", Value::Int(to)),
        ("wrote", Value::Int(m.wrote as u64)),
        ("notCarried", not_carried_face(&m.moved.left)),
        (QUOTES_NOT_CARRIED, quotes_left_face(&m.moved.quotes_left)),
        (GIVEN, given.face()),
        (FRESH_TOKENS, fresh_face(&m.moved.fresh)),
    ]
}

fn int_of(v: &Value, k: &str) -> Option<u64> {
    match v.get(k) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    }
}

fn current_body(seat: &Seat) -> Result<Option<Value>, String> {
    match seat.role {
        Role::Guild => Ok(guild_covenant(seat)?.map(|c| covenant_body(&c))),
        Role::Judge | Role::Verifier => Ok(carried_body(&seat.ledger())),
    }
}

fn guild_covenant(seat: &Seat) -> Result<Option<galeed_roster::Covenant>, String> {
    let Some(first) = seat.set().first().copied() else { return Ok(None) };
    let w = seat.line(first).ok_or_else(|| R_NO_NODE.to_string())?;
    let (net, eps) = net_of(&w)?;
    let (logs, _) = galeed_cli::v4::identity_logs(&net, &eps, first, &w.registry.trim().to_ascii_lowercase(), 0, std::slice::from_ref(&seat.me)).map_err(|f| crate::roster::reason_of(&f))?;
    Ok(crate::roster::covenant_in(&logs, first, &seat.me))
}

pub(crate) fn covenant_body(c: &galeed_roster::Covenant) -> Value {
    use crate::amanah::member;
    let quotes = c.quotes.clone().unwrap_or(Value::Obj(Vec::new()));
    let mut standards: Vec<Value> = Vec::new();
    for (key, _) in quotes.as_obj().unwrap_or_default() {
        let Ok(galeed_roster::QuoteKey { chain, item: galeed_roster::QuoteItem::Standard(code), .. }) = galeed_roster::quote_key(key) else { continue };
        let one = Value::Obj(vec![(member::CHAIN_ID.to_string(), Value::Int(chain)), (member::CODE_HASH.to_string(), Value::Str(code.to_ascii_lowercase()))]);
        if !standards.contains(&one) {
            standards.push(one);
        }
    }
    Value::Obj(vec![
        (member::QUOTES.to_string(), quotes),
        (member::STANDARDS.to_string(), Value::Arr(standards)),
        (member::VENUES.to_string(), c.raw.get(galeed_roster::key::VENUES).cloned().unwrap_or(Value::Arr(Vec::new()))),
        ("version".to_string(), Value::Int(c.version)),
    ])
}

fn covenant_moved(c: &galeed_roster::Covenant, body: &Value) -> crate::roster::Draft {
    let mut draft = crate::roster::Draft::default();
    draft.adopt_covenant(c);
    draft.terms_draft.version = int_of(body, "version").unwrap_or(c.version.saturating_add(1));
    draft.terms_draft.quotes.clear();
    draft.carried_quotes = body.get(crate::amanah::member::QUOTES).and_then(Value::as_obj).map(<[_]>::to_vec).unwrap_or_default();
    draft.terms_draft.items = body
        .get(crate::amanah::member::VENUES)
        .and_then(Value::as_arr)
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
            Some(crate::amanah::Item { chain_id: int_of(v, crate::amanah::member::CHAIN_ID)?, contract: text(crate::amanah::member::CONTRACT)?, code_hash: text(crate::amanah::member::CODE_HASH)?, ..crate::amanah::Item::default() })
        })
        .collect();
    draft
}

pub(crate) fn carried_body(rows: &[crate::ledger::Row]) -> Option<Value> {
    latest_version(rows).filter(|v| v.track == galeed_cli::names::TRACK_PERSONAL).map(|v| v.body)
}

fn latest_version(rows: &[crate::ledger::Row]) -> Option<crate::amanah::Version> {
    crate::amanah::versions(rows).into_iter().max_by_key(|v| v.seq)
}

pub fn fresh_face(rows: &[galeed_store::global::TokenRow]) -> Value {
    Value::Arr(
        rows.iter()
            .map(|r| {
                Value::Obj(vec![
                    ("address".to_string(), Value::Str(r.address.clone())),
                    ("chain".to_string(), Value::Int(r.chain)),
                    ("decimals".to_string(), r.decimals.map_or(Value::Null, |d| Value::Int(u64::from(d)))),
                    ("label".to_string(), Value::Str(r.label.clone())),
                ])
            })
            .collect(),
    )
}

fn fresh_of(v: Option<&Value>) -> Vec<galeed_store::global::TokenRow> {
    let Some(Value::Arr(a)) = v else { return Vec::new() };
    a.iter()
        .filter_map(|x| {
            Some(galeed_store::global::TokenRow {
                chain: int_of(x, "chain")?,
                address: x.get("address")?.as_str()?.to_string(),
                label: x.get("label")?.as_str()?.to_string(),
                decimals: int_of(x, "decimals").and_then(|d| u8::try_from(d).ok()),
                decimals_source: galeed_store::global::DECIMALS_CHAIN.to_string(),
                single_source: false,
            })
        })
        .collect()
}

pub fn given_kept(seat: &Seat, chain: u64) -> Given {
    seat.settings().and_then(|s| s.extra.into_iter().find(|(k, _)| k == KEPT_GIVEN)).map(|(_, v)| v).filter(|v| int_of(v, G_CHAIN) == Some(chain)).map(|v| Given::of_face(&v)).unwrap_or_default()
}

pub(crate) fn keep_given(seat: &Seat, chain: u64, given: &Given) -> Result<(), String> {
    let home = seat.home().ok_or_else(|| R_NO_HOME.to_string())?;
    let held = seat.settings().is_some_and(|s| s.extra.iter().any(|(k, _)| k == KEPT_GIVEN));
    if given.is_empty() && !held {
        return Ok(());
    }
    let kept = match given.face() {
        Value::Obj(mut m) => {
            m.push((G_CHAIN.to_string(), Value::Int(chain)));
            m.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Obj(m)
        }
        other => other,
    };
    crate::settings::Settings::amend(&home, |s| {
        s.extra.retain(|(k, _)| k != KEPT_GIVEN);
        if !given.is_empty() {
            s.extra.push((KEPT_GIVEN.to_string(), kept));
        }
    })
    .map(|_| ())
    .map_err(|f| f.said().to_string())
}

fn without(body: &Value, to: u64) -> Value {
    let mut body = body.clone();
    if let Value::Obj(m) = &mut body {
        for (k, v) in m.iter_mut() {
            match v {
                Value::Arr(items) if ITEMS.contains(&k.as_str()) => items.retain(|i| int_of(i, "chainId") != Some(to)),
                Value::Obj(quotes) if k == crate::amanah::member::QUOTES => quotes.retain(|(key, _)| key.split(crate::amanah::KEY_SEP).next().and_then(|c| c.parse::<u64>().ok()) != Some(to)),
                _ => {}
            }
        }
    }
    body
}

fn given_refused(seat: &Seat, record: &Chain, given: &Given) -> Option<String> {
    let w = crate::endpoints::record_line(record)?;
    given_refused_on(seat, record.chain_id, given, &OnWire(&w))
}

fn given_refused_on(seat: &Seat, chain: u64, given: &Given, reads: &dyn Reads) -> Option<String> {
    match current_body(seat) {
        Ok(Some(body)) => carry_venues(&seat.data, reads, &without(&body, chain), chain, given).err(),
        Ok(None) => None,
        Err(why) => Some(why),
    }
}

fn finish_given(seat: &Seat, chain: u64, given: &Given) -> Result<(), String> {
    if given.tokens.is_empty() {
        return keep_given(seat, chain, &Given::default());
    }
    let w = seat.line(chain).ok_or_else(|| R_NO_NODE.to_string())?;
    finish_given_on(seat, chain, given, &OnWire(&w))
}

fn finish_given_on(seat: &Seat, chain: u64, given: &Given, reads: &dyn Reads) -> Result<(), String> {
    if let Some(body) = current_body(seat)? {
        let moved = carry_venues(&seat.data, reads, &without(&body, chain), chain, given)?;
        crate::tokens::register(&seat.data, &moved.fresh)?;
    }
    keep_given(seat, chain, &Given::default())
}


fn draft_follows(seat: &Seat, reads: &dyn Reads, chain: u64, given: &Given) -> Result<(), String> {
    loop {
        let Ok(was) = crate::amanah::Draft::look(&seat.data, &seat.account) else { return Ok(()) };
        let mut draft = was.clone();
        for it in was.items.iter().filter(|it| it.chain_id != chain) {
            if let Ok(m) = carry_draft(&seat.data, reads, &draft, &crate::amanah::quote_key(it.chain_id, it.key_part(), None), chain, given) {
                draft = m.draft;
            }
        }
        if draft == was || draft_onto(&seat.data, &seat.account, false, &was, &draft)? {
            return Ok(());
        }
    }
}

fn quoted_on(body: &Value, to: u64) -> bool {
    body.get(crate::amanah::member::QUOTES).and_then(Value::as_obj).unwrap_or_default().iter().any(|(k, _)| k.split(crate::amanah::KEY_SEP).next().and_then(|c| c.parse::<u64>().ok()) == Some(to))
}

fn carries_to(role: Role, body: &Value, to: u64) -> bool {
    let lists: &[&str] = if role == Role::Guild { &ITEMS[..1] } else { &ITEMS };
    (role == Role::Guild && quoted_on(body, to)) || lists.iter().any(|k| match body.get(k) {
        Some(Value::Arr(a)) => a.iter().any(|i| int_of(i, "chainId") == Some(to)),
        _ => false,
    })
}

fn on_chain(body: &Value, to: u64) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    if let Value::Obj(m) = body {
        for (k, v) in m {
            match v {
                Value::Arr(items) if ITEMS.contains(&k.as_str()) => out.extend(items.iter().filter(|i| int_of(i, "chainId") == Some(to)).map(|i| [k.as_bytes(), &galeed::json::canon_bytes(i)].concat())),
                Value::Obj(quotes) if k == crate::amanah::member::QUOTES => out.extend(quotes.iter().filter(|(key, _)| key.split(crate::amanah::KEY_SEP).next().and_then(|c| c.parse::<u64>().ok()) == Some(to)).map(|(key, q)| [key.as_bytes(), &galeed::json::canon_bytes(q)].concat())),
                _ => {}
            }
        }
    }
    out.sort();
    out
}

fn wants_version(seat: &Seat, w: &Wire, given: &Given) -> Result<Option<Moved>, String> {
    version_for(seat, &OnWire(w), w.chain_id, given)
}

fn version_for(seat: &Seat, reads: &dyn Reads, to: u64, given: &Given) -> Result<Option<Moved>, String> {
    let Some(body) = current_body(seat)? else { return Ok(None) };
    if !carries_to(seat.role, &body, to) {
        let moved = carry_venues(&seat.data, reads, &body, to, given)?;
        return Ok(carries_to(seat.role, &moved.body, to).then_some(moved));
    }
    if given.is_empty() {
        return Ok(None);
    }
    let moved = carry_venues(&seat.data, reads, &without(&body, to), to, given)?;
    Ok((carries_to(seat.role, &moved.body, to) && on_chain(&moved.body, to) != on_chain(&body, to)).then_some(moved))
}

type LeftBehind = (Vec<String>, Vec<crate::amanah::LeftQuote>);

pub fn not_carried(seat: &Seat, w: &Wire, given: &Given) -> Result<LeftBehind, String> {
    match current_body(seat)? {
        Some(body) => carry_venues(&seat.data, &OnWire(w), &body, w.chain_id, given).map(|m| (m.left, m.quotes_left)),
        None => Ok(LeftBehind::default()),
    }
}

pub fn plan(seat: &Seat, record: &Chain, contracts: Option<&crate::own::Verdicts>, given: &Given) -> Plan {
    let Checked { pre, nodes, gas } = precheck(seat, record, contracts);
    let mut fees = Vec::new();
    let mut left = Vec::new();
    let mut quotes_left = Vec::new();
    let mut fresh_tokens = Vec::new();
    let mut refused = None;
    let given = given.clone();
    let Some(w) = crate::endpoints::record_line(record) else { return Plan { pre, nodes, gas, fees, left, quotes_left, earlier: Vec::new(), given, fresh: fresh_tokens, refused } };
    let earlier = crate::moves::earlier_there(&seat.data, &seat.account, &seat.me, &w);
    let sender = word20(&seat.me).unwrap_or([0u8; 20]);
    let registry = word20(&w.registry).unwrap_or([0u8; 20]);
    let set = seat.set();
    let rows = seat.ledger();
    let bytes_of = |id: &str| rows.iter().find(|r| r.entry_id.eq_ignore_ascii_case(id)).map(|r| r.bytes.clone()).unwrap_or_default();
    let anchor_fee = |w: &Wire, ids: &[String]| -> Result<u128, String> {
        let mut sum = 0u128;
        for id in ids {
            sum = sum.saturating_add(fee_of(w, &sender, galeed_anchor::tx::Call::Anchor { registry: word20(&w.registry).unwrap_or(registry), entries: vec![bytes_of(id)] })?);
        }
        Ok(sum)
    };
    let things = Thing::of(seat.role);
    let check = if pre.iter().all(|(p, r)| r.is_ok() || *p == Pre::Gas) { Some(pending_check(seat, record, things)) } else { None };
    let lacking = |t: Thing| check.as_ref().map(|c| c.rows.iter().any(|r| r.thing == t && r.have != Have::In)).unwrap_or(true);
    match seat.role {
        Role::Judge => {
            let mv = moves(&rows);
            let missing: Vec<String> = check.as_ref().and_then(|c| c.rows.iter().find(|r| r.thing == Thing::Moves).map(|r| match &r.have {
                Have::Lack(ids) => ids.iter().filter(|id| !galeed::hexform::is_hex20(id)).cloned().collect(),
                _ => Vec::new(),
            })).unwrap_or(mv);
            if !missing.is_empty() {
                fees.push(Fee { chain: record.chain_id, leg: Leg::Moves, count: missing.len(), wei: anchor_fee(&w, &missing) });
            }
            let latest = latest_version(&rows);
            let fresh = match wants_version(seat, &w, &given) {
                Ok(m) => m,
                Err(why) => {
                    refused = Some(why);
                    None
                }
            };
            if let Some(m) = &fresh {
                fresh_tokens = m.fresh.clone();
            }
            match not_carried(seat, &w, &given) {
                Ok(l) => (left, quotes_left) = l,
                Err(why) => refused = refused.or(Some(why)),
            }
            if let Some(v) = &latest {
                let probe = galeed_anchor::tx::Call::Anchor { registry, entries: vec![bytes_of(&v.entry_id)] };
                let old: Vec<String> = versions(&rows).into_iter().filter(|id| check.as_ref().is_none_or(|c| c.rows.iter().any(|r| r.thing == Thing::Amanah && matches!(&r.have, Have::Lack(ids) if ids.contains(id))))).collect();
                let count = old.len() + usize::from(fresh.is_some());
                if count > 0 {
                    let wei = anchor_fee(&w, &old).and_then(|a| if fresh.is_some() { fee_of(&w, &sender, probe.clone()).map(|b| a.saturating_add(b)) } else { Ok(a) });
                    fees.push(Fee { chain: record.chain_id, leg: Leg::Amanah, count, wei });
                }
                if fresh.is_some() {
                    for c in &set {
                        if let Some(l) = seat.line(*c) {
                            fees.push(Fee { chain: *c, leg: Leg::Amanah, count: 1, wei: fee_of(&l, &sender, galeed_anchor::tx::Call::Anchor { registry: word20(&l.registry).unwrap_or(registry), entries: vec![bytes_of(&v.entry_id)] }) });
                        }
                    }
                }
            }
            if let Some(doc) = doc_or_owed(seat, &all_of(&set, record.chain_id)) {
                fees.push(Fee { chain: record.chain_id, leg: Leg::Doc, count: 1, wei: fee_of(&w, &sender, galeed_anchor::tx::Call::Publish { registry, document: doc.clone() }) });
                for c in &set {
                    if let Some(l) = seat.line(*c) {
                        fees.push(Fee { chain: *c, leg: Leg::Doc, count: 1, wei: fee_of(&l, &sender, galeed_anchor::tx::Call::Publish { registry: word20(&l.registry).unwrap_or(registry), document: doc.clone() }) });
                    }
                }
            }
            if lacking(Thing::Status) && check.is_some() {
                fees.push(Fee { chain: record.chain_id, leg: Leg::Status, count: 1, wei: fee_of(&w, &sender, galeed_anchor::tx::Call::SetStatus { active: false, registry }) });
            }
            let owed: Vec<String> = set.first().and_then(|c| seat.line(*c)).and_then(|f| wanted(seat, &f).ok()).map(|want| goes_to(&w, &want, lack(&want, &There { now: wall_now(), ..There::default() }))).unwrap_or_default();
            if !owed.is_empty() {
                fees.push(Fee { chain: record.chain_id, leg: Leg::Referral, count: owed.len(), wei: anchor_fee(&w, &owed) });
            }
        }
        Role::Guild => {
            let first_logs = set.first().and_then(|c| seat.line(*c)).and_then(|f| net_of(&f).ok().and_then(|(net, eps)| galeed_cli::v4::identity_logs(&net, &eps, f.chain_id, &f.registry.trim().to_ascii_lowercase(), 0, std::slice::from_ref(&seat.me)).ok()).map(|(l, _)| l));
            let moved = match (wants_version(seat, &w, &given), not_carried(seat, &w, &given)) {
                (Ok(m), Ok(l)) => {
                    (left, quotes_left) = l;
                    m
                }
                (Err(why), _) | (_, Err(why)) => {
                    refused = Some(why);
                    None
                }
            };
            let again = moved.as_ref().and_then(|m| guild_covenant(seat).ok().flatten().map(|c| (c.guild.clone(), covenant_moved(&c, &m.body))));
            let doc_on = |c: u64| again.as_ref().and_then(|(g, d)| d.covenant_bytes(g, c, wall_now()).ok());
            if let Some(m) = &moved {
                fresh_tokens = m.fresh.clone();
                for c in &set {
                    let (Some(on), Some(doc)) = (seat.line(*c), doc_on(*c)) else { continue };
                    fees.push(Fee { chain: *c, leg: Leg::Covenant, count: 1, wei: fee_of(&on, &sender, galeed_anchor::tx::Call::Publish { registry: word20(&on.registry).unwrap_or(registry), document: doc }) });
                }
            }
            for (leg, kind) in [(Leg::Card, galeed_roster::Kind::Guildcard), (Leg::Roster, galeed_roster::Kind::Roster), (Leg::Covenant, galeed_roster::Kind::Guildamanah)] {
                let Some(doc) = first_logs.as_ref().and_then(|l| l.candidate_of(&seat.me, kind)).map(|p| p.document.clone()) else { continue };
                let doc = doc_on(record.chain_id).filter(|_| leg == Leg::Covenant).unwrap_or(doc);
                if leg.thing().is_some_and(lacking) {
                    fees.push(Fee { chain: record.chain_id, leg, count: 1, wei: fee_of(&w, &sender, galeed_anchor::tx::Call::Publish { registry, document: doc }) });
                }
            }
            if lacking(Thing::Status) && check.is_some() {
                fees.push(Fee { chain: record.chain_id, leg: Leg::Status, count: 1, wei: fee_of(&w, &sender, galeed_anchor::tx::Call::SetStatus { active: false, registry }) });
            }
            if lacking(Thing::Referral) {
                let owed: Option<Vec<String>> = check.as_ref().and_then(|c| c.rows.iter().find(|r| r.thing == Thing::Referral)).and_then(|r| match &r.have {
                    Have::Lack(ids) => Some(ids.clone()),
                    _ => None,
                });
                let first = set.first().and_then(|c| seat.line(*c));
                if let Some(want) = first.as_ref().and_then(|f| wanted(seat, f).ok()) {
                    let now = wall_now();
                    let ids = goes_to(&w, &want, owed.unwrap_or_else(|| lack(&want, &There { now, ..There::default() })));
                    let at = crate::roster::on_chain(&seat.data, &seat.account, None).map(|a| crate::roster::written_address(&a)).unwrap_or_else(|_| seat.me.clone());
                    let docs: Vec<Vec<u8>> = want.iter().filter(|d| ids.contains(&d.id)).filter_map(|d| crate::publish::referral::guild_doc(&at, now, &twin_on(&d.body, record.chain_id, None)).ok()).collect();
                    if !docs.is_empty() {
                        let wei = docs.iter().try_fold(0u128, |sum, doc| fee_of(&w, &sender, galeed_anchor::tx::Call::Publish { registry, document: doc.clone() }).map(|f| sum.saturating_add(f)));
                        fees.push(Fee { chain: record.chain_id, leg: Leg::Referral, count: docs.len(), wei });
                    }
                }
            }
        }
        Role::Verifier => {
            if lacking(Thing::Service) {
                let doc = galeed_cli::service::record(&seat.me, &[], 0).unwrap_or_default();
                fees.push(Fee { chain: record.chain_id, leg: Leg::Service, count: 1, wei: fee_of(&w, &sender, galeed_anchor::tx::Call::Publish { registry, document: doc }) });
            }
        }
    }
    Plan { pre, nodes, gas, fees, left, quotes_left, earlier, given, fresh: fresh_tokens, refused }
}

fn pending_check(seat: &Seat, record: &Chain, things: &[Thing]) -> Shown {
    match pending(seat, record.chain_id) {
        Some(_) => check_on(seat, &[record.chain_id], things),
        None => check_record(seat, record, things),
    }
}

fn check_record(seat: &Seat, record: &Chain, things: &[Thing]) -> Shown {
    let Some(w) = crate::endpoints::record_line(record) else { return Shown::default() };
    let set = seat.set();
    let Some(first) = set.first().and_then(|c| seat.line(*c)) else { return Shown::default() };
    let want = match want_of(seat, &first, things) {
        Ok(w) => w,
        Err(e) => return Shown { rows: things.iter().map(|t| Row { chain: record.chain_id, thing: *t, have: Have::Unread(e.clone()) }).collect(), sent: Vec::new(), unquoted: Vec::new(), twins: Vec::new() },
    };
    let read = read_on(seat, &w, things, &want);
    Shown { rows: things.iter().filter_map(|t| judged(*t, &want, &read, &seat.me).map(|have| Row { chain: record.chain_id, thing: *t, have })).collect(), sent: Vec::new(), unquoted: Vec::new(), twins: Vec::new() }
}

fn doc_named_now(seat: &Seat) -> Result<String, String> {
    crate::publish::doc_entry_of(&seat.data, &seat.account, galeed_cli::v3::DocPick::Kept(kept_entry(seat).as_deref()))
}

pub fn doc_stands(seat: &Seat, chains: &[u64]) -> bool {
    let current = || match (doc_named_now(seat), kept_entry(seat)) {
        (Ok(now), Some(kept)) => now.eq_ignore_ascii_case(&kept),
        _ => true,
    };
    doc_bytes(&seat.data, &seat.account).is_some_and(|doc| doc_lists(seat, chains) && current() && crate::publish::judge_doc_refused(&seat.data, &seat.account, &seat.me, &doc).is_none())
}

pub fn doc_due(seat: &Seat, chains: &[u64]) -> bool {
    doc_owed(seat).is_some() || (doc_bytes(&seat.data, &seat.account).is_some() && doc_named_now(seat).is_ok() && !doc_stands(seat, chains))
}

fn doc_lists(seat: &Seat, chains: &[u64]) -> bool {
    let Some(doc) = doc_bytes(&seat.data, &seat.account) else { return false };
    let Some(v) = galeed::json::read_open(&doc) else { return false };
    let basis = galeed_cli::basisgen::doc_basis(&v).unwrap_or(Value::Null);
    let listed = galeed_cli::basisgen::chain_ids_of(&[basis]);
    chains.iter().all(|c| listed.contains(c))
}

pub fn basis_over(data: &Path, account: &str, chains: &[u64]) -> Result<(Value, u64), String> {
    let rows = crate::ledger::read(data, account).rows().map(|r| r.to_vec())?;
    let entries: Vec<Vec<u8>> = rows.iter().map(|r| r.bytes.clone()).collect();
    let material = galeed_cli::basisgen::SeatMaterial::of(account, &entries);
    let mut parts = Vec::new();
    let mut heads = std::collections::BTreeMap::new();
    let mut issued = None;
    for c in chains {
        let w = crate::endpoints::chain_line(data, account, *c).ok_or_else(|| R_NO_NODE.to_string())?;
        let (net, eps) = net_of(&w)?;
        if issued.is_none() {
            issued = Some(crate::chaintime::ChainNow::read_said(&net.wire, &eps, *c)?.secs());
        }
        let h = head_of(&w)?;
        heads.insert(*c, h);
        parts.push(material.window(*c, Some(&w.registry), h));
    }
    Ok((galeed_cli::basisgen::merge(&parts, &heads), issued.unwrap_or(0)))
}

pub fn doc_built(data: &Path, account: &str, judge: &str, chains: &[u64], entry_id: &str, card: &crate::amanah::Card) -> Result<Vec<u8>, String> {
    let (basis, issued) = basis_over(data, account, chains)?;
    crate::amanah::judge_doc(judge, issued, entry_id, account, basis, card).map_err(|t| t.name().to_string())
}

pub fn doc_over(data: &Path, account: &str, judge: &str, chains: &[u64], entry_id: &str, card: &crate::amanah::Card) -> Result<Vec<u8>, String> {
    let doc = doc_built(data, account, judge, chains, entry_id, card)?;
    crate::amanah::keep_doc(data, account, entry_id, &doc)?;
    Ok(doc)
}

fn doc_now(seat: &Seat, signer: &crate::account::Signer, chains: &[u64]) -> Result<(), String> {
    let entry = doc_named_now(seat)?;
    let card = crate::amanah::Card::read(&seat.data, &seat.account);
    doc_over(&seat.data, &seat.account, signer.key(), chains, &entry, &card).map(|_| ())
}

fn mint_version(seat: &Seat, signer: &crate::account::Signer, body: Value) -> Step {
    let bad = |says: &str| Step { ok: false, says: says.to_string(), entry_id: String::new() };
    let Some((root, dir)) = crate::publish::ledger_at(&seat.data, &seat.account) else { return bad("no-key") };
    let key = match key_of(&seat.data, signer) {
        Ok(k) => k,
        Err(e) => return bad(&e),
    };
    crate::publish::step_of(&galeed_cli::v1::mint(galeed_cli::v1::Mint { key, root, dir, entry_type: galeed::body::AMANAH, body }))
}

fn leg_now(seat: &Seat, record: &Chain, leg: Leg, given: &Given) -> LegState {
    let chain = record.chain_id;
    match leg {
        Leg::Set => {
            if standing_of(seat, chain).is_some_and(|s| s.anchors()) {
                LegState::Done
            } else {
                LegState::Todo
            }
        }
        Leg::Doc => {
            let mut all = seat.set();
            if !all.contains(&chain) {
                all.push(chain);
            }
            if doc_bytes(&seat.data, &seat.account).is_none() {
                return if doc_owed(seat).is_some() { LegState::Todo } else { LegState::Done };
            }
            if !doc_stands(seat, &all) {
                return LegState::Todo;
            }
            let rows = check_on(seat, &all, &[Thing::Doc]);
            if rows.rows.iter().all(|r| r.have == Have::In) { LegState::Done } else { LegState::Todo }
        }
        Leg::Amanah => {
            let Some(w) = seat.line(chain) else { return LegState::Todo };
            if !matches!(wants_version(seat, &w, given), Ok(None)) {
                return LegState::Todo;
            }
            let mut all = seat.set();
            if !all.contains(&chain) {
                all.push(chain);
            }
            let rows = check_on(seat, &all, &[Thing::Amanah]);
            if rows.rows.iter().all(|r| r.have == Have::In) { LegState::Done } else { LegState::Todo }
        }
        other => {
            if other == Leg::Covenant {
                let Some(w) = seat.line(chain) else { return LegState::Todo };
                if !matches!(wants_version(seat, &w, given), Ok(None)) {
                    return LegState::Todo;
                }
            }
            let Some(t) = other.thing() else { return LegState::Done };
            let rows = check_on(seat, &[chain], &[t]);
            if rows.rows.iter().all(|r| r.have == Have::In) { LegState::Done } else { LegState::Todo }
        }
    }
}

fn leg_unread(seat: &Seat, record: &Chain, leg: Leg) -> Option<String> {
    let chain = record.chain_id;
    let mut all = seat.set();
    if !all.contains(&chain) {
        all.push(chain);
    }
    let (chains, thing) = match leg {
        Leg::Doc => (all, Thing::Doc),
        Leg::Amanah => (all, Thing::Amanah),
        other => (vec![chain], other.thing()?),
    };
    check_on(seat, &chains, &[thing]).rows.into_iter().find_map(|r| match r.have {
        Have::Unread(w) => Some(crate::lang::with_detail(&w, r.chain)),
        _ => None,
    })
}

pub fn legs_now(seat: &Seat, record: &Chain, given: &Given) -> Vec<(Leg, LegState)> {
    Leg::of(seat.role).iter().map(|l| (*l, leg_now(seat, record, *l, given))).collect()
}

fn run_leg(seat: &Seat, signer: &crate::account::Signer, record: &Chain, leg: Leg, now: u64, given: &Given) -> Step {
    let ok = Step { ok: true, says: String::new(), entry_id: String::new() };
    let chain = record.chain_id;
    match leg {
        Leg::Set => match promote(seat, chain) {
            Ok(()) => ok,
            Err(e) => Step { ok: false, says: e, entry_id: String::new() },
        },
        Leg::Amanah => {
            let Some(w) = seat.line(chain) else { return Step { ok: false, says: R_NO_NODE.to_string(), entry_id: String::new() } };
            match wants_version(seat, &w, given) {
                Ok(Some(moved)) => {
                    let minted = mint_version(seat, signer, moved.body);
                    if !minted.ok {
                        return minted;
                    }
                }
                Ok(None) => {}
                Err(why) => return Step { ok: false, says: why, entry_id: String::new() },
            }
            if let Err(why) = draft_follows(seat, &OnWire(&w), chain, given) {
                return Step { ok: false, says: why, entry_id: String::new() };
            }
            let mut all = seat.set();
            if !all.contains(&chain) {
                all.push(chain);
            }
            for row in check_on(seat, &all, &[Thing::Amanah]).lacking() {
                let s = fix_row(seat, signer, row, now);
                if !s.ok {
                    return s;
                }
            }
            ok
        }
        Leg::Doc => {
            let mut all = seat.set();
            if !all.contains(&chain) {
                all.push(chain);
            }
            if doc_due(seat, &all) {
                if let Err(e) = doc_now(seat, signer, &all) {
                    return Step { ok: false, says: e, entry_id: String::new() };
                }
            }
            for row in check_on(seat, &all, &[Thing::Doc]).lacking() {
                let s = fix_row(seat, signer, row, now);
                if !s.ok {
                    return s;
                }
            }
            ok
        }
        other => {
            if other == Leg::Covenant {
                let s = covenant_leg(seat, signer, chain, now, given);
                if !s.ok {
                    return s;
                }
            }
            let Some(t) = other.thing() else { return ok };
            for row in check_on(seat, &[chain], &[t]).lacking() {
                let s = fix_row(seat, signer, row, now);
                if !s.ok {
                    return s;
                }
            }
            ok
        }
    }
}

fn covenant_leg(seat: &Seat, signer: &crate::account::Signer, chain: u64, now: u64, given: &Given) -> Step {
    let bad = |says: &str| Step { ok: false, says: says.to_string(), entry_id: String::new() };
    let Some(w) = seat.line(chain) else { return bad(R_NO_NODE) };
    let moved = match wants_version(seat, &w, given) {
        Ok(Some(m)) => m,
        Ok(None) => return Step { ok: true, says: String::new(), entry_id: String::new() },
        Err(why) => return bad(&why),
    };
    let draft = match guild_covenant(seat) {
        Ok(Some(c)) => covenant_moved(&c, &moved.body),
        Ok(None) => return bad(R_NOT_SENT),
        Err(why) => return bad(&why),
    };
    let key = match key_of(&seat.data, signer) {
        Ok(k) => k,
        Err(e) => return bad(&e),
    };
    let mut last = Step { ok: true, says: String::new(), entry_id: String::new() };
    for on in seat.set().into_iter().filter(|c| *c != chain).chain([chain]) {
        let Some(w) = seat.line(on) else { return bad(R_NO_NODE) };
        last = sent_step(crate::roster::covenant_publish(&seat.data, &seat.account, &key, &w, &draft, now, crate::company::Ask::Export));
        if !last.ok {
            return last;
        }
    }
    last
}

pub fn carry(seat: &Seat, signer: &crate::account::Signer, record: &Chain, now: u64, given: &Given, tell: &dyn Fn(&[(Leg, LegState)])) -> Vec<(Leg, LegState)> {
    if let Err(e) = keep_watch(seat, record) {
        let out: Vec<(Leg, LegState)> = Leg::of(seat.role).iter().map(|l| (*l, LegState::Failed(e.clone()))).collect();
        tell(&out);
        return out;
    }
    let record = pending(seat, record.chain_id).unwrap_or_else(|| record.clone());
    let mut out: Vec<(Leg, LegState)> = Leg::of(seat.role).iter().map(|l| (*l, LegState::Todo)).collect();
    for i in 0..out.len() {
        let leg = out[i].0;
        out[i].1 = if leg_now(seat, &record, leg, given) == LegState::Done {
            LegState::Done
        } else {
            let s = run_leg(seat, signer, &record, leg, now, given);
            match s {
                s if s.ok => leg_after(|| leg_now(seat, &record, leg, given), || leg_unread(seat, &record, leg)),
                s if leg == Leg::Referral && stays_behind(&s.says) => LegState::Held(s.says),
                s => LegState::Failed(s.says),
            }
        };
        tell(&out);
        if !out[i].1.settled() {
            break;
        }
    }
    out
}

const READ_AGAIN: [u64; 4] = [1, 2, 4, 8];

fn leg_after(now: impl Fn() -> LegState, unread: impl Fn() -> Option<String>) -> LegState {
    let mut waits = READ_AGAIN.iter();
    loop {
        if now() == LegState::Done {
            return LegState::Done;
        }
        let Some(why) = unread() else { return LegState::Failed(R_NOT_SENT.to_string()) };
        let Some(secs) = waits.next() else { return LegState::Unread(why) };
        galeed_chain::action::step_aside(galeed_chain::patience::waited(std::time::Duration::from_secs(*secs)));
    }
}

pub fn legs_face(legs: &[(Leg, LegState)]) -> Value {
    Value::Arr(
        legs.iter()
            .map(|(l, s)| {
                let mut m = vec![("step".to_string(), Value::Str(l.word().to_string())), ("state".to_string(), Value::Str(match s {
                    LegState::Done | LegState::Held(_) => "done",
                    LegState::Todo => "todo",
                    LegState::Unread(_) => "unread",
                    LegState::Failed(_) => "stopped",
                }.to_string()))];
                if let LegState::Held(w) | LegState::Failed(w) | LegState::Unread(w) = s {
                    m.push(("why".to_string(), Value::Str(w.clone())));
                }
                Value::Obj(m)
            })
            .collect(),
    )
}

pub fn legs_of(v: &Value) -> Vec<(Leg, LegState)> {
    match v {
        Value::Arr(a) => a
            .iter()
            .filter_map(|x| {
                let leg = Leg::of_word(x.get("step")?.as_str()?)?;
                let state = match x.get("state")?.as_str()? {
                    "done" => x.get("why").and_then(Value::as_str).map_or(LegState::Done, |w| LegState::Held(w.to_string())),
                    "todo" => LegState::Todo,
                    "unread" => LegState::Unread(x.get("why").and_then(Value::as_str).unwrap_or_default().to_string()),
                    _ => LegState::Failed(x.get("why").and_then(Value::as_str).unwrap_or_default().to_string()),
                };
                Some((leg, state))
            })
            .collect(),
        _ => Vec::new(),
    }
}

pub const QUOTES_NOT_CARRIED: &str = "quotesNotCarried";

pub fn quote_redo(chain: u64) -> String {
    use galeed_cli::names as n;
    format!("{} {}{} {chain}; {} {}{}", n::A_TOKEN_ADD, n::OPTION_PREFIX, n::O_CHAIN, n::V_AMANAH_PUBLISH, n::OPTION_PREFIX, n::O_DRAFT)
}

fn left_quote_face(l: &crate::amanah::LeftQuote) -> Value {
    Value::Obj(vec![("chain".to_string(), Value::Int(l.chain)), ("key".to_string(), Value::Str(l.key.clone())), ("token".to_string(), Value::Str(l.token.clone())), (galeed_cli::names::K_THEN.to_string(), Value::Str(quote_redo(l.chain)))])
}

pub fn plan_face(p: &Plan) -> Value {
    let (count, wei, unread) = p.total();
    Value::Obj(vec![
        ("pre".to_string(), Value::Arr(p.pre.iter().map(|(k, r)| {
            let mut m = vec![("check".to_string(), Value::Str(k.word().to_string())), ("ok".to_string(), Value::Bool(r.is_ok()))];
            if let Err(w) = r {
                m.push(("why".to_string(), Value::Str(w.clone())));
            }
            Value::Obj(m)
        }).collect())),
        ("fees".to_string(), Value::Arr(p.fees.iter().map(|f| {
            let mut m = vec![("chain".to_string(), Value::Int(f.chain)), ("step".to_string(), Value::Str(f.leg.word().to_string())), ("count".to_string(), Value::Int(f.count as u64))];
            match &f.wei {
                Ok(w) => m.push(("wei".to_string(), Value::Str(w.to_string()))),
                Err(e) => m.push(("why".to_string(), Value::Str(e.clone()))),
            }
            Value::Obj(m)
        }).collect())),
        ("nodes".to_string(), Value::Int(p.nodes as u64)),
        ("gas".to_string(), p.gas.map_or(Value::Null, |g| Value::Str(g.to_string()))),
        ("notCarried".to_string(), not_carried_face(&p.left)),
        (QUOTES_NOT_CARRIED.to_string(), quotes_left_face(&p.quotes_left)),
        (EARLIER_KEYS.to_string(), earlier_face(&p.earlier)),
        ("sends".to_string(), Value::Int(count as u64)),
        ("wei".to_string(), Value::Str(wei.to_string())),
        ("unread".to_string(), Value::Int(unread as u64)),
        (GIVEN.to_string(), p.given.face()),
        (FRESH_TOKENS.to_string(), fresh_face(&p.fresh)),
    ]
    .into_iter()
    .chain(p.refused.iter().map(|r| (GIVEN_REFUSED.to_string(), Value::Str(r.clone()))))
    .collect())
}

pub const EARLIER_KEYS: &str = "earlierKeys";
pub const KEPT_RECORD: &str = "record";
pub const KEPT_BALANCE: &str = "balance";

fn earlier_face(all: &[crate::moves::Earlier]) -> Value {
    let s = |x: &str| Value::Str(x.to_string());
    Value::Arr(all.iter().map(|e| {
        let coin = |t: &str| ("token".to_string(), if t.is_empty() { Value::Null } else { s(t) });
        let holds = e.holds.iter().map(|(t, a)| Value::Obj(vec![("amount".to_string(), s(a)), coin(t)])).collect();
        let unread = e.unread.iter().map(|(what, why)| {
            let mut m = match what {
                crate::moves::What::Record => Vec::new(),
                crate::moves::What::Balance(t) => vec![coin(t)],
            };
            m.extend([("what".to_string(), s(if m.is_empty() { KEPT_RECORD } else { KEPT_BALANCE })), ("why".to_string(), s(why))]);
            Value::Obj(m)
        }).collect();
        let entered = if e.unread_record() { Value::Null } else { Value::Bool(e.entered) };
        Value::Obj(vec![("entered".to_string(), entered), ("holds".to_string(), Value::Arr(holds)), ("key".to_string(), s(&e.key)), ("unread".to_string(), Value::Arr(unread))])
    }).collect())
}

fn earlier_of(v: &Value) -> Option<crate::moves::Earlier> {
    let text = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).map(str::to_string);
    let holds = v.get("holds")?.as_arr()?.iter().filter_map(|h| Some((text(h, "token").unwrap_or_default(), text(h, "amount")?))).collect();
    let kept = |x: &Value| Some((if text(x, "what")? == KEPT_RECORD { crate::moves::What::Record } else { crate::moves::What::Balance(text(x, "token").unwrap_or_default()) }, text(x, "why")?));
    let unread = v.get("unread").and_then(Value::as_arr).map(|a| a.iter().filter_map(kept).collect()).unwrap_or_default();
    Some(crate::moves::Earlier { key: text(v, "key")?, entered: v.get("entered") == Some(&Value::Bool(true)), holds, unread })
}

pub fn not_carried_face(left: &[String]) -> Value {
    Value::Arr(left.iter().map(|x| Value::Str(x.clone())).collect())
}

pub fn quotes_left_face(left: &[crate::amanah::LeftQuote]) -> Value {
    Value::Arr(left.iter().map(left_quote_face).collect())
}

pub fn plan_of(v: &Value) -> Option<Plan> {
    let arr = |k: &str| match v.get(k) {
        Some(Value::Arr(a)) => a.clone(),
        _ => Vec::new(),
    };
    let text = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).map(str::to_string);
    let pre = arr("pre").iter().filter_map(|x| Some((Pre::of_word(&text(x, "check")?)?, if x.get("ok") == Some(&Value::Bool(true)) { Ok(()) } else { Err(text(x, "why").unwrap_or_default()) }))).collect();
    let fees = arr("fees")
        .iter()
        .filter_map(|x| {
            Some(Fee {
                chain: int_of(x, "chain")?,
                leg: Leg::of_word(&text(x, "step")?)?,
                count: int_of(x, "count")? as usize,
                wei: match text(x, "wei") {
                    Some(w) => w.parse::<u128>().map_err(|_| w),
                    None => Err(text(x, "why").unwrap_or_default()),
                },
            })
        })
        .collect();
    let left = arr("notCarried").iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
    let quotes_left = arr(QUOTES_NOT_CARRIED).iter().filter_map(|x| Some(crate::amanah::LeftQuote { chain: int_of(x, "chain")?, key: text(x, "key")?, token: text(x, "token")? })).collect();
    let earlier = arr(EARLIER_KEYS).iter().filter_map(earlier_of).collect();
    v.get("pre")?;
    let nodes = int_of(v, "nodes").unwrap_or(0) as usize;
    let gas = text(v, "gas").and_then(|g| g.parse::<u128>().ok());
    let given = v.get(GIVEN).map(Given::of_face).unwrap_or_default();
    Some(Plan { pre, nodes, gas, fees, left, quotes_left, earlier, given, fresh: fresh_of(v.get(FRESH_TOKENS)), refused: text(v, GIVEN_REFUSED) })
}

pub fn carried_chain(chains: &[Chain], chain: u64) -> Option<&Chain> {
    chains.iter().find(|c| c.chain_id == chain)
}

pub fn half_added(s: &crate::settings::Settings) -> Option<&Chain> {
    s.chains.iter().find(|c| c.standing == Standing::Watch)
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum GivenUse {
    Listed,
    Finish(Given),
    Run { given: Given, check: bool },
}

fn given_use(held: bool, done: bool, asked: Option<&Given>, kept: Given) -> GivenUse {
    match (held, done, asked) {
        (true, true, Some(g)) if !g.is_empty() && !g.same_as(&kept) => GivenUse::Listed,
        (true, true, _) if kept.is_empty() => GivenUse::Listed,
        (true, true, _) => GivenUse::Finish(kept),
        (true, false, None) => GivenUse::Run { given: kept, check: false },
        (held, _, Some(g)) => GivenUse::Run { given: g.clone(), check: held },
        (false, _, None) => GivenUse::Run { given: Given::default(), check: false },
    }
}

pub fn carry_job(seat: &Seat, signer: &crate::account::Signer, record: &Chain, now: u64, asked: Option<&Given>, find: bool, tell: &dyn Fn(&[(Leg, LegState)])) -> (bool, String, Value) {
    let used = std::cell::RefCell::new(Given::default());
    let missed = std::cell::RefCell::new(Vec::new());
    let found = std::cell::Cell::new(None::<u64>);
    let face = |legs: &[(Leg, LegState)], plan: Option<&Plan>| {
        let mut m = vec![("chain".to_string(), Value::Int(record.chain_id)), ("steps".to_string(), legs_face(legs)), ("done".to_string(), Value::Bool(!legs.is_empty() && legs.iter().all(|(_, s)| s.settled())))];
        if let Some(p) = plan {
            m.push(("plan".to_string(), plan_face(p)));
        }
        if !used.borrow().is_empty() {
            m.push((GIVEN.to_string(), used.borrow().face()));
        }
        if !missed.borrow().is_empty() {
            m.push((START_NOT_FOUND.to_string(), missed_face(&missed.borrow())));
        }
        if let Some(n) = found.get() {
            m.push((FROM_FOUND.to_string(), Value::Int(n)));
        }
        if plan.is_some() || !legs.is_empty() {
            let kept = pending(seat, record.chain_id);
            let c = kept.as_ref().unwrap_or(record);
            let used = c.log_indexes.iter().filter(|u| crate::chainx::log_index_in_use(c, u));
            m.push((galeed_cli::names::K_LOG_INDEXES.to_string(), Value::Arr(used.map(|u| Value::Str(galeed_net::sayable(u))).collect())));
        }
        Value::Obj(m)
    };
    let Some(s) = seat.settings() else { return (false, R_NO_HOME.to_string(), face(&[], None)) };
    if s.test_mode() && crate::deploy::listed(record.chain_id) {
        return (false, R_TEST_MODE.to_string(), face(&[], None));
    }
    let Some(first) = s.chain_id() else { return (false, R_NO_CHAIN.to_string(), face(&[], None)) };
    let held = s.chain(record.chain_id).cloned();
    if record.chain_id == first {
        return (false, R_LISTED.to_string(), face(&[], None));
    }
    if let Some(other) = half_added(&s).filter(|c| c.chain_id != record.chain_id) {
        return (false, crate::lang::with_detail(R_CARRY_OTHER, other.chain_id), face(&[], None));
    }
    let mut record = held.clone().unwrap_or_else(|| record.clone());
    if find && held.is_none() {
        let answering = nodes_answering(&record);
        if answering < 2 && crate::endpoints::record_line(&record).is_some() {
            let p = plan(seat, &record, None, &Given::default());
            return (false, crate::lang::with_detail(R_FEW_NODES, answering.to_string()), face(&[], Some(&p)));
        }
        match crate::own::registry_start(&record) {
            Ok(n) => {
                record.from_block = n;
                found.set(Some(n));
            }
            Err(e) => return (false, registry_unfound(&e, || crate::own::check_contracts(&record, &record.nodes)), face(&[], None)),
        }
    }
    let kept = given_kept(seat, record.chain_id);
    let legs = if held.as_ref().is_some_and(|c| c.standing.anchors()) { legs_now(seat, &record, &kept) } else { Vec::new() };
    let done = !legs.is_empty() && legs.iter().all(|(_, s)| *s == LegState::Done);
    let (given, check) = match given_use(held.is_some(), done, asked, kept) {
        GivenUse::Listed => return (false, R_LISTED.to_string(), face(&legs, None)),
        GivenUse::Finish(kept) => {
            *used.borrow_mut() = kept.clone();
            return match finish_given(seat, record.chain_id, &kept) {
                Ok(()) => (true, String::new(), face(&legs, None)),
                Err(why) => (false, why, face(&legs, None)),
            };
        }
        GivenUse::Run { given, check } => (given, check),
    };
    let covenant = match current_body(seat) {
        Ok(body) => body,
        Err(why) => return (false, why, face(&[], None)),
    };
    let given = match (covenant, crate::endpoints::record_line(&record)) {
        (Some(body), Some(w)) => {
            let (g, m) = found_given(&OnWire(&w), &standard_codes(&body, record.chain_id), record.chain_id, &given);
            let refused = given_unconfirmed(&given, &m);
            *missed.borrow_mut() = m;
            if let Some(why) = refused {
                return (false, why, face(&[], None));
            }
            g
        }
        _ => given,
    };
    *used.borrow_mut() = given.clone();
    if check {
        if !given.is_empty() {
            if let Some(why) = given_refused(seat, &record, &given) {
                return (false, why, face(&[], None));
            }
        }
        if let Err(why) = keep_given(seat, record.chain_id, &given) {
            return (false, why, face(&[], None));
        }
    }
    let mut planned = None;
    if held.is_none() {
        let p = plan(seat, &record, None, &given);
        if let Some((_, Err(why))) = p.pre.iter().find(|(_, r)| r.is_err()) {
            return (false, why.clone(), face(&[], Some(&p)));
        }
        if let Some(why) = &p.refused {
            return (false, why.clone(), face(&[], Some(&p)));
        }
        if let Err(why) = keep_given(seat, record.chain_id, &given) {
            return (false, why, face(&[], Some(&p)));
        }
        planned = Some(p);
    }
    let legs = carry(seat, signer, &record, now, &given, tell);
    match legs.iter().find_map(|(_, s)| match s {
        LegState::Failed(w) | LegState::Unread(w) => Some(w.clone()),
        _ => None,
    }) {
        Some(why) => (false, why, face(&legs, planned.as_ref())),
        None => match finish_given(seat, record.chain_id, &given) {
            Ok(()) => (true, String::new(), face(&legs, planned.as_ref())),
            Err(why) => (false, why, face(&legs, planned.as_ref())),
        },
    }
}

#[cfg(test)]
fn no_table() -> PathBuf {
    std::env::temp_dir().join(format!("gd-align-no-table-{}", std::process::id()))
}

#[cfg(test)]
mod carry_given_tests {
    use super::*;
    use crate::tokens::Reading;

    const SEPOLIA: u64 = galeed_cli::names::SEPOLIA;
    const OP_SEPOLIA: u64 = 11_155_420;

    #[derive(Default)]
    pub(super) struct Chain2 {
        pub(super) codes: Vec<(String, Result<Option<String>, String>)>,
        pub(super) types: Vec<(String, String)>,
        pub(super) tokens: Vec<(String, Reading)>,
        pub(super) firsts: Vec<(String, Result<u64, galeed_venue::deployment::NoFirst>)>,
    }

    impl Reads for Chain2 {
        fn code_hash(&self, at: &str) -> Result<Option<String>, String> {
            self.codes.iter().find(|(a, _)| a.eq_ignore_ascii_case(at)).map_or(Ok(None), |(_, r)| r.clone())
        }
        fn first_code(&self, at: &str) -> Result<u64, galeed_venue::deployment::NoFirst> {
            self.firsts.iter().find(|(a, _)| a.eq_ignore_ascii_case(at)).map_or(Err(galeed_venue::deployment::NoFirst::Head), |(_, r)| r.clone())
        }
        fn quote_type(&self, at: &str) -> Option<String> {
            self.types.iter().find(|(a, _)| a.eq_ignore_ascii_case(at)).map(|(_, t)| t.clone())
        }
        fn token(&self, at: &str) -> Reading {
            self.tokens.iter().find(|(a, _)| a.eq_ignore_ascii_case(at)).map_or(Reading::NoCode, |(_, r)| *r)
        }
    }

    fn room(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gd-carry-given-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    pub(super) fn eravon() -> (&'static crate::amanah::kinds::Preset, String) {
        let p = crate::amanah::kinds::presets().iter().find(|p| p.on(SEPOLIA).is_some() && p.on(11155420).is_none()).expect("a shipped preset with no row for OP Sepolia");
        (p, p.on(SEPOLIA).expect("Sepolia").0.to_string())
    }

    pub(super) fn usdc_sepolia() -> String {
        crate::tokens::factory_here(SEPOLIA).find(|(l, ..)| *l == "USDC").map(|(_, a, _)| a.to_ascii_lowercase()).unwrap()
    }

    fn quote_bytes(type_string: &str, token: &str) -> Value {
        let mut q = crate::amanah::Quote::blank("", type_string);
        q.set(&[galeed_venue::quote::field::TOKEN], token);
        Value::Str(galeed::hexform::encode(&q.encode().unwrap()))
    }

    fn standard_body(code: &str) -> Value {
        let (p, _) = eravon();
        let item = Value::Obj(vec![("acceptance".into(), Value::Obj(vec![])), ("chainId".into(), Value::Int(SEPOLIA)), ("codeHash".into(), Value::Str(code.into())), ("fromBlock".into(), Value::Int(12010682))]);
        Value::Obj(vec![
            ("quotes".into(), Value::Obj(vec![(format!("{SEPOLIA}:{code}:{}", usdc_sepolia()), quote_bytes(&p.quote_type, &usdc_sepolia()))])),
            (crate::amanah::member::STANDARDS.into(), Value::Arr(vec![item])),
            ("version".into(), Value::Int(3)),
        ])
    }

    pub(super) fn quote_keys(b: &Value) -> Vec<String> {
        match b.get("quotes") {
            Some(Value::Obj(q)) => q.iter().map(|(k, _)| k.clone()).collect(),
            _ => Vec::new(),
        }
    }

    pub(super) fn items(b: &Value, key: &str) -> Vec<Value> {
        match b.get(key) {
            Some(Value::Arr(a)) => a.clone(),
            _ => Vec::new(),
        }
    }

    pub(super) fn laid(p: &crate::amanah::kinds::Preset) -> Vec<(String, Result<Option<String>, String>)> {
        let own = |b: &str| Ok(Some(format!("0x{}", b.repeat(32))));
        vec![(p.panels.first().map_or(&p.panel, |(_, a)| a).clone(), own("91")), (p.logic.clone(), own("e9"))]
    }

    fn from_block(code: &str, n: u64) -> Given {
        Given { from_blocks: vec![(code.to_ascii_uppercase().replacen("0X", "0x", 1), FromBlock::of(n).unwrap())], ..Given::default() }
    }

    #[test]
    fn a_table_standard_off_its_table_chains_is_found_and_what_is_not_found_is_named_once() {
        use galeed_venue::deployment::NoFirst;
        let (p, code) = eravon();
        let at = p.logic.clone();
        let off = 424_242u64;
        assert_eq!(standard_found(&Chain2::default(), &code, SEPOLIA), None, "the table has it on that chain");
        assert_eq!(standard_found(&Chain2::default(), "0x1234", off), None, "a code off the table is asked");
        let found = Chain2 { firsts: vec![(at.clone(), Ok(77))], ..Chain2::default() };
        let (g, missed) = found_given(&found, &[code.clone(), code.clone()], off, &Given::default());
        assert_eq!((g.from_block(&code), missed.len()), (Some(77), 0));
        let there = Chain2 { codes: laid(p), firsts: vec![(at.clone(), Ok(77))], ..Chain2::default() };
        let (g, missed) = found_given(&there, &[code.clone()], off, &from_block(&code, 5));
        assert_eq!((g.from_block(&code), g.from_blocks.len(), missed.len()), (Some(5), 1, 0), "a given block comes before a found one");
        let (g, missed) = found_given(&Chain2::default(), &[code.clone()], SEPOLIA, &from_block(&code, 5));
        assert_eq!((g.from_block(&code), missed.len()), (Some(5), 0), "the table says it is on that chain: nothing asked");
        let unfound = Chain2 { firsts: vec![(at, Err(NoFirst::Disagree(9)))], ..Chain2::default() };
        let (g, missed) = found_given(&unfound, &[code.clone(), code.clone()], off, &Given::default());
        assert_eq!((g.from_block(&code), missed.clone()), (None, vec![(code.clone(), NoFirst::Disagree(9))]));
        let face = missed_face(&missed);
        assert_eq!(face.as_arr().map(|a| a.len()), Some(1));
        assert_eq!(face.as_arr().unwrap()[0].get("why").and_then(Value::as_str), Some("disagree:9"));
    }

    #[test]
    fn the_standards_to_find_are_those_on_other_chains_and_not_yet_on_the_target() {
        let (_, code) = eravon();
        let body = standard_body(&code);
        assert_eq!(standard_codes(&body, 424_242), vec![code.to_ascii_lowercase()]);
        assert!(standard_codes(&body, SEPOLIA).is_empty(), "already there");
        assert!(standard_codes(&Value::Obj(vec![]), 424_242).is_empty());
    }

    #[test]
    fn a_first_block_is_one_to_the_largest_json_integer() {
        assert_eq!(FromBlock::of(0), None);
        assert_eq!(FromBlock::of(1).map(FromBlock::get), Some(1));
        assert_eq!(FromBlock::of(galeed::json::INT_MAX).map(FromBlock::get), Some(galeed::json::INT_MAX));
        assert_eq!(FromBlock::of(galeed::json::INT_MAX + 1), None);
        assert_eq!(FromBlock::of(u64::MAX), None);
    }

    #[test]
    fn a_standard_venue_on_a_chain_outside_the_table_goes_with_the_first_block_given_and_its_quote_with_the_token_registered_here() {
        let d = room("standard");
        let (_, code) = eravon();
        let mine = "0x5fd84259d66cd46123540766be93dfe6d43130d7";
        crate::tokens::add_manual(&d, OP_SEPOLIA, mine, "USDC", "6").unwrap();
        let body = standard_body(&code);
        let bare = carry_venues(&d, &Chain2::default(), &body, OP_SEPOLIA, &Given::default()).unwrap();
        assert_eq!((bare.left.clone(), bare.quotes_left.clone(), items(&bare.body, crate::amanah::member::STANDARDS).len()), (vec![code.clone()], Vec::new(), 1), "nothing given: the venue is named not carried, its quote goes with it unnamed");
        let moved = carry_venues(&d, &Chain2::default(), &body, OP_SEPOLIA, &from_block(&code, 777)).unwrap();
        assert!(moved.left.is_empty() && moved.quotes_left.is_empty() && moved.fresh.is_empty(), "{:?} {:?} {:?}", moved.left, moved.quotes_left, moved.fresh);
        let st = items(&moved.body, crate::amanah::member::STANDARDS);
        assert_eq!((st[1].get("chainId"), st[1].get("fromBlock"), st[1].get("codeHash").and_then(Value::as_str)), (Some(&Value::Int(OP_SEPOLIA)), Some(&Value::Int(777)), Some(code.as_str())), "the same code, the block given");
        assert!(quote_keys(&moved.body).contains(&format!("{OP_SEPOLIA}:{code}:{mine}")), "the quote takes the token registered here under the same name and decimals: {:?}", quote_keys(&moved.body));
        assert_eq!(moved.body.get("version"), Some(&Value::Int(4)));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_standard_is_known_by_its_code_so_it_goes_once_from_two_chains_and_another_already_there_does_not_hold_it_back() {
        let d = room("standard-twice");
        let (_, code) = eravon();
        let other = format!("0x{}", "cd".repeat(32));
        let standard = |chain: u64, code: &str| Value::Obj(vec![("acceptance".into(), Value::Obj(vec![])), ("chainId".into(), Value::Int(chain)), ("codeHash".into(), Value::Str(code.into())), ("fromBlock".into(), Value::Int(5))]);
        let body = |list: Vec<Value>| Value::Obj(vec![(crate::amanah::member::STANDARDS.into(), Value::Arr(list)), ("version".into(), Value::Int(3))]);
        let on = |b: &Value, chain: u64| items(b, crate::amanah::member::STANDARDS).iter().filter(|i| int_of(i, "chainId") == Some(chain)).filter_map(|i| i.get("codeHash").and_then(Value::as_str).map(str::to_string)).collect::<Vec<_>>();
        let given = Given { from_blocks: vec![(code.clone(), FromBlock::of(9).unwrap()), (other.clone(), FromBlock::of(9).unwrap())], ..Given::default() };
        let twice = carry_venues(&d, &Chain2::default(), &body(vec![standard(SEPOLIA, &code), standard(1, &code)]), OP_SEPOLIA, &given).unwrap();
        assert_eq!(on(&twice.body, OP_SEPOLIA), vec![code.clone()], "one standard on two chains lands once");
        let beside = carry_venues(&d, &Chain2::default(), &body(vec![standard(OP_SEPOLIA, &other), standard(SEPOLIA, &code), standard(SEPOLIA, &other)]), OP_SEPOLIA, &given).unwrap();
        assert_eq!(on(&beside.body, OP_SEPOLIA), vec![other.clone(), code.clone()], "a different standard already there neither holds this one back nor comes again");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_registry_with_no_code_where_its_start_block_is_looked_for_is_refused_as_the_contract_check_refuses_it() {
        use crate::chainx::Checked;
        use crate::own::Contract;
        use galeed_venue::deployment::NoFirst;
        let none: crate::own::Verdicts = Contract::ALL.iter().map(|k| (*k, crate::own::Check::Read(if *k == Contract::Registry { Checked::NoContract } else { Checked::Pass(2) }))).collect();
        let passed: crate::own::Verdicts = Contract::ALL.iter().map(|k| (*k, crate::own::Check::Read(Checked::Pass(2)))).collect();
        for e in [NoFirst::NoCode, NoFirst::OtherCode] {
            assert_eq!(registry_unfound(&e, || none.clone()), contracts_refused(&none).expect("refused"), "victim: a judge adding a chain on the command line with a registry address that has no contract there, told to look at the network: {e:?}");
            let why = registry_unfound(&e, || passed.clone());
            assert_eq!(why.split_once(crate::lang::DETAIL_JOIN).map(|(t, _)| t), Some(R_CONTRACTS), "{e:?} {why}");
        }
        for e in [NoFirst::Head, NoFirst::OneNode, NoFirst::Disagree(9), NoFirst::NoHistory(9)] {
            assert_eq!(registry_unfound(&e, || unreachable!("no contract check for a chain that cannot be read")), crate::lang::with_detail(R_START_UNFOUND, e.code()));
        }
    }

    #[test]
    fn a_venue_whose_code_is_not_on_the_chosen_chain_is_absent_there_and_only_a_chain_that_cannot_be_read_says_its_start_is_unfound() {
        use galeed_venue::deployment::NoFirst;
        let d = room("start-why");
        let (p, code) = eravon();
        let at = p.logic.clone();
        let off = 424_242u64;
        let usdc = usdc_sepolia();
        let mut q = crate::amanah::Quote::blank(&crate::amanah::quote_key(SEPOLIA, &code, Some(&usdc)), &p.quote_type);
        q.set(&[galeed_venue::quote::field::TOKEN], &usdc);
        let me = "0x00000000000000000000000000000000000000d1";
        let item = crate::amanah::Item { chain_id: SEPOLIA, code_hash: code.clone(), from_block: 12010682, standard: true, ..Default::default() };
        crate::amanah::Draft { text_md: "terms".into(), items: vec![item], quotes: vec![q], ..Default::default() }.write(&d, me).expect("the draft");
        let before = crate::amanah::Draft::read(&d, me).expect("read");
        let venue = format!("{SEPOLIA}:{code}");
        for (e, absent) in [(NoFirst::NoCode, true), (NoFirst::OtherCode, true), (NoFirst::Head, false), (NoFirst::OneNode, false), (NoFirst::Disagree(9), false), (NoFirst::NoHistory(9), false)] {
            assert_eq!(e.absent(), absent);
            let reads = Chain2 { firsts: vec![(at.clone(), Err(e.clone()))], ..Chain2::default() };
            let why = carry_in_draft(&d, me, &reads, &venue, off, &Given::default()).err().unwrap_or_default();
            let (token, detail) = why.split_once(crate::lang::DETAIL_JOIN).unwrap_or((why.as_str(), ""));
            if absent {
                assert_eq!(token, crate::panel::R_NO_TARGET, "victim: a judge putting a venue on a chain where its code is not deployed, told to look at the network: {e:?} {why}");
            } else {
                assert_eq!((token, detail), (R_START_UNFOUND, e.code().as_str()), "a chain that cannot be read says the start block is unfound and why: {e:?}");
            }
            assert_eq!(crate::amanah::Draft::read(&d, me).expect("read"), before, "the draft is left as it was: {e:?}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_start_block_given_for_a_chain_without_the_contract_puts_nothing_in_the_draft() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x48; 16], "judge");
        let (p, code) = eravon();
        let (at, book) = (p.logic.clone(), p.panels.first().expect("a panel").1.clone());
        let item = |code: &str| crate::amanah::Item { chain_id: SEPOLIA, code_hash: code.to_string(), from_block: 12010682, standard: true, ..Default::default() };
        let other = format!("0x{}", "ab".repeat(32));
        crate::amanah::Draft { text_md: "terms".into(), items: vec![item(&code), item(&other)], ..Default::default() }.write(&d, &me).expect("the draft");
        let was = crate::amanah::Draft::read(&d, &me);
        for (form, asked, codes, why) in [
            ("nothing of it there", &code, Vec::new(), "align.standard-absent"),
            ("only the panel book it shares with the other contract of its name", &code, vec![(book, Ok(Some(other.clone())))], "align.standard-absent"),
            ("the nodes do not answer", &code, vec![(at.clone(), Err("chain-unread".to_string()))], "align.standard-unread"),
            ("a code the table does not know", &other, vec![(at.clone(), Ok(Some(other.clone())))], "align.standard-unread"),
        ] {
            let reads = Chain2 { codes, ..Chain2::default() };
            let got = carry_in_draft(&d, &me, &reads, &format!("{SEPOLIA}:{asked}"), OP_SEPOLIA, &from_block(asked, 9)).map(|m| m.venue);
            assert_eq!(got, Err(crate::lang::with_detail(why, asked)), "{form} · victim: a judge whose covenant names a venue on a chain where it does not exist");
            assert_eq!(crate::amanah::Draft::read(&d, &me), was, "{form}: the draft is as it was");
        }
        let reads = Chain2 { codes: laid(p), ..Chain2::default() };
        assert_eq!(carry_in_draft(&d, &me, &reads, &format!("{SEPOLIA}:{code}"), OP_SEPOLIA, &from_block(&code, 9)).map(|m| m.wrote), Ok(1), "there: written");
    }

    #[test]
    fn a_guild_puts_the_venue_on_the_chain_in_its_covenant_draft_where_the_window_does() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x47; 16], galeed::literals::SEAT_GUILD);
        let (p, code) = eravon();
        let usdc = usdc_sepolia();
        let new = "0x00000000000000000000000000000000000000c1";
        let mut q = crate::amanah::Quote::blank(&crate::amanah::quote_key(SEPOLIA, &code, Some(&usdc)), &p.quote_type);
        q.set(&[galeed_venue::quote::field::TOKEN], &usdc);
        let item = crate::amanah::Item { chain_id: SEPOLIA, code_hash: code.clone(), from_block: 12010682, standard: true, ..Default::default() };
        let mut roster = crate::roster::Draft { terms_draft: crate::amanah::Draft { items: vec![item], quotes: vec![q], ..Default::default() }, ..Default::default() };
        roster.write(&d, &me).expect("the guild's covenant draft");
        let reads = Chain2 { codes: laid(p), tokens: vec![(new.to_string(), Reading::Decimals(6, true))], ..Chain2::default() };
        let given = Given { tokens: vec![(usdc.clone(), new.to_string())], ..from_block(&code, 9) };
        let m = carry_in_draft(&d, &me, &reads, &format!("{SEPOLIA}:{code}"), OP_SEPOLIA, &given).expect("carried in the covenant draft");
        let kept = crate::roster::Draft::read(&d, &me).expect("read").terms_draft;
        assert_eq!((kept.items.iter().filter(|it| it.chain_id == OP_SEPOLIA).count(), kept.quotes.len()), (1, 2), "the venue and its quote on the chosen chain");
        assert_eq!(kept, m.draft);
        assert!(crate::amanah::Draft::read(&d, &me).is_none_or(|j| j.items.is_empty()), "no judge's draft written beside it");
        assert!(crate::tokens::list(&d, OP_SEPOLIA).iter().any(|r| r.address == new), "the token given is registered");
    }

    #[test]
    fn the_draft_takes_on_the_added_chain_what_the_version_takes_so_the_next_version_keeps_it() {
        let d = room("follows");
        let (p, code) = eravon();
        let usdc = usdc_sepolia();
        let new = "0x00000000000000000000000000000000000000c1";
        let other = format!("0x{}", "cd".repeat(32));
        let mut q = crate::amanah::Quote::blank(&crate::amanah::quote_key(SEPOLIA, &code, Some(&usdc)), &p.quote_type);
        q.set(&[galeed_venue::quote::field::TOKEN], &usdc);
        let standard = |chain: u64, code: &str| crate::amanah::Item { chain_id: chain, code_hash: code.to_string(), from_block: 12010682, standard: true, ..Default::default() };
        let seat = Seat::of(&d, "0x00000000000000000000000000000000000000d1", Role::Judge);
        crate::amanah::Draft { text_md: "terms".into(), items: vec![standard(SEPOLIA, &code), standard(1, &code), standard(SEPOLIA, &other)], quotes: vec![q], ..Default::default() }.write(&d, &seat.account).expect("the draft");
        let reads = Chain2 { tokens: vec![(new.to_string(), Reading::Decimals(6, true))], ..Chain2::default() };
        let given = Given { tokens: vec![(usdc.clone(), new.to_string())], ..from_block(&code, 9) };
        draft_follows(&seat, &reads, OP_SEPOLIA, &given).expect("followed");
        let after = crate::amanah::Draft::read(&d, &seat.account).expect("read");
        let on: Vec<&str> = after.items.iter().filter(|it| it.chain_id == OP_SEPOLIA).map(|it| it.code_hash.as_str()).collect();
        assert_eq!(on, vec![code.as_str()], "the venue given for once, the one nothing was given for left off as the version leaves it");
        assert!(after.quotes.iter().any(|q| q.key == format!("{OP_SEPOLIA}:{code}:{new}")), "with its quote");
        draft_follows(&seat, &reads, OP_SEPOLIA, &given).expect("again");
        assert_eq!(crate::amanah::Draft::read(&d, &seat.account).expect("read"), after, "once there, nothing more");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_draft_venue_goes_on_the_chosen_chain_as_adding_that_chain_carries_it_and_one_already_there_is_refused() {
        let d = room("draft");
        let (p, code) = eravon();
        let usdc = usdc_sepolia();
        let new = "0x00000000000000000000000000000000000000c1";
        let mut q = crate::amanah::Quote::blank(&crate::amanah::quote_key(SEPOLIA, &code, Some(&usdc)), &p.quote_type);
        q.set(&[galeed_venue::quote::field::TOKEN], &usdc);
        let item = crate::amanah::Item { chain_id: SEPOLIA, code_hash: code.clone(), from_block: 12010682, standard: true, ..Default::default() };
        let draft = crate::amanah::Draft { items: vec![item], quotes: vec![q], ..Default::default() };
        let reads = Chain2 { tokens: vec![(new.to_string(), Reading::Decimals(6, true))], ..Chain2::default() };
        let given = Given { tokens: vec![(usdc.clone(), new.to_string())], ..from_block(&code, 9) };
        let venue = format!("{SEPOLIA}:{code}");
        assert_eq!(carry_draft(&d, &reads, &draft, &venue, OP_SEPOLIA, &Given::default()).err(), Some(crate::lang::with_detail(crate::panel::R_NO_TARGET, &venue)), "nothing given for a chain outside the table: refused by name, nothing written");
        let m = carry_draft(&d, &reads, &draft, &venue, OP_SEPOLIA, &given).expect("carried");
        let added = carry_venues(&d, &reads, &standard_body(&code), OP_SEPOLIA, &given).expect("the same input through the add");
        assert_eq!((m.moved.left.clone(), m.moved.quotes_left.clone(), m.moved.fresh.clone()), (added.left, added.quotes_left, added.fresh), "the same solve, the same answer");
        assert_eq!((m.venue.as_str(), m.wrote, m.draft.items.len()), (format!("{OP_SEPOLIA}:{code}").as_str(), 2, 2));
        let on = m.draft.items.iter().find(|it| it.chain_id == OP_SEPOLIA).expect("recorded on the chosen chain");
        assert_eq!((on.code_hash.as_str(), on.from_block), (code.as_str(), 9));
        assert!(m.draft.quotes.iter().any(|q| q.key == format!("{OP_SEPOLIA}:{code}:{new}")), "its quote with the given token");
        assert!(crate::tokens::list(&d, OP_SEPOLIA).is_empty(), "the solve registers nothing itself");
        assert_eq!(carry_draft(&d, &reads, &m.draft, &venue, OP_SEPOLIA, &given).err(), Some(crate::amanah::R_VENUE_EXISTS.to_string()), "already on the chosen chain");
        assert_eq!(carry_draft(&d, &reads, &m.draft, &code, OP_SEPOLIA, &given).err(), Some(crate::amanah::R_VENUE_EXISTS.to_string()), "named without its chain: judged on the chosen chain");
        assert_eq!(carry_draft(&d, &reads, &m.draft, &format!("{OP_SEPOLIA}:{code}"), OP_SEPOLIA, &given).err(), Some(crate::amanah::R_VENUE_EXISTS.to_string()), "named on the chosen chain itself: already there");
        let absent = format!("{SEPOLIA}:0x{}", "ab".repeat(32));
        assert_eq!(carry_draft(&d, &reads, &draft, &absent, OP_SEPOLIA, &given).err(), Some(crate::lang::with_detail(galeed_cli::names::R_NOT_DECLARED, &absent)), "a venue the draft does not hold");
        let face = draft_moved_face(&m, OP_SEPOLIA, &given);
        assert_eq!(face.iter().map(|(k, _)| *k).collect::<Vec<_>>(), vec!["venue", "chain", "wrote", "notCarried", QUOTES_NOT_CARRIED, GIVEN, FRESH_TOKENS]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_token_given_for_the_new_chain_is_checked_on_it_and_listed_to_register_only_once_the_whole_is_done() {
        let d = room("token");
        let (_, code) = eravon();
        let body = standard_body(&code);
        let new = "0x00000000000000000000000000000000000000c1";
        let given = Given { tokens: vec![(usdc_sepolia().to_ascii_uppercase().replacen("0X", "0x", 1), new.to_ascii_uppercase().replacen("0X", "0x", 1))], ..from_block(&code, 9) };
        let reads = |r: Reading| Chain2 { tokens: vec![(new.to_string(), r)], ..Chain2::default() };
        let unpriced = carry_venues(&d, &reads(Reading::Decimals(6, true)), &body, OP_SEPOLIA, &from_block(&code, 9)).unwrap();
        assert_eq!(unpriced.quotes_left.iter().map(|l| l.token.as_str()).collect::<Vec<_>>(), vec![usdc_sepolia().as_str()], "no token here and none given: the quote is named not carried");
        let moved = carry_venues(&d, &reads(Reading::Decimals(6, true)), &body, OP_SEPOLIA, &given).unwrap();
        assert!(quote_keys(&moved.body).contains(&format!("{OP_SEPOLIA}:{code}:{new}")) && moved.quotes_left.is_empty(), "{:?}", quote_keys(&moved.body));
        let row = galeed_store::global::TokenRow { chain: OP_SEPOLIA, address: new.into(), label: "USDC".into(), decimals: Some(6), decimals_source: galeed_store::global::DECIMALS_CHAIN.into(), single_source: true };
        assert_eq!(moved.fresh, vec![row], "checked here and not in the table yet: listed to register");
        assert!(crate::tokens::list(&d, OP_SEPOLIA).is_empty(), "the solve itself registers nothing");
        crate::tokens::register(&d, &moved.fresh).unwrap();
        let again = carry_venues(&d, &Chain2::default(), &body, OP_SEPOLIA, &from_block(&code, 9)).unwrap();
        assert!(quote_keys(&again.body).contains(&format!("{OP_SEPOLIA}:{code}:{new}")) && again.fresh.is_empty(), "registered: found by itself next time");
        let d2 = room("token-refused");
        for (r, why) in [
            (Reading::NoCode, crate::tokens::R_NO_CODE.to_string()),
            (Reading::Decimals(18, false), crate::lang::with_detail(crate::tokens::R_DECIMALS_MISMATCH, 18)),
            (Reading::NoDecimals, galeed_cli::names::R_TOKEN_DECIMALS_UNREAD.to_string()),
            (Reading::Unreachable, galeed_cli::names::R_TOKEN_DECIMALS_UNREAD.to_string()),
        ] {
            assert_eq!(carry_venues(&d2, &reads(r), &body, OP_SEPOLIA, &given).err(), Some(why), "{r:?}: the whole answer is a refusal");
        }
        let badform = Given { tokens: vec![(usdc_sepolia(), "0x12".into())], ..from_block(&code, 9) };
        assert_eq!(carry_venues(&d2, &Chain2::default(), &body, OP_SEPOLIA, &badform).err(), Some(crate::tokens::R_BAD_ADDRESS.to_string()));
        let no_venue = Given { tokens: given.tokens.clone(), ..Given::default() };
        let left = carry_venues(&d2, &reads(Reading::NoCode), &body, OP_SEPOLIA, &no_venue).unwrap();
        assert!(left.left == vec![code.clone()] && left.fresh.is_empty(), "the venue not carried: its token is not asked about");
        for x in [d, d2] {
            let _ = std::fs::remove_dir_all(x);
        }
    }

    #[test]
    fn an_address_venue_goes_to_the_new_address_given_only_when_the_same_code_is_read_there() {
        let d = room("address");
        let (p, _) = eravon();
        let (a, b) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000b2");
        let h = format!("0x{}", "5e".repeat(32));
        let mine = "0x5fd84259d66cd46123540766be93dfe6d43130d7";
        crate::tokens::add_manual(&d, OP_SEPOLIA, mine, "USDC", "6").unwrap();
        let item = |chain: u64, at: &str| Value::Obj(vec![("chainId".into(), Value::Int(chain)), ("codeHash".into(), Value::Str(h.clone())), ("contract".into(), Value::Str(at.into()))]);
        let body = |more: Vec<Value>| {
            Value::Obj(vec![
                ("quotes".into(), Value::Obj(vec![(format!("{SEPOLIA}:{a}:{}", usdc_sepolia()), quote_bytes(&p.quote_type, &usdc_sepolia()))])),
                (crate::amanah::member::VENUES.into(), Value::Arr([vec![item(SEPOLIA, a)], more].concat())),
                ("version".into(), Value::Int(1)),
            ])
        };
        let at_b = |code: Result<Option<String>, String>| Chain2 { codes: vec![(b.to_string(), code)], types: vec![(b.to_string(), p.quote_type.clone())], ..Chain2::default() };
        let given = Given { venues: vec![(a.to_ascii_uppercase().replacen("0X", "0x", 1), b.to_string())], ..Given::default() };
        assert_eq!(carry_venues(&d, &at_b(Ok(Some(h.clone()))), &body(vec![]), OP_SEPOLIA, &Given::default()).unwrap().left, vec![a.to_string()], "no code at the same address and nothing given: named not carried");
        let moved = carry_venues(&d, &at_b(Ok(Some(h.to_ascii_uppercase().replacen("0X", "0x", 1)))), &body(vec![]), OP_SEPOLIA, &given).unwrap();
        let v = items(&moved.body, crate::amanah::member::VENUES);
        assert_eq!((v.len(), v[1].get("chainId"), v[1].get("contract").and_then(Value::as_str)), (2, Some(&Value::Int(OP_SEPOLIA)), Some(b)), "the entry takes the address given");
        assert!(moved.left.is_empty() && quote_keys(&moved.body).contains(&format!("{OP_SEPOLIA}:{b}:{mine}")), "its quote is keyed by the new address: {:?}", quote_keys(&moved.body));
        assert_eq!(carry_venues(&d, &at_b(Err(crate::publish::CHAIN_UNREAD.to_string())), &body(vec![]), OP_SEPOLIA, &given).err().as_deref(), Some(crate::publish::CHAIN_UNREAD), "victim: told a venue is not on the new chain while its code was not read: the whole step refused, nothing kept");
        for (code, why) in [(Ok(Some(format!("0x{}", "77".repeat(32)))), "another code"), (Ok(None), "no code")] {
            let m = carry_venues(&d, &at_b(code), &body(vec![]), OP_SEPOLIA, &given).unwrap();
            assert_eq!((m.left, items(&m.body, crate::amanah::member::VENUES).len()), (vec![a.to_string()], 1), "{why}: not carried");
        }
        let badform = Given { venues: vec![(a.to_string(), "0xb2".into())], ..Given::default() };
        assert_eq!(carry_venues(&d, &at_b(Ok(Some(h.clone()))), &body(vec![]), OP_SEPOLIA, &badform).unwrap().left, vec![a.to_string()]);
        let already = carry_venues(&d, &at_b(Ok(Some(h.clone()))), &body(vec![item(OP_SEPOLIA, b)]), OP_SEPOLIA, &given).unwrap();
        assert!(already.left.is_empty() && items(&already.body, crate::amanah::member::VENUES).len() == 2, "already there at the address given: neither doubled nor named");
        let same_place = Chain2 { codes: vec![(a.to_string(), Ok(Some(h.clone())))], types: vec![(a.to_string(), p.quote_type.clone())], ..Chain2::default() };
        let auto = carry_venues(&d, &same_place, &body(vec![]), OP_SEPOLIA, &given).unwrap();
        assert_eq!(items(&auto.body, crate::amanah::member::VENUES)[1].get("contract").and_then(Value::as_str), Some(a), "the same code at the same address: carried there, the address given not needed");
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn standard(chain: u64, code: &str, from: u64) -> Value {
        Value::Obj(vec![("acceptance".into(), Value::Obj(vec![])), ("chainId".into(), Value::Int(chain)), ("codeHash".into(), Value::Str(code.into())), ("fromBlock".into(), Value::Int(from))])
    }

    #[test]
    fn a_standard_venue_on_the_first_chain_is_carried_to_the_new_chain_with_that_chains_preset_and_its_quotes_with_the_same_token() {
        let p = crate::amanah::kinds::presets().first().expect("the shipped preset");
        let (code_1, from_1) = p.on(1).expect("mainnet");
        let (code_10, from_10) = p.on(10).expect("OP Mainnet");
        let usdc_1 = crate::tokens::FACTORY.iter().find(|(c, l, ..)| *c == 1 && *l == "USDC").unwrap().2.to_ascii_lowercase();
        let usdc_10 = crate::tokens::FACTORY.iter().find(|(c, l, ..)| *c == 10 && *l == "USDC").unwrap().2.to_ascii_lowercase();
        let bytes_of = |token: &str| {
            let mut q = crate::amanah::Quote::blank("", &p.quote_type);
            q.set(&[galeed_venue::quote::field::TOKEN], token);
            Value::Str(galeed::hexform::encode(&q.encode().unwrap()))
        };
        let body = Value::Obj(vec![
            ("quotes".into(), Value::Obj(vec![(format!("1:{code_1}:{usdc_1}"), bytes_of(&usdc_1)), (format!("1:{code_1}:0x00000000000000000000000000000000000000ee"), bytes_of("0x00000000000000000000000000000000000000ee"))])),
            (crate::amanah::member::STANDARDS.into(), Value::Arr(vec![standard(1, code_1, from_1)])),
            ("version".into(), Value::Int(3)),
        ]);
        let w = crate::endpoints::record_line(&Chain { nodes: vec!["http://127.0.0.1:1/".into()], ..Chain::new(10, Standing::Watch, [0x11; 20], 0) }).unwrap();
        let moved = carry_venues(&no_table(), &OnWire(&w), &body, 10, &Given::default()).unwrap();
        assert!(moved.left.is_empty(), "the preset standard is on OP Mainnet: {:?}", moved.left);
        let Some(Value::Arr(st)) = moved.body.get(crate::amanah::member::STANDARDS) else { panic!("standards") };
        assert_eq!(st.len(), 2, "the first chain's item stays, the new chain's is added");
        assert_eq!(st[1].get("chainId"), Some(&Value::Int(10)));
        assert_eq!(st[1].get("codeHash").and_then(Value::as_str), Some(code_10));
        assert_eq!(st[1].get("fromBlock"), Some(&Value::Int(from_10)));
        let Some(Value::Obj(q)) = moved.body.get("quotes") else { panic!("quotes") };
        assert!(q.iter().any(|(k, _)| *k == format!("10:{code_10}:{usdc_10}")), "the USDC quote is carried with OP Mainnet's USDC: {q:?}");
        assert_eq!(q.len(), 3, "a quote whose token has no row on the new chain is not carried");
        assert_eq!(moved.quotes_left, vec![crate::amanah::LeftQuote { chain: 10, key: format!("1:{code_1}:0x00000000000000000000000000000000000000ee"), token: "0x00000000000000000000000000000000000000ee".into() }], "the one not carried is named: its key, its token, the new chain");
        assert!(unquoted_in(&moved.body, &[10]).is_empty(), "the venue carried with a quote is quoted on the new chain");
        assert_eq!(moved.body.get("version"), Some(&Value::Int(4)), "the carried covenant is the next version");
    }

    #[test]
    fn a_standard_venue_with_no_preset_on_the_new_chain_is_listed_as_not_carried() {
        let body = Value::Obj(vec![(crate::amanah::member::STANDARDS.into(), Value::Arr(vec![standard(1, "0x00000000000000000000000000000000000000000000000000000000000000aa", 5)])), ("version".into(), Value::Int(1))]);
        let w = crate::endpoints::record_line(&Chain { nodes: vec!["http://127.0.0.1:1/".into()], ..Chain::new(10, Standing::Watch, [0x11; 20], 0) }).unwrap();
        let moved = carry_venues(&no_table(), &OnWire(&w), &body, 10, &Given::default()).unwrap();
        assert_eq!(moved.left, vec!["0x00000000000000000000000000000000000000000000000000000000000000aa".to_string()]);
        assert!(!carries_to(Role::Judge, &moved.body, 10));
    }

    #[test]
    fn a_venue_listed_on_a_chain_with_no_quote_there_is_named_and_one_quote_there_clears_it() {
        let v = "0x00000000000000000000000000000000000000d1";
        let item = |c: u64| Value::Obj(vec![("chainId".into(), Value::Int(c)), ("contract".into(), Value::Str(v.into()))]);
        let body = |quotes: Vec<(String, Value)>| Value::Obj(vec![(crate::amanah::member::QUOTES.into(), Value::Obj(quotes)), (crate::amanah::member::VENUES.into(), Value::Arr(vec![item(1), item(424_271)]))]);
        let only_first = body(vec![(format!("1:{v}:0x00000000000000000000000000000000000000ee"), Value::Str("0x01".into()))]);
        assert_eq!(unquoted_in(&only_first, &[1, 424_271]), vec![(424_271, v.to_string())], "挂了场所而这条链上没有报价:具名");
        assert!(unquoted_in(&only_first, &[1]).is_empty(), "只问首链:首链有报价");
        let both = body(vec![(format!("1:{v}:0x00000000000000000000000000000000000000ee"), Value::Str("0x01".into())), (format!("424271:{v}:0x00000000000000000000000000000000000000ff"), Value::Str("0x02".into()))]);
        assert!(unquoted_in(&both, &[1, 424_271]).is_empty(), "那条链上发了任何一条报价即消");
    }

    #[test]
    fn the_alignment_table_reads_back_what_it_wrote_in_its_three_states() {
        let shown = Shown {
            rows: vec![
                Row { chain: 1, thing: Thing::Doc, have: Have::In },
                Row { chain: 10, thing: Thing::Moves, have: Have::Lack(vec!["0xaa".into()]) },
                Row { chain: 10, thing: Thing::Status, have: Have::Unread("align.no-node".into()) },
                Row { chain: 10, thing: Thing::Members, have: Have::Lack(vec!["0xbb".into()]) },
                Row { chain: 10, thing: Thing::Doc, have: Have::Absent },
            ],
            sent: vec![(10, Thing::Moves, Step { ok: false, says: "align.no-gas".into(), entry_id: String::new() })],
            unquoted: vec![(10, "0xdd".into())],
            twins: Vec::new(),
        };
        let back = Shown::of_face(&shown.face()).unwrap();
        assert_eq!(back.rows, shown.rows);
        assert_eq!(back.unquoted, shown.unquoted);
        assert_eq!(back.sent.len(), 1);
        assert!(!back.aligned());
        assert_eq!(back.lacking().len(), 2, "a member listed under an earlier address is named, not sent; a file the chain holds none of is sent");
        assert_eq!(back.named().len(), 1);
        assert_eq!(back.unread().len(), 1);
    }

    #[test]
    fn a_version_sent_where_it_was_missing_is_done_whatever_else_is_missing_there() {
        let row = |chain, have| Row { chain, thing: Thing::Amanah, have };
        let ok = |ok| vec![(10, Thing::Amanah, Step { ok, says: String::new(), entry_id: String::new() })];
        let shown = |rows, sent| Shown { rows, sent, ..Shown::default() };
        let older = shown(vec![row(1, Have::In), row(10, Have::Lack(vec!["0xe1".into()])), row(8453, Have::Unread("net".into()))], ok(true));
        assert_eq!((older.left(Some("0xE2")), older.left(None)), (0, 2), "victim: a judge told the version he sent is still missing, because an older one is");
        assert_eq!(shown(vec![row(10, Have::Lack(vec!["0xe2".into()]))], ok(false)).left(Some("0xe2")), 1, "not there: said");
        assert_eq!(shown(vec![row(10, Have::Unread("net".into()))], Vec::new()).left(Some("0xe2")), 1, "nothing went and the network did not read: not said to be done");
    }

    #[test]
    fn the_confirm_cards_fees_and_the_steps_read_back_and_a_fee_not_read_is_counted_apart() {
        let p = Plan {
            pre: vec![(Pre::Gas, Err(R_NO_GAS.into())), (Pre::Nodes, Ok(()))],
            nodes: 2,
            gas: Some(0),
            fees: vec![Fee { chain: 10, leg: Leg::Moves, count: 2, wei: Ok(40) }, Fee { chain: 1, leg: Leg::Doc, count: 1, wei: Err("cases.chain-unread".into()) }],
            left: vec!["0xcc".into()],
            quotes_left: vec![crate::amanah::LeftQuote { chain: 10, key: "1:0xcc:0xee".into(), token: "0xee".into() }],
            earlier: vec![crate::moves::Earlier { key: "0xa0".into(), entered: true, holds: vec![(String::new(), "7".into()), ("0xee".into(), "9".into())], unread: vec![(crate::moves::What::Balance("0xef".into()), "cases.chain-unread".into())] }, crate::moves::Earlier { key: "0xa1".into(), unread: vec![(crate::moves::What::Record, "cases.chain-unread".into()), (crate::moves::What::Balance(String::new()), "cases.chain-unread".into())], ..Default::default() }],
            given: Given { from_blocks: vec![("0xc0de".into(), FromBlock::of(7).unwrap())], venues: vec![("0xaa".into(), "0xab".into())], tokens: vec![("0xee".into(), "0xef".into())] },
            fresh: vec![galeed_store::global::TokenRow { chain: 10, address: "0xef".into(), label: "USDC".into(), decimals: Some(6), decimals_source: galeed_store::global::DECIMALS_CHAIN.into(), single_source: false }],
            refused: Some(crate::tokens::R_NO_CODE.into()),
        };
        let face = plan_face(&p);
        assert_eq!(face.get(GIVEN).and_then(|g| g.get(G_TOKENS)).map(|t| matches!(t, Value::Arr(a) if a.len() == 1)), Some(true), "所用的对应项在答里:{face:?}");
        assert_eq!(face.get(QUOTES_NOT_CARRIED).and_then(|q| if let Value::Arr(a) = q { a.first() } else { None }).and_then(|x| x.get("then")).and_then(Value::as_str), Some("token-add --chain 10; amanah-publish --draft"), "去处点名两枚动词");
        let back = plan_of(&face).unwrap();
        assert_eq!(back, p);
        assert_eq!(back.total(), (3, 40, 1));
        assert!(!back.ready());
        let legs = vec![(Leg::Moves, LegState::Done), (Leg::Amanah, LegState::Failed("align.no-gas".into())), (Leg::Set, LegState::Todo)];
        assert_eq!(legs_of(&legs_face(&legs)), legs);
        let sent = vec![(Leg::Moves, LegState::Done), (Leg::Amanah, LegState::Unread("chain-unread".into())), (Leg::Set, LegState::Todo)];
        assert_eq!(legs_of(&legs_face(&sent)), sent, "sent and not read back is told from not sent");
        galeed_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let asked = std::cell::Cell::new(0);
        let after = |done_at: usize, unread: Option<&str>| {
            asked.set(0);
            leg_after(|| { asked.set(asked.get() + 1); if asked.get() == done_at { LegState::Done } else { LegState::Todo } }, || unread.map(str::to_string))
        };
        assert_eq!((after(3, Some("chain-unread")), asked.get()), (LegState::Done, 3), "victim: one whose network answered a moment late and who is told the step was not sent");
        assert_eq!((after(99, Some("chain-unread")), asked.get()), (LegState::Unread("chain-unread".into()), READ_AGAIN.len() + 1));
        assert_eq!((after(99, None), asked.get()), (LegState::Failed(R_NOT_SENT.into()), 1), "read, and not there: not waited for");
    }

    #[test]
    fn each_seat_aligns_its_own_closed_set_and_carries_it_in_its_own_order() {
        assert_eq!(Thing::of(Role::Judge), &[Thing::Moves, Thing::Amanah, Thing::Doc, Thing::Status, Thing::Rulings, Thing::Referral]);
        assert_eq!(Thing::of(Role::Guild), &[Thing::Moves, Thing::Card, Thing::Roster, Thing::Covenant, Thing::Status, Thing::Members, Thing::Referral]);
        assert_eq!(Thing::of(Role::Verifier), &[Thing::Moves, Thing::Service]);
        assert_eq!(Leg::of(Role::Judge), &[Leg::Moves, Leg::Amanah, Leg::Set, Leg::Doc, Leg::Status, Leg::Referral], "the judge file is built after the chain is written, so its basis lists every chain");
        assert_eq!(Leg::of(Role::Guild).last(), Some(&Leg::Set));
        assert_eq!(Leg::of(Role::Verifier), &[Leg::Service, Leg::Set]);
        for role in Role::ALL {
            assert!(Leg::of(role).iter().all(|l| l.thing() != Some(Thing::Members)), "a carry writes no succession book: the new chain's book starts from the current key, the old key is not called on");
        }
        for t in Thing::ALL {
            assert_eq!(Thing::of_word(t.word()), Some(t));
        }
    }

    #[test]
    fn the_checks_before_a_carry_are_the_five_and_a_node_count_short_of_two_is_its_own_refusal() {
        assert_eq!(Pre::ALL, [Pre::Contracts, Pre::Nodes, Pre::Queue, Pre::FirstChain, Pre::Gas], "test mode is refused before the checks, it is no row of them");
        let one = Chain { nodes: vec!["http://127.0.0.1:1/".into()], ..Chain::new(10, Standing::Watch, [0x11; 20], 0) };
        assert_eq!(nodes_answering(&one), 0, "a node that does not answer is not counted");
        assert_eq!(crate::lang::Key::of_refusal(R_FEW_NODES), Some(crate::lang::Key::RefusalAlignFewNodes));
        assert_eq!(crate::lang::Key::of_refusal(R_LEFT), Some(crate::lang::Key::RefusalAlignLeft));
    }

    #[test]
    fn a_sheet_opened_again_on_steps_read_from_the_chains_goes_on_while_a_step_is_not_done() {
        let mut c = Carry::new(Chain::new(10, Standing::Watch, [0x11; 20], 0), Role::Judge);
        c.legs = vec![(Leg::Moves, LegState::Done), (Leg::Amanah, LegState::Done), (Leg::Set, LegState::Todo), (Leg::Doc, LegState::Todo), (Leg::Status, LegState::Todo)];
        assert!(c.started() && c.unfinished() && c.stopped().is_none(), "read again, no step is stopped yet the steps left are there to go on with");
        c.legs.iter_mut().for_each(|(_, s)| *s = LegState::Done);
        assert!(!c.unfinished() && c.done());
    }

    #[test]
    fn a_half_added_chain_is_the_one_kept_as_watched() {
        let mut s = crate::settings::Settings::default();
        s.put_chain(Chain::new(1, Standing::Write, [0x11; 20], 0));
        assert!(half_added(&s).is_none());
        s.put_chain(Chain::new(10, Standing::Watch, [0x11; 20], 0));
        assert_eq!(half_added(&s).map(|c| c.chain_id), Some(10));
        assert_eq!(crate::placing::set_of(&s), vec![1], "a chain being added is not yet in the set the entries land on");
    }
}

#[cfg(test)]
mod referral_tests {
    use super::*;
    use galeed_payout::doc::{DuesTo, ReferralTo, Segment};

    const C1: &str = "0x00000000000000000000000000000000000000c1";

    fn terms(chain: u64) -> Referral {
        Referral { chain_id: chain, broker: "0x00000000000000000000000000000000000000b1".into(), from: 10, until: 4_000_000_000, schedule: vec![Segment { bps: 1_000, days: Some(30) }, Segment { bps: 100, days: None }], to: ReferralTo::Split { guild: None }, replaces: None, note_md: Some("words".into()) }
    }

    fn decl(id: &str, chain: u64) -> Said {
        Said { id: id.into(), body: Body::Referral(terms(chain)) }
    }

    fn client(id: &str, of: &str) -> Said {
        Said { id: id.into(), body: Body::Client(Client { declaration: of.into(), client: C1.into(), until: None }) }
    }

    fn dues(id: &str, chain: u64) -> Said {
        Said { id: id.into(), body: Body::Dues(Dues { chain_id: chain, bps: 100, from: 10, until: 4_000_000_000, to: DuesTo::Address(C1.into()), note_md: None }) }
    }

    fn on(placed: &[Said], minted: &[Said]) -> There {
        There { placed: placed.to_vec(), minted: minted.to_vec(), now: 1_000, dues: None }
    }

    #[test]
    fn each_chain_wants_the_first_chains_declarations_and_client_notes_again_with_its_own_chain_id() {
        let want = [decl("0xd1", 1), client("0xn1", "0xd1")];
        assert_eq!(lack(&want, &There::default()), ["0xd1", "0xn1"], "nothing on 10 yet: the declaration, then its note");
        let d2 = decl("0xd2", 10);
        assert_eq!(lack(&want, &on(&[], std::slice::from_ref(&d2))), ["0xd2", "0xn1"], "minted for 10 but no document there: anchor it, never mint a second");
        assert_eq!(lack(&want, &on(std::slice::from_ref(&d2), &[])), ["0xn1"], "a document on 10: the note is owed");
        let n2 = client("0xn2", "0xd2");
        assert_eq!(lack(&want, &on(std::slice::from_ref(&d2), std::slice::from_ref(&n2))), ["0xn2"]);
        assert!(lack(&want, &on(&[d2, n2], &[])).is_empty(), "both on 10: aligned");
    }

    #[test]
    fn a_twin_with_other_terms_is_not_counted_and_its_words_alone_do_not_make_it_another() {
        let mut other = terms(10);
        other.schedule[1].bps = 200;
        assert_eq!(lack(&[decl("0xd1", 1)], &on(&[Said { id: "0xd2".into(), body: Body::Referral(other) }], &[])), ["0xd1"], "another later segment is another declaration");
        let words = Referral { note_md: None, ..terms(10) };
        assert!(lack(&[decl("0xd1", 1)], &on(&[Said { id: "0xd2".into(), body: Body::Referral(words) }], &[])).is_empty());
    }

    fn issued(chain: u64, decls: Vec<(&str, Referral)>, ended: bool) -> Issued {
        let mut i = Issued::nothing(galeed_payout::publisher::Kind::Guild, chain);
        for (at, (id, doc)) in decls.into_iter().enumerate() {
            i.publisher.declarations.push(galeed_payout::publisher::Placed { id: id.into(), position: (at as u64 + 1, 0, String::new()), time: 20, doc });
        }
        let until = if ended { 500 } else { 4_000_000_000 };
        i.publisher.dues.push(galeed_payout::publisher::Placed { id: "0xe1".into(), position: (9, 0, String::new()), time: 20, doc: Some(Dues { chain_id: chain, bps: 100, from: 10, until, to: DuesTo::Address(C1.into()), note_md: None }) });
        Issued::of(i.publisher)
    }

    #[test]
    fn what_ended_and_what_rests_on_a_brokers_consent_is_not_carried_to_another_chain() {
        let replacing = Referral { replaces: Some(format!("0x{}", "d1".repeat(32))), ..terms(1) };
        let i = issued(1, vec![("0xd1", terms(1)), ("0xd3", replacing), ("0xd4", Referral { until: 500, ..terms(1) })], false);
        assert_eq!(wants(&i, 1_000).iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["0xd1", "0xe1"]);
        let ended = wants(&issued(1, vec![], true), 1_000);
        assert!(lack(&ended, &on(&[], &[])).is_empty(), "dues that ended are not carried");
        assert!(lack(&wants(&i, 1_000), &on(&[decl("0xd9", 10), dues("0xe9", 10)], &[])).is_empty(), "the same terms on the other chain, its own chain id: in");
    }

    #[test]
    fn a_note_that_reaches_further_is_owed_beside_the_one_that_ends_sooner() {
        let d2 = decl("0xd2", 10);
        let further = Said { id: "0xn3".into(), body: Body::Client(Client { declaration: "0xd1".into(), client: C1.into(), until: Some(9_000) }) };
        assert_eq!(lack(&[decl("0xd1", 1), further], &on(&[d2, client("0xn2", "0xd2")], &[])), ["0xn3"], "victim: a broker whose client was kept on for longer on the first chain alone");
    }

    #[test]
    fn dues_stopped_on_the_first_chain_are_owed_where_they_still_run_and_nowhere_else() {
        let stopped = wants(&issued(1, vec![], true), 1_000);
        let still = |until: u64| There { now: 1_000, dues: Some(Dues { chain_id: 10, bps: 100, from: 10, until, to: DuesTo::Address(C1.into()), note_md: None }), ..on(&[dues("0xe9", 10)], &[]) };
        assert_eq!(lack(&stopped, &still(4_000_000_000)), ["0xe1"], "victim: members who go on paying dues their guild said it stopped, and is told all is even");
        assert!(lack(&stopped, &still(900)).is_empty());
    }

    #[test]
    fn a_guilds_client_notes_are_wanted_on_every_chain_as_a_judges_are() {
        let mut i = issued(1, vec![("0xd1", terms(1))], true);
        i.publisher.notes.push(galeed_payout::publisher::Placed { id: "0xn1".into(), position: (3, 0, String::new()), time: 30, doc: Client { declaration: "0xd1".into(), client: C1.into(), until: None } });
        let want = wants(&Issued::of(i.publisher), 1_000);
        assert_eq!(want.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["0xd1", "0xn1", "0xe1"]);
        let there = on(&[decl("0xd2", 10)], &[]);
        assert_eq!(lack(&want, &there), ["0xn1"], "victim: a guild's broker, whose client counts on the first chain alone while the check says all is even");
        let noted = on(&[decl("0xd2", 10), client("0xn2", "0xd2")], &[]);
        assert_eq!((lack(&want, &noted), twins(&want, &noted)), (Vec::new(), vec![("0xd1".to_string(), "0xd2".to_string()), ("0xn1".to_string(), "0xn2".to_string())]), "each paper with its number there");
    }

    #[test]
    fn a_clients_note_is_found_on_every_chain_under_the_same_declaration() {
        let noted = |chain: u64, decl: &str, notes: &[(&str, &str, Option<u64>)]| {
            let mut i = issued(chain, vec![(decl, terms(chain))], true);
            for (at, (id, client, until)) in notes.iter().enumerate() {
                i.publisher.notes.push(galeed_payout::publisher::Placed { id: (*id).into(), position: (30 + at as u64, 0, String::new()), time: 30, doc: Client { declaration: decl.into(), client: (*client).into(), until: *until } });
            }
            let mut i = Issued::of(i.publisher);
            i.txs = notes.iter().map(|(id, ..)| (id.to_string(), format!("tx-{id}"))).collect();
            i
        };
        let other = "0x00000000000000000000000000000000000000c2";
        let (a, b, c) = (noted(1, "0xd1", &[("0xn1", C1, None), ("0xn2", other, None), ("0xn3", C1, None)]), noted(10, "0xd2", &[("0xm2", other, None), ("0xm1", C1, None)]), noted(8453, "0xd3", &[]));
        let all = [&a, &b, &c];
        let on = |decl: &str, note: &str| noted_on(&all, decl, note).into_iter().map(|x| (x.chain, x.tx, x.block)).collect::<Vec<_>>();
        let tx = |t: &str| Some(format!("tx-{t}"));
        assert_eq!(on("0xd1", "0xn1"), [(1, tx("0xn1"), Some(30)), (10, tx("0xm1"), Some(31)), (8453, None, None)], "victim: a judge who has to search the chain for the transaction a site asks for");
        assert_eq!(on("0xd2", "0xm2"), [(1, tx("0xn2"), Some(31)), (10, tx("0xm2"), Some(30)), (8453, None, None)], "from the added network's own number too");
        assert_eq!(on("0xd1", "0xn3"), [(1, tx("0xn3"), Some(32)), (10, None, None), (8453, None, None)], "the same client added once more: the second is not said to be on a network that has one");
        assert!(on("0xd9", "0xn1").is_empty() && on("0xd1", "0xn9").is_empty());
    }

    #[test]
    fn the_same_paper_twice_on_the_first_chain_is_sent_once_to_another() {
        let want = [decl("0xd1", 1), decl("0xd5", 1), client("0xn1", "0xd1"), client("0xn5", "0xd5")];
        assert_eq!(lack(&want, &There::default()), ["0xd1", "0xn1"], "victim: a guild with two of the same share on a network, neither of which can be withdrawn");
    }

    #[test]
    fn dues_go_where_other_dues_run_and_a_stop_goes_only_where_dues_still_run() {
        let runs = |bps: u64, until: u64| Dues { chain_id: 10, bps, from: 10, until, to: DuesTo::Address(C1.into()), note_md: None };
        let there = |placed: &[Said], dues: Option<Dues>| There { dues, ..on(placed, &[]) };
        assert_eq!(lack(&[dues("0xe1", 1)], &there(&[dues("0xe9", 10)], Some(runs(200, 4_000_000_000)))), ["0xe1"], "the same dues were there once, others run now");
        assert!(lack(&[dues("0xe1", 1)], &there(&[dues("0xe9", 10)], Some(runs(100, 4_000_000_000)))).is_empty());
        let stop = Said { id: "0xe2".into(), body: Body::Dues(Dues { chain_id: 1, ..runs(100, 1_060) }) };
        assert_eq!(lack(std::slice::from_ref(&stop), &there(&[], Some(runs(100, 4_000_000_000)))), ["0xe2"]);
        assert!(lack(&[stop], &there(&[], None)).is_empty(), "no dues there: nothing to stop");
    }

    #[test]
    fn the_judges_set_and_legs_carry_the_referral_step_last() {
        assert_eq!(Thing::of(Role::Judge).last(), Some(&Thing::Referral));
        assert_eq!(Leg::of(Role::Judge).last(), Some(&Leg::Referral));
        assert!(Thing::of(Role::Guild).contains(&Thing::Referral) && Leg::of(Role::Guild).contains(&Leg::Referral));
        assert_eq!(Thing::of_word("referral"), Some(Thing::Referral));
        assert_eq!(Leg::of_word("referral"), Some(Leg::Referral));
    }
}

#[cfg(test)]
mod carry_other_tests {
    #[test]
    fn a_second_chain_is_not_carried_while_another_is_half_added_on_every_path() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x5cu8; 16], "judge");
        let mut sh = crate::shell::Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
        crate::action::start(&mut sh);
        let registry = crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address");
        sh.commit_settings(|s| s.put_write(galeed_cli::chain::ROWS[0].id, registry, 0, vec!["http://127.0.0.1:9/".to_string()])).expect("the first chain");
        let home = crate::home::Home::bare(sh.home.as_ref().expect("a home").root().to_path_buf());
        crate::settings::Settings::amend(&home, |s| s.put_chain(galeed_seal::ground::Chain::new(424_262, galeed_seal::ground::Standing::Watch, registry.0, 0))).expect("a half-added chain");
        let seat = super::Seat::here(&d, &me);
        let signer = crate::account::Signer::of(&d, &me);
        let (ok, why, _) = super::carry_job(&seat, &signer, &galeed_seal::ground::Chain::new(424_263, galeed_seal::ground::Standing::Watch, registry.0, 0), 0, None, false, &|_| {});
        assert!(!ok);
        assert_eq!(why, crate::lang::with_detail(super::R_CARRY_OTHER, 424_262), "the command line answers what the window answers");
        assert_eq!(crate::lang::Key::of_refusal(super::R_CARRY_OTHER), Some(crate::lang::Key::CarryOther));
    }

    #[test]
    fn a_home_in_test_mode_carries_to_a_custom_chain_and_refuses_a_main_network_chain_by_its_own_name() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x5eu8; 16], "judge");
        let mut sh = crate::shell::Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
        crate::action::start(&mut sh);
        let registry = crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address");
        sh.commit_settings(|s| {
            s.put_write(galeed_cli::chain::ROWS[0].id, registry, 0, vec!["http://127.0.0.1:9/".to_string()]);
            s.testing = true;
        })
        .expect("a home in test mode");
        let seat = super::Seat::here(&d, &me);
        let signer = crate::account::Signer::of(&d, &me);
        let carry = |chain: u64| super::carry_job(&seat, &signer, &galeed_seal::ground::Chain { nodes: vec!["http://127.0.0.1:9/".to_string()], ..galeed_seal::ground::Chain::new(chain, galeed_seal::ground::Standing::Watch, registry.0, 0) }, 0, None, false, &|_| {});
        let main = crate::deploy::of_kind(crate::deploy::Kind::Preset).next().expect("the preset").chain_id;
        let (ok, why, _) = carry(main);
        assert!(!ok);
        assert_eq!(why, super::R_TEST_MODE, "a main network's chain in a home in test mode");
        let (_, why, _) = carry(424_265);
        assert_ne!(why, super::R_TEST_MODE, "victim: one running several chains from a home in test mode, refused at the first step");
    }

    #[test]
    fn a_chain_given_one_node_and_no_start_block_is_refused_for_its_nodes_before_its_start_is_looked_for() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x5fu8; 16], "judge");
        let mut sh = crate::shell::Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
        crate::action::start(&mut sh);
        let registry = crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address");
        sh.commit_settings(|s| s.put_write(galeed_cli::chain::ROWS[0].id, registry, 0, vec!["http://127.0.0.1:9/".to_string()])).expect("the first chain");
        let seat = super::Seat::here(&d, &me);
        let signer = crate::account::Signer::of(&d, &me);
        let one = galeed_seal::ground::Chain { nodes: vec!["http://127.0.0.1:9/".to_string()], ..galeed_seal::ground::Chain::new(424_266, galeed_seal::ground::Standing::Watch, registry.0, 0) };
        let (ok, why, face) = super::carry_job(&seat, &signer, &one, 0, None, true, &|_| {});
        assert!(!ok);
        assert_eq!(why.split(':').next(), Some(super::R_FEW_NODES), "victim: one who gave one node, told the start block was not found: {why}");
        assert!(face.get("plan").and_then(|p| p.get("nodes")).is_some(), "the answer carries how many nodes were read: {face:?}");
    }

    fn two_dead_chains(seat: &'static str, entropy: u8) -> (std::sync::MutexGuard<'static, ()>, std::path::PathBuf, String) {
        let (turn, d, me) = crate::desk_port::bench::vault(&[entropy; 16], seat);
        let registry = crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address");
        let home = crate::endpoints::family_home(&d, &crate::account::root_of(&d, &me)).expect("the seat's home");
        let added = galeed_seal::ground::Chain { nodes: vec!["http://127.0.0.1:8/".to_string()], ..galeed_seal::ground::Chain::new(424_264, galeed_seal::ground::Standing::Earlier, registry.0, 0) };
        crate::settings::Settings::amend(&home, |s| {
            s.put_write(galeed_cli::chain::ROWS[0].id, registry, 0, vec!["http://127.0.0.1:9/".to_string()]);
            s.put_chain(added);
        })
        .expect("two chains");
        (turn, d, me)
    }

    #[test]
    fn a_verifier_and_a_guild_whose_first_chain_is_unread_answer_each_thing_unread_on_each_chain() {
        for (seat, entropy) in [("verifier", 0x61u8), ("guild", 0x62u8)] {
            let (_turn, d, me) = two_dead_chains(seat, entropy);
            let s = super::Seat::here(&d, &me);
            assert_eq!(s.role.as_str(), seat);
            let chains = s.set();
            assert_eq!(chains.len(), 2, "{seat}: {chains:?}");
            let shown = super::check_on(&s, &chains, &[]);
            let want: Vec<(u64, super::Thing)> = chains.iter().flat_map(|c| super::Thing::of(s.role).iter().filter(|t| **t != super::Thing::Moves).map(move |t| (*c, *t))).collect();
            let got: Vec<(u64, super::Thing)> = shown.rows.iter().map(|r| (r.chain, r.thing)).collect();
            assert_eq!(got, want, "{seat}: one row per chain and thing, and none for a key that never changed");
            assert!(shown.rows.iter().all(|r| matches!(r.have, super::Have::Unread(_))), "{seat}: every row unread: {:?}", shown.rows);
        }
    }

    #[test]
    fn an_added_chain_with_no_node_kept_is_never_read_on_the_first_chains_nodes() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x65u8; 16], "judge");
        let registry = crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address");
        let (own, added, node) = (424_270, 424_271, "http://127.0.0.1:9/");
        let home = crate::endpoints::family_home(&d, &crate::account::root_of(&d, &me)).expect("the seat's home");
        let _ = std::fs::remove_file(home.dir(crate::home::Slot::Settings).join(galeed_seal::ground::SETTINGS_FILE));
        crate::settings::Settings::amend(&home, |s| s.put_write(own, registry, 0, vec![node.to_string()])).expect("a first chain of one's own");
        crate::settings::Settings::amend(&home, |s| s.put_chain(galeed_seal::ground::Chain::new(added, galeed_seal::ground::Standing::Earlier, registry.0, 0))).expect("a chain with no node");
        let line = crate::endpoints::read_line(&d, &me, added);
        assert_eq!((line.chain_id, line.endpoint.as_str()), (added, ""), "victim: a seat told its key change reached a chain nobody asked, the first chain having answered for it");
        let first = crate::endpoints::read_line(&d, &me, own);
        assert_eq!((first.chain_id, first.endpoint.as_str()), (own, node), "the first chain as before");
        assert_eq!(crate::endpoints::read_line(&d, &me, 0).chain_id, own, "no chain named: the home's own");
    }

    #[test]
    fn a_follow_names_each_added_chain_it_could_not_send_on() {
        let (_turn, d, me) = two_dead_chains("verifier", 0x64);
        let registry = crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address");
        let home = crate::endpoints::family_home(&d, &crate::account::root_of(&d, &me)).expect("the seat's home");
        crate::settings::Settings::amend(&home, |s| s.put_chain(galeed_seal::ground::Chain::new(424_265, galeed_seal::ground::Standing::Earlier, registry.0, 0))).expect("a chain with no node");
        let signer = crate::account::Signer::of(&d, &me);
        let got = super::follow(&d, &signer, crate::roles::Role::Verifier, super::Thing::Service, 0, None).on;
        let chains: Vec<u64> = got.iter().map(|(c, _)| *c).collect();
        assert_eq!(chains, vec![424_264, 424_265], "each added chain, the first one left out: {got:?}");
        assert!(got.iter().all(|(_, c)| matches!(c, crate::moves::Carried::Owed(_))), "a node that refuses and no node at all are both owed: {got:?}");
        assert!(got.iter().all(|(_, c)| matches!(c, crate::moves::Carried::Owed(w) if !w.is_empty())), "each owed with its why: {got:?}");
    }

    #[test]
    fn a_one_chain_home_follows_nowhere() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x65; 16], "verifier");
        let signer = crate::account::Signer::of(&d, &me);
        assert!(super::follow(&d, &signer, crate::roles::Role::Verifier, super::Thing::Service, 0, None).on.is_empty());
    }

    #[test]
    fn a_judge_asking_one_thing_whose_first_chain_is_unread_is_answered_that_thing_alone() {
        let (_turn, d, me) = two_dead_chains("judge", 0x63);
        let s = super::Seat::here(&d, &me);
        let chains = s.set();
        let shown = super::check_on(&s, &chains, &[super::Thing::Status]);
        assert!(!shown.rows.is_empty());
        assert!(shown.rows.iter().all(|r| r.thing == super::Thing::Status && matches!(r.have, super::Have::Unread(_))), "{:?}", shown.rows);
    }
}

#[cfg(test)]
mod t24_tests {
    use super::*;

    fn preset_quote(token: &str, unit: &str, feed_token: &str, feed_unit: &str) -> crate::amanah::Quote {
        let p = crate::amanah::kinds::presets().first().expect("the shipped preset");
        let mut q = crate::amanah::Quote::blank("", &p.quote_type);
        for (f, v) in [(&[galeed_venue::quote::field::TOKEN][..], token), (&galeed_venue::quote::field::FEE_UNIT[..], unit), (&galeed_venue::quote::field::FEED_TOKEN[..], feed_token), (&galeed_venue::quote::field::FEED_UNIT[..], feed_unit)] {
            q.set(f, v);
        }
        q.set(&galeed_venue::quote::field::FEE_FIXED, "1500000");
        q.set(&galeed_venue::quote::field::AMOUNT_CAP, "9000000000");
        q.set(&[galeed_venue::quote::field::RULING_WINDOW], "604800");
        q.set(&[galeed_venue::quote::field::OFFER_WINDOW], "259200");
        q
    }

    fn label_on(chain: u64, label: &str) -> String {
        crate::tokens::FACTORY.iter().find(|(c, l, ..)| *c == chain && *l == label).unwrap().2.to_ascii_lowercase()
    }

    fn carried(b: &Value, q: &crate::amanah::Quote) -> (Option<Vec<String>>, Vec<crate::amanah::LeftQuote>) {
        let w = crate::endpoints::record_line(&Chain { nodes: vec!["http://127.0.0.1:1/".into()], ..Chain::new(10, Standing::Watch, [0x11; 20], 0) }).unwrap();
        let moved = carry_venues(&no_table(), &OnWire(&w), b, 10, &Given::default()).unwrap();
        let Some(Value::Obj(qs)) = moved.body.get("quotes") else { panic!("quotes") };
        let cells = qs.iter().find(|(k, _)| k.starts_with("10:")).and_then(|(_, v)| galeed_venue::quote::cells_of(&q.type_string, &galeed::hexform::decode_form(v.as_str()?)));
        (cells, moved.quotes_left)
    }

    fn across(code_1: &str, usdc_1: &str, q: &crate::amanah::Quote) -> (Option<Vec<String>>, Vec<crate::amanah::LeftQuote>) {
        let item = |c: u64| crate::amanah::Item { chain_id: c, code_hash: code_1.to_string(), standard: true, ..crate::amanah::Item::default() };
        let part = item(1).key_part().to_string();
        let mut draft = crate::amanah::Draft { items: vec![item(1), item(10)], quotes: vec![crate::amanah::Quote { key: crate::amanah::quote_key(1, &part, Some(usdc_1)), ..q.clone() }], ..crate::amanah::Draft::default() };
        let got = crate::window::desk::studio::quotes_across(&no_table(), &mut draft, &[1, 10]);
        (draft.quotes.iter().find(|x| x.chain() == 10).map(|x| x.cells.clone()), got.left)
    }

    #[test]
    fn a_quote_carried_between_the_added_chains_maps_by_the_table_and_a_token_the_new_chain_lacks_is_named_not_carried() {
        let zero = "0x0000000000000000000000000000000000000000";
        let venue = "0x00000000000000000000000000000000000000d1";
        let (usdc_1, usdt_1) = (label_on(1, "USDC"), label_on(1, "USDT"));
        let usdc = crate::amanah::Quote { key: crate::amanah::quote_key(1, venue, Some(&usdc_1)), ..preset_quote(&usdc_1, zero, zero, zero) };
        let carried = crate::amanah::carry_quote(&usdc, 42_161, venue, &|from, t| crate::tokens::same_on(&no_table(), from, t, 42_161)).expect("a quote off its own chain").expect("carried");
        assert_eq!((carried.key.clone(), carried.cells[0].clone()), (crate::amanah::quote_key(42_161, venue, Some(&label_on(42_161, "USDC"))), label_on(42_161, "USDC")), "主网 USDC 到 Arbitrum One 的 USDC,键与币格同换");
        let usdt = crate::amanah::Quote { key: crate::amanah::quote_key(1, venue, Some(&usdt_1)), ..preset_quote(&usdt_1, zero, zero, zero) };
        let left = crate::amanah::carry_quote(&usdt, 8453, venue, &|from, t| crate::tokens::same_on(&no_table(), from, t, 8453)).expect("a quote off its own chain").expect_err("Base 表里没有 USDT");
        assert_eq!((left.chain, left.key.clone()), (8453, usdt.key.clone()), "具名不带");
    }

    #[test]
    fn a_carried_quote_points_every_address_cell_at_the_new_chain_or_is_named_not_carried_and_both_paths_write_the_same() {
        let p = crate::amanah::kinds::presets().first().expect("the shipped preset");
        let (code_1, from_1) = p.on(1).expect("mainnet");
        let zero = "0x0000000000000000000000000000000000000000";
        let (usdc_1, usdt_1, usdc_10, usdt_10) = (label_on(1, "USDC"), label_on(1, "USDT"), label_on(10, "USDC"), label_on(10, "USDT"));
        let feed = "0x00000000000000000000000000000000000000fe";
        let body_of = |q: &crate::amanah::Quote| {
            Value::Obj(vec![
                ("quotes".into(), Value::Obj(vec![(format!("1:{code_1}:{usdc_1}"), Value::Str(galeed::hexform::encode(&q.encode().unwrap())))])),
                (crate::amanah::member::STANDARDS.into(), Value::Arr(vec![Value::Obj(vec![("acceptance".into(), Value::Obj(vec![])), ("chainId".into(), Value::Int(1)), ("codeHash".into(), Value::Str(code_1.into())), ("fromBlock".into(), Value::Int(from_1))])])),
                ("version".into(), Value::Int(1)),
            ])
        };
        let direct = preset_quote(&usdc_1, zero, zero, zero);
        let (cells, left) = carried(&body_of(&direct), &direct);
        let mut want = direct.cells.clone();
        want[0] = usdc_10.clone();
        assert_eq!((cells.as_ref(), left.len()), (Some(&want), 0), "直接计价:币格换成新链的对应币,定额与标的上限不动");
        assert_eq!(across(code_1, &usdc_1, &direct), (Some(want), Vec::new()), "约法编辑页那一路写出同一份");
        let unit = preset_quote(&usdc_1, &usdt_1, zero, zero);
        let (cells, left) = carried(&body_of(&unit), &unit);
        let mut want = unit.cells.clone();
        want[0] = usdc_10.clone();
        want[2] = usdt_10;
        assert_eq!((cells.as_ref(), left.len()), (Some(&want), 0), "换算计价:计价单位一格同换");
        assert_eq!(across(code_1, &usdc_1, &unit), (Some(want), Vec::new()));
        let fed = preset_quote(&usdc_1, &usdt_1, feed, feed);
        let named = vec![crate::amanah::LeftQuote { chain: 10, key: format!("1:{code_1}:{usdc_1}"), token: feed.to_string() }];
        assert_eq!(carried(&body_of(&fed), &fed), (None, named.clone()), "价源地址在新链上换不了:整条具名没带");
        let item_key = crate::amanah::Item { chain_id: 1, code_hash: code_1.to_string(), standard: true, ..crate::amanah::Item::default() }.key_part().to_string();
        assert_eq!(across(code_1, &usdc_1, &fed), (None, vec![crate::amanah::LeftQuote { chain: 10, key: crate::amanah::quote_key(1, &item_key, Some(&usdc_1)), token: feed.to_string() }]));
    }
}

#[cfg(test)]
mod carry_resume_tests {
    use super::carry_given_tests::{eravon, items, quote_keys, usdc_sepolia, Chain2};
    use super::*;
    use crate::tokens::Reading;
    use super::answering::node;

    const ADDED: u64 = 424_281;
    const SEPOLIA: u64 = galeed_cli::names::SEPOLIA;

    struct Fresh(u8);

    impl Reads for Fresh {
        fn code_hash(&self, _: &str) -> Result<Option<String>, String> {
            Ok(None)
        }
        fn first_code(&self, _: &str) -> Result<u64, galeed_venue::deployment::NoFirst> {
            Err(galeed_venue::deployment::NoFirst::Head)
        }
        fn quote_type(&self, _: &str) -> Option<String> {
            None
        }
        fn token(&self, _: &str) -> Reading {
            Reading::Decimals(self.0, false)
        }
    }

    fn half_added(entropy: u8) -> (std::sync::MutexGuard<'static, ()>, PathBuf, String, Chain) {
        half_added_as("judge", entropy)
    }

    fn half_added_as(seat: &'static str, entropy: u8) -> (std::sync::MutexGuard<'static, ()>, PathBuf, String, Chain) {
        let (turn, d, me) = crate::desk_port::bench::vault(&[entropy; 16], seat);
        let registry = crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address");
        let home = crate::endpoints::family_home(&d, &crate::account::root_of(&d, &me)).expect("the seat's home");
        let held = Chain { nodes: vec!["http://127.0.0.1:8/".to_string(), "http://127.0.0.1:7/".to_string()], ..Chain::new(ADDED, Standing::Watch, registry.0, 0) };
        crate::settings::Settings::amend(&home, |s| {
            s.put_write(galeed_cli::chain::ROWS[0].id, registry, 0, vec!["http://127.0.0.1:9/".to_string()]);
            s.put_chain(held.clone());
        })
        .expect("a half-added chain");
        (turn, d, me, held)
    }

    fn token_on_first(d: &Path) -> (u64, galeed_store::global::TokenRow) {
        let first = galeed_cli::chain::ROWS[0].id;
        (first, crate::tokens::list(d, first).into_iter().find(|r| r.decimals.is_some()).expect("a token of the first chain's table"))
    }

    fn versioned(d: &Path, me: &str, seat: &Seat) -> (String, galeed_store::global::TokenRow) {
        let signer = crate::account::Signer::of(d, me);
        let key = crate::publish::signing_key(d, &signer).expect("the seat's key");
        let (root, dir) = crate::publish::ledger_at(d, me).expect("its ledger");
        let genesis = Value::Obj(vec![(galeed_cli::names::B_STATEMENT_MD.to_string(), Value::Str("seat".into()))]);
        let minted = galeed_cli::v1::mint(galeed_cli::v1::Mint { key, root, dir, entry_type: galeed::body::GENESIS, body: genesis });
        assert_eq!(minted.get(galeed_cli::names::K_OK), Some(&Value::Bool(true)), "{minted:?}");
        let p = crate::amanah::kinds::presets().first().expect("the shipped preset");
        let code = p.on(SEPOLIA).expect("Sepolia").0.to_ascii_lowercase();
        let (first, token) = token_on_first(d);
        let mut q = crate::amanah::Quote::blank(&crate::amanah::quote_key(first, &code, Some(&token.address)), &p.quote_type);
        q.set(&[galeed_venue::quote::field::TOKEN], &token.address);
        let item = crate::amanah::Item { chain_id: first, code_hash: code.clone(), from_block: 9, standard: true, ..crate::amanah::Item::default() };
        let draft = crate::amanah::Draft { version: 1, text_md: "terms".into(), items: vec![item], quotes: vec![q], ..crate::amanah::Draft::default() };
        let step = mint_version(seat, &signer, draft.body());
        assert!(step.ok, "{}", step.says);
        (code, token)
    }

    #[test]
    fn a_guilds_copy_is_never_carried_to_an_added_chain_as_the_judges_own_covenant() {
        let (_turn, d, me, held) = half_added(0x76);
        let seat = Seat::here(&d, &me);
        let signer = crate::account::Signer::of(&d, &me);
        let (code, token) = versioned(&d, &me, &seat);
        let first = galeed_cli::chain::ROWS[0].id;
        let given = Given { from_blocks: vec![(code.clone(), FromBlock::of(7).unwrap())], ..Given::default() };
        assert!(version_for(&seat, &Fresh(6), ADDED, &given).expect("read").is_some(), "his own covenant is carried");
        let quotes = Value::Obj(vec![(crate::amanah::quote_key(first, &code, Some(&token.address)), Value::Str("0x01".into()))]);
        let copy = crate::guild::copy_body("galeed:guild:1:0x00000000000000000000000000000000000000aa", 1, "the guild's terms".into(), Vec::new(), Some(quotes), first, 9);
        assert!(!items(&copy, crate::amanah::member::STANDARDS).is_empty());
        assert!(mint_version(&seat, &signer, copy).ok);
        let rows = seat.ledger().len();
        assert!(matches!(version_for(&seat, &Fresh(6), ADDED, &given), Ok(None)), "victim: a member whose record holds a guild's covenant the guild never wrote, with quotes of its own making on the added chain");
        assert!(carried_body(&seat.ledger()).is_none());
        let w = crate::endpoints::record_line(&held).expect("a line");
        assert_eq!(not_carried(&seat, &w, &given), Ok(LeftBehind::default()), "nothing of the guild's is asked of him");
        assert_eq!(seat.ledger().len(), rows);
    }

    #[test]
    fn given_values_kept_with_a_half_added_chain_go_on_into_the_resume_and_are_replaced_when_given_again() {
        let (_turn, d, me, held) = half_added(0x71);
        let seat = Seat::here(&d, &me);
        let signer = crate::account::Signer::of(&d, &me);
        assert_eq!(given_kept(&seat, ADDED), Given::default(), "a half-added chain kept before given values reads as none");
        let first = Given { from_blocks: vec![("0xc0de".into(), FromBlock::of(5).unwrap())], venues: Vec::new(), tokens: vec![("0x00000000000000000000000000000000000000e1".into(), "0x00000000000000000000000000000000000000e2".into())] };
        keep_given(&seat, ADDED, &first).expect("kept");
        assert_eq!(given_kept(&seat, ADDED), first);
        assert_eq!(given_kept(&seat, ADDED + 1), Given::default(), "kept for its own chain alone");
        let before = crate::tokens::list(&d, ADDED);
        let heard = std::cell::RefCell::new(Vec::new());
        let (ok, _, face) = carry_job(&seat, &signer, &held, 0, None, false, &|l| heard.borrow_mut().push(l.to_vec()));
        assert!(!ok, "{face:?}");
        assert_eq!(face.get(GIVEN), Some(&first.face()), "the resume answers the kept values it used: {face:?}");
        assert_eq!(given_kept(&seat, ADDED), first, "a stopped carry keeps them");
        assert_eq!(crate::tokens::list(&d, ADDED), before, "nothing registered while not done");
        let reports = heard.into_inner();
        assert!((1..=Leg::of(Role::Judge).len()).contains(&reports.len()), "{reports:?}");
        for (i, r) in reports.iter().enumerate() {
            assert_eq!(r.iter().filter(|(_, s)| *s != LegState::Todo).count(), i + 1, "report {i} has its step and those before it settled: {r:?}");
        }
        assert_eq!(reports.last().map(|r| legs_face(r)), face.get("steps").cloned(), "the last report is the answer's steps");
        let done = reports.last().map_or(0, |r| r.iter().take_while(|(_, s)| *s == LegState::Done).count());
        assert_eq!(done + 1, reports.len(), "nothing is sent after the step that stopped: {reports:?}");
        let again = Given { tokens: vec![("0x00000000000000000000000000000000000000e1".into(), "0x00000000000000000000000000000000000000e3".into())], ..Given::default() };
        let (_, _, face) = carry_job(&seat, &signer, &held, 0, Some(&again), false, &|_| {});
        assert_eq!(face.get(GIVEN), Some(&again.face()), "{face:?}");
        assert_eq!(given_kept(&seat, ADDED), again, "given again: the new set is kept in its place");
    }

    #[test]
    fn a_guild_whose_covenant_does_not_read_puts_no_given_start_into_it_unchecked() {
        let (_turn, d, me, held) = half_added_as("guild", 0x72);
        let seat = Seat::here(&d, &me);
        let signer = crate::account::Signer::of(&d, &me);
        keep_given(&seat, ADDED, &Given { from_blocks: vec![("0xc0de".into(), FromBlock::of(5).unwrap())], ..Given::default() }).expect("kept");
        let heard = std::cell::Cell::new(0);
        let (ok, why, face) = carry_job(&seat, &signer, &held, 0, None, false, &|_| heard.set(heard.get() + 1));
        assert!(!ok && !why.is_empty() && heard.get() == 0, "victim: a guild whose covenant names a venue on a network where nobody looked whether it is there: {why} {} {face:?}", heard.get());
    }

    #[test]
    fn a_chain_added_takes_no_new_given_values_and_finishes_only_what_was_kept() {
        let kept = Given { tokens: vec![("0x00000000000000000000000000000000000000e1".into(), "0x00000000000000000000000000000000000000e2".into())], ..Given::default() };
        let new = Given { tokens: vec![("0x00000000000000000000000000000000000000e1".into(), "0x00000000000000000000000000000000000000e9".into())], ..Given::default() };
        let none = Given::default();
        assert_eq!(given_use(true, true, Some(&new), kept.clone()), GivenUse::Listed, "given again for a chain added: listed, nothing kept or registered");
        assert_eq!(given_use(true, true, Some(&new), none.clone()), GivenUse::Listed);
        assert_eq!(given_use(true, true, Some(&kept), kept.clone()), GivenUse::Finish(kept.clone()), "the same values given again after the finish failed: the finish goes on");
        let shouted = Given { tokens: vec![(" 0x00000000000000000000000000000000000000E1".into(), "0x00000000000000000000000000000000000000E2".into())], ..Given::default() };
        assert_eq!(given_use(true, true, Some(&shouted), kept.clone()), GivenUse::Finish(kept.clone()), "the same values in other case: the same");
        assert_eq!(given_use(true, true, None, kept.clone()), GivenUse::Finish(kept.clone()), "every step done and the finish left: the kept values are registered");
        assert_eq!(given_use(true, true, None, none.clone()), GivenUse::Listed);
        assert_eq!(given_use(true, false, None, kept.clone()), GivenUse::Run { given: kept.clone(), check: false }, "not given: the kept values go on");
        assert_eq!(given_use(true, false, Some(&none), kept.clone()), GivenUse::Run { given: none.clone(), check: true }, "given as none: none goes, and takes the place of the kept");
        assert_eq!(given_use(true, false, Some(&new), kept.clone()), GivenUse::Run { given: new.clone(), check: true });
        assert_eq!(given_use(false, false, Some(&new), none.clone()), GivenUse::Run { given: new.clone(), check: false });
        assert_eq!(given_use(false, false, None, kept), GivenUse::Run { given: none, check: false });
    }

    #[test]
    fn the_window_sheet_takes_each_step_as_the_job_reports_it_and_only_while_it_runs() {
        let record = Chain::new(ADDED, Standing::Watch, [0x5d; 20], 0);
        let mut c = Carry::new(record, Role::Judge);
        let job = c.heard.clone();
        let one = vec![(Leg::Moves, LegState::Done), (Leg::Amanah, LegState::Todo)];
        job.put(&one);
        c.hear();
        assert_ne!(c.legs, one, "a sheet not running takes no report");
        c.running = true;
        c.hear();
        assert_eq!(c.legs, one, "the first step lands in the sheet before the job is done");
        let two = vec![(Leg::Moves, LegState::Done), (Leg::Amanah, LegState::Done)];
        job.put(&two);
        c.hear();
        assert_eq!(c.legs, two, "then the next");
    }

    #[test]
    fn an_add_given_a_start_block_stops_where_the_chain_lacks_the_contract_and_writes_no_version() {
        let book: &'static str = crate::amanah::kinds::presets()[0].panels[0].1.as_str();
        for (entropy, form, there) in [(0x73, "nothing of it there", Vec::new()), (0x74, "only the panel book it shares with the other contract of its name", vec![(book, "0x6001")])] {
            let (_turn, d, me, held) = half_added(entropy);
            let seat = Seat::here(&d, &me);
            let signer = crate::account::Signer::of(&d, &me);
            let held = Chain { nodes: vec![node(ADDED, &there), node(ADDED, &there)], ..held };
            let home = crate::endpoints::family_home(&d, &crate::account::root_of(&d, &me)).expect("the seat's home");
            crate::settings::Settings::amend(&home, |s| s.put_chain(held.clone())).expect("its nodes");
            let (code, _) = versioned(&d, &me, &seat);
            let rows = seat.ledger().len();
            let given = Given { from_blocks: vec![(code.clone(), FromBlock::of(7).unwrap())], ..Given::default() };
            let heard = std::cell::RefCell::new(0usize);
            let (ok, why, face) = carry_job(&seat, &signer, &held, 0, Some(&given), false, &|_| *heard.borrow_mut() += 1);
            assert_eq!((ok, why), (false, format!("align.standard-absent{}{code}", crate::lang::DETAIL_JOIN)), "{form} · victim: a judge whose next covenant version names a venue on a chain where it does not exist: {face:?}");
            assert_eq!((*heard.borrow(), seat.ledger().len(), given_kept(&seat, ADDED)), (0, rows, Given::default()), "{form}: no step ran, no version minted, nothing kept");
            let missed = face.get(START_NOT_FOUND).and_then(Value::as_arr).and_then(|a| a.first()).and_then(|r| r.get("why")).and_then(Value::as_str);
            assert_eq!(missed, Some("no-code"), "{form}: {face:?}");
        }
    }

    #[test]
    fn a_given_token_that_fails_its_check_is_refused_before_any_step_runs_and_nothing_is_kept() {
        let p = &crate::amanah::kinds::presets()[0];
        let there = vec![(p.panels[0].1.as_str(), "0x6001"), (p.logic.as_str(), "0x6002")];
        let (_turn, d, me, held) = half_added(0x72);
        let held = Chain { nodes: vec![node(ADDED, &there), node(ADDED, &there)], ..held };
        let home = crate::endpoints::family_home(&d, &crate::account::root_of(&d, &me)).expect("the seat's home");
        crate::settings::Settings::amend(&home, |s| s.put_chain(held.clone())).expect("its nodes");
        let seat = Seat::here(&d, &me);
        let signer = crate::account::Signer::of(&d, &me);
        let (code, token) = versioned(&d, &me, &seat);
        let rows = seat.ledger().len();
        let bad = Given { from_blocks: vec![(code.clone(), FromBlock::of(7).unwrap())], venues: Vec::new(), tokens: vec![(token.address.clone(), "0xnot-an-address".into())] };
        let heard = std::cell::RefCell::new(0usize);
        let (ok, why, face) = carry_job(&seat, &signer, &held, 0, Some(&bad), false, &|_| *heard.borrow_mut() += 1);
        assert_eq!((ok, why.as_str()), (false, crate::tokens::R_BAD_ADDRESS), "victim: a judge whose chain is added with a token address that names nothing: {face:?}");
        assert_eq!(*heard.borrow(), 0, "no step ran, nothing was sent");
        assert_eq!(seat.ledger().len(), rows, "no version minted");
        assert_eq!(given_kept(&seat, ADDED), Given::default(), "the refused set is not kept");
        let p = plan(&seat, &held, None, &bad);
        assert_eq!(p.refused.as_deref(), Some(crate::tokens::R_BAD_ADDRESS));
        assert!(!p.ready(), "a refused set is not ready to go");
    }

    #[test]
    fn values_given_again_on_a_resume_land_alike_in_the_version_the_registered_token_and_the_answer() {
        let (_turn, d, me, _held) = half_added(0x74);
        let seat = Seat::here(&d, &me);
        let signer = crate::account::Signer::of(&d, &me);
        let key = crate::publish::signing_key(&d, &signer).expect("the seat's key");
        let (root, dir) = crate::publish::ledger_at(&d, &me).expect("its ledger");
        let genesis = Value::Obj(vec![(galeed_cli::names::B_STATEMENT_MD.to_string(), Value::Str("seat".into()))]);
        let minted = galeed_cli::v1::mint(galeed_cli::v1::Mint { key, root, dir, entry_type: galeed::body::GENESIS, body: genesis });
        assert_eq!(minted.get(galeed_cli::names::K_OK), Some(&Value::Bool(true)), "{minted:?}");
        let (p, code) = eravon();
        let code = code.to_ascii_lowercase();
        let usdc = usdc_sepolia();
        let a = "0x00000000000000000000000000000000000000a1";
        let h = format!("0x{}", "5e".repeat(32));
        let quote = |at: &str| {
            let mut q = crate::amanah::Quote::blank(&crate::amanah::quote_key(SEPOLIA, at, Some(&usdc)), &p.quote_type);
            q.set(&[galeed_venue::quote::field::TOKEN], &usdc);
            q
        };
        let standard = crate::amanah::Item { chain_id: SEPOLIA, code_hash: code.clone(), from_block: 9, standard: true, ..crate::amanah::Item::default() };
        let venue = crate::amanah::Item { chain_id: SEPOLIA, contract: a.to_string(), code_hash: h.clone(), ..crate::amanah::Item::default() };
        let draft = crate::amanah::Draft { version: 1, text_md: "terms".into(), items: vec![standard, venue], quotes: vec![quote(&code), quote(a)], ..crate::amanah::Draft::default() };
        assert!(mint_version(&seat, &signer, draft.body()).ok);
        let (b1, b2) = ("0x00000000000000000000000000000000000000b1", "0x00000000000000000000000000000000000000b2");
        let (t1, t2) = ("0x00000000000000000000000000000000000000e1", "0x00000000000000000000000000000000000000e2");
        let reads = Chain2 {
            codes: vec![(b1.to_string(), Ok(Some(h.clone()))), (b2.to_string(), Ok(Some(h.clone())))],
            types: vec![(b1.to_string(), p.quote_type.clone()), (b2.to_string(), p.quote_type.clone())],
            tokens: vec![(t1.to_string(), Reading::Decimals(6, true)), (t2.to_string(), Reading::Decimals(6, true))],
            ..Chain2::default()
        };
        let given = |n: u64, b: &str, t: &str| Given { from_blocks: vec![(code.clone(), FromBlock::of(n).unwrap())], venues: vec![(a.to_string(), b.to_string())], tokens: vec![(usdc.clone(), t.to_string())] };
        let (first, again) = (given(5, b1, t1), given(8, b2, t2));
        let landed = |n: u64, b: &str, t: &str| {
            let body = latest_version(&seat.ledger()).expect("a version").body;
            let standards: Vec<Value> = items(&body, crate::amanah::member::STANDARDS).into_iter().filter(|i| int_of(i, "chainId") == Some(ADDED)).collect();
            let venues: Vec<Value> = items(&body, crate::amanah::member::VENUES).into_iter().filter(|i| int_of(i, "chainId") == Some(ADDED)).collect();
            let mut keys: Vec<String> = quote_keys(&body).into_iter().filter(|k| k.starts_with(&format!("{ADDED}:"))).collect();
            keys.sort();
            let mut want = vec![format!("{ADDED}:{code}:{t}"), format!("{ADDED}:{b}:{t}")];
            want.sort();
            assert_eq!(standards.iter().map(|i| int_of(i, "fromBlock")).collect::<Vec<_>>(), vec![Some(n)], "the first block given");
            assert_eq!(venues.iter().map(|i| i.get("contract").and_then(Value::as_str).map(str::to_string)).collect::<Vec<_>>(), vec![Some(b.to_string())], "the venue address given");
            assert_eq!(keys, want, "the quotes keyed by the token given");
        };
        let m = version_for(&seat, &reads, ADDED, &first).expect("carried").expect("a version for the new chain");
        assert!(mint_version(&seat, &signer, m.body).ok, "the first press mints its version, then is cut");
        landed(5, b1, t1);
        assert_eq!(version_for(&seat, &reads, ADDED, &first).map(|m| m.is_some()), Ok(false), "the same values again: the version there goes on");
        assert_eq!(version_for(&seat, &reads, ADDED, &Given::default()).map(|m| m.is_some()), Ok(false), "nothing given: the version there goes on");
        let m = version_for(&seat, &reads, ADDED, &again).expect("carried").expect("other values given: a version with them");
        assert!(mint_version(&seat, &signer, m.body).ok);
        landed(8, b2, t2);
        assert_eq!(version_for(&seat, &reads, ADDED, &again).map(|m| m.is_some()), Ok(false), "minted once");
        assert_eq!(given_refused_on(&seat, ADDED, &again, &reads), None, "the check before any step takes the same values");
        finish_given_on(&seat, ADDED, &again, &reads).expect("done");
        let registered: Vec<String> = crate::tokens::list(&d, ADDED).into_iter().map(|r| r.address).collect();
        assert!(registered.contains(&t2.to_string()) && !registered.contains(&t1.to_string()), "the token given again is the one registered: {registered:?}");
    }

    #[test]
    fn the_given_tokens_are_registered_once_the_carry_is_done_and_the_kept_values_cleared() {
        let (_turn, d, me, _held) = half_added(0x73);
        let seat = Seat::here(&d, &me);
        let (code, token) = versioned(&d, &me, &seat);
        let new = "0x00000000000000000000000000000000000000e4".to_string();
        let given = Given { from_blocks: vec![(code, FromBlock::of(7).unwrap())], venues: Vec::new(), tokens: vec![(token.address.clone(), new.clone())] };
        keep_given(&seat, ADDED, &given).expect("kept");
        assert!(!crate::tokens::list(&d, ADDED).iter().any(|r| r.address == new));
        finish_given_on(&seat, ADDED, &given, &Fresh(token.decimals.unwrap())).expect("done");
        let row = crate::tokens::list(&d, ADDED).into_iter().find(|r| r.address == new).expect("registered on the new chain");
        assert_eq!((row.label.as_str(), row.decimals), (token.label.as_str(), token.decimals), "under the first chain's name and decimals");
        assert_eq!(given_kept(&seat, ADDED), Given::default(), "the kept values are cleared once done");
    }
}

#[cfg(test)]
#[path = "../tests/window_desk/align_node.rs"]
pub(crate) mod answering;
