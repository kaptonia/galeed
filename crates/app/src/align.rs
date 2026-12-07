use crate::lang::Key;
use crate::publish::{Step, Wire};
use crate::roles::Role;
use galeed::json::Value;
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
}

impl Thing {
    pub const ALL: [Thing; 10] = [Thing::Moves, Thing::Amanah, Thing::Doc, Thing::Status, Thing::Card, Thing::Roster, Thing::Covenant, Thing::Service, Thing::Members, Thing::Referral];

    pub fn of(seat: Role) -> &'static [Thing] {
        match seat {
            Role::Judge => &[Thing::Moves, Thing::Amanah, Thing::Doc, Thing::Status, Thing::Referral],
            Role::Guild => &[Thing::Card, Thing::Roster, Thing::Covenant, Thing::Status, Thing::Members, Thing::Referral],
            Role::Verifier => &[Thing::Service],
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
        }
    }

    pub fn sends(self) -> bool {
        self != Thing::Members
    }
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
        Some(Shown { rows, sent, unquoted })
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

fn word_of(bytes: &[u8]) -> String {
    galeed::hexform::encode(&galeed::cryptox::keccak256(bytes))
}

#[derive(Clone, Debug, Default)]
struct Want {
    moves: Vec<String>,
    versions: Vec<String>,
    doc: Option<String>,
    status: Option<bool>,
    card: Option<(Option<String>, Option<String>, Option<String>)>,
    roster: Option<(Vec<String>, Option<Value>)>,
    covenant: Option<(u64, String)>,
    service: Option<Vec<String>>,
    members: Vec<(String, String)>,
    referral: Option<(u64, Vec<Noted>)>,
    declared: Option<Vec<Declared>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Declared {
    Terms(String, galeed_cli::v4::referral::Terms),
    Dues(String, galeed_cli::v4::referral::Dues),
}

impl Declared {
    fn id(&self) -> &str {
        match self {
            Declared::Terms(id, _) | Declared::Dues(id, _) => id,
        }
    }
}

pub fn carried_on(replaces: Option<&str>) -> bool {
    replaces.map(str::trim).is_none_or(str::is_empty)
}

pub fn guild_wants(i: &galeed_cli::v4::referral::Issued, first: u64, now: u64) -> Vec<Declared> {
    let mut out: Vec<Declared> = i.declarations.iter().filter(|p| p.item.chain_id == first && carried_on(p.item.replaces.as_deref()) && p.item.until >= now).map(|p| Declared::Terms(p.id.clone(), p.item.clone())).collect();
    if let Ok(Some(galeed_cli::v4::referral::Placed { item: Ok(d), id, .. })) = galeed_cli::v4::payrule::dues_current(i, None) {
        if d.chain_id == first && d.until >= now && d.bps > 0 {
            out.push(Declared::Dues(id.clone(), d.clone()));
        }
    }
    out
}

pub fn guild_lack(want: &[Declared], on: &galeed_cli::v4::referral::Issued) -> Vec<String> {
    let same_dues = |a: &galeed_cli::v4::referral::Dues, b: &galeed_cli::v4::referral::Dues| a.payout.eq_ignore_ascii_case(&b.payout) && a.bps == b.bps && a.from == b.from && a.until == b.until;
    want.iter()
        .filter(|w| match w {
            Declared::Terms(_, t) => !on.declarations.iter().any(|p| same_terms(&p.item, t)),
            Declared::Dues(_, d) => !on.dues.iter().any(|p| p.item.as_ref().is_ok_and(|x| same_dues(x, d))),
        })
        .map(|w| w.id().to_string())
        .collect()
}

fn guild_issued(seat: &Seat, w: &Wire) -> Result<galeed_cli::v4::referral::Issued, String> {
    let (net, eps) = net_of(w)?;
    crate::publish::referral::guild_issued_now(&net, &eps, w.chain_id, &w.registry.trim().to_ascii_lowercase(), &seat.me)
}

struct Read {
    logs: Result<galeed_roster::Logs, String>,
    held: Result<Vec<String>, String>,
    service: Result<Vec<String>, String>,
    members: Vec<(String, Result<String, String>)>,
    referral: Result<Vec<String>, String>,
    declared: Result<Vec<String>, String>,
}

impl Read {
    fn failed(e: &str, want: &Want) -> Read {
        Read { logs: Err(e.to_string()), held: Err(e.to_string()), service: Err(e.to_string()), members: want.members.iter().map(|(m, _)| (m.clone(), Err(e.to_string()))).collect(), referral: Err(e.to_string()), declared: Err(e.to_string()) }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    Declaration(galeed_cli::v4::referral::Terms, String),
    Client(galeed_cli::v4::referral::Client),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Noted {
    pub id: String,
    pub note: Note,
}

fn lower_id(id: &str) -> String {
    format!("0x{}", id.trim().trim_start_matches("0x").to_ascii_lowercase())
}

pub fn referral_notes(rows: &[crate::ledger::Row]) -> Vec<Noted> {
    use galeed_cli::v4::referral as rf;
    let mut out: Vec<(u64, Noted)> = Vec::new();
    for r in rows {
        let Some(body) = crate::publish::body_of(r, galeed::body::ANNOTATION) else { continue };
        let note = match rf::judge_note(&body) {
            Some(Ok(rf::JudgeNote::Declaration(t))) => {
                let own = body.get(galeed_cli::names::B_NOTE_MD).and_then(Value::as_str).and_then(|w| w.split_once("\n\n")).map(|(_, own)| own.to_string()).unwrap_or_default();
                Note::Declaration(t, own)
            }
            Some(Ok(rf::JudgeNote::Client(c))) => Note::Client(rf::Client { declaration: lower_id(&c.declaration), ..c }),
            _ => continue,
        };
        out.push((r.seq, Noted { id: lower_id(&r.entry_id), note }));
    }
    out.sort_by_key(|(seq, _)| *seq);
    out.into_iter().map(|(_, n)| n).collect()
}

fn same_terms(a: &galeed_cli::v4::referral::Terms, b: &galeed_cli::v4::referral::Terms) -> bool {
    a.broker.eq_ignore_ascii_case(&b.broker) && a.bps == b.bps && a.from == b.from && a.until == b.until && a.client_days == b.client_days && a.payout.eq_ignore_ascii_case(&b.payout)
}

fn terms_of<'a>(notes: &'a [Noted], id: &str) -> Option<&'a galeed_cli::v4::referral::Terms> {
    notes.iter().find_map(|n| match &n.note {
        Note::Declaration(t, _) if n.id == id => Some(t),
        _ => None,
    })
}

fn kept_on(notes: &[Noted], first: u64, now: u64) -> (Vec<&Noted>, Vec<&Noted>) {
    let decls: Vec<&Noted> = notes.iter().filter(|n| matches!(&n.note, Note::Declaration(t, _) if t.chain_id == first && carried_on(t.replaces.as_deref()) && t.until >= now)).collect();
    let clients: Vec<&Noted> = notes.iter().filter(|n| matches!(&n.note, Note::Client(c) if c.until >= now && decls.iter().any(|d| d.id == c.declaration))).collect();
    (decls, clients)
}

pub fn twins_of<'a>(notes: &'a [Noted], original: &str, chain: u64) -> Vec<&'a Noted> {
    let Some(want) = terms_of(notes, original) else { return Vec::new() };
    notes.iter().filter(|n| matches!(&n.note, Note::Declaration(t, _) if t.chain_id == chain && t.replaces.is_none() && same_terms(t, want))).collect()
}

fn client_twins<'a>(notes: &'a [Noted], twin: &str, client: &galeed_cli::v4::referral::Client) -> Vec<&'a Noted> {
    notes.iter().filter(|n| matches!(&n.note, Note::Client(c) if c.declaration == twin && c.client.eq_ignore_ascii_case(&client.client) && c.until >= client.until)).collect()
}

pub fn referral_ids_on(notes: &[Noted], first: u64, chain: u64, now: u64) -> Vec<String> {
    let (decls, clients) = kept_on(notes, first, now);
    let mut out: Vec<String> = Vec::new();
    for d in &decls {
        for t in twins_of(notes, &d.id, chain) {
            out.push(t.id.clone());
            for c in &clients {
                if let Note::Client(k) = &c.note {
                    if k.declaration == d.id {
                        out.extend(client_twins(notes, &t.id, k).into_iter().map(|n| n.id.clone()));
                    }
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

pub fn referral_lack(notes: &[Noted], first: u64, chain: u64, held: &[String], now: u64) -> Vec<String> {
    let (decls, clients) = kept_on(notes, first, now);
    let on = |id: &str| held.iter().any(|h| h.eq_ignore_ascii_case(id));
    let mut lack = Vec::new();
    let mut twin_of: Vec<(String, Option<String>)> = Vec::new();
    for d in &decls {
        let twins = twins_of(notes, &d.id, chain);
        let landed = twins.iter().find(|t| on(&t.id)).map(|t| t.id.clone());
        match (twins.first(), &landed) {
            (None, _) => lack.push(d.id.clone()),
            (Some(t), None) => lack.push(t.id.clone()),
            (Some(_), Some(_)) => {}
        }
        twin_of.push((d.id.clone(), landed));
    }
    for c in &clients {
        let Note::Client(k) = &c.note else { continue };
        match twin_of.iter().find(|(d, _)| *d == k.declaration).and_then(|(_, t)| t.clone()) {
            None => lack.push(c.id.clone()),
            Some(t) => {
                let twins = client_twins(notes, &t, k);
                match (twins.first(), twins.iter().any(|n| on(&n.id))) {
                    (None, _) => lack.push(c.id.clone()),
                    (Some(n), false) => lack.push(n.id.clone()),
                    (Some(_), true) => {}
                }
            }
        }
    }
    lack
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
    let mut r = Read { logs: Err(String::new()), held: Ok(Vec::new()), service: Ok(Vec::new()), members: Vec::new(), referral: Ok(Vec::new()), declared: Ok(Vec::new()) };
    let opened = net_of(w);
    let (net, eps) = match opened {
        Ok(x) => x,
        Err(e) => {
            return Read::failed(&e, want);
        }
    };
    if let (true, Some(said)) = (things.contains(&Thing::Referral), &want.declared) {
        r.declared = guild_issued(seat, w).map(|i| guild_lack(said, &i));
    }
    if let (true, Some((first, notes))) = (things.contains(&Thing::Referral), &want.referral) {
        let now = wall_now();
        let ids = referral_ids_on(notes, *first, w.chain_id, now);
        r.referral = held_on(seat, w, &ids).map(|held| referral_lack(notes, *first, w.chain_id, &held, now));
    }
    if things.iter().any(|t| matches!(t, Thing::Doc | Thing::Status | Thing::Card | Thing::Roster | Thing::Covenant)) {
        r.logs = galeed_cli::v4::identity_logs(&net, &eps, w.chain_id, &w.registry.trim().to_ascii_lowercase(), 0, std::slice::from_ref(&seat.me)).map(|(l, _)| l).map_err(|f| crate::roster::reason_of(&f));
    }
    if things.iter().any(|t| matches!(t, Thing::Moves | Thing::Amanah)) {
        let ids: Vec<String> = want.moves.iter().chain(want.versions.iter()).cloned().collect();
        r.held = held_on(seat, w, &ids);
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
            if want.moves.is_empty() {
                return None;
            }
            pick(&want.moves)
        }
        Thing::Amanah => {
            if want.versions.is_empty() {
                return None;
            }
            pick(&want.versions)
        }
        Thing::Doc => {
            let doc = want.doc.as_ref()?;
            match logs() {
                Err(h) => h,
                Ok(l) => held(l.candidate_of(me, galeed_roster::Kind::Judge).map(|p| p.word.eq_ignore_ascii_case(doc))),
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
        Thing::Referral if want.declared.is_some() => {
            if want.declared.as_ref()?.is_empty() {
                return None;
            }
            match &read.declared {
                Err(e) => Have::Unread(e.clone()),
                Ok(lack) if lack.is_empty() => Have::In,
                Ok(lack) => Have::Lack(lack.clone()),
            }
        }
        Thing::Referral => {
            let (first, notes) = want.referral.as_ref()?;
            if kept_on(notes, *first, wall_now()).0.is_empty() {
                return None;
            }
            match &read.referral {
                Err(e) => Have::Unread(e.clone()),
                Ok(lack) if lack.is_empty() => Have::In,
                Ok(lack) => Have::Lack(lack.clone()),
            }
        }
    })
}

fn want_of(seat: &Seat, first: &Wire, things: &[Thing]) -> Result<Want, String> {
    let rows = seat.ledger();
    let mut want = Want::default();
    if things.contains(&Thing::Moves) {
        want.moves = moves(&rows);
    }
    if things.contains(&Thing::Amanah) {
        want.versions = versions(&rows);
    }
    if things.contains(&Thing::Doc) {
        want.doc = doc_bytes(&seat.data, &seat.account).map(|b| word_of(&b));
    }
    let guild_said = seat.role == Role::Guild && things.contains(&Thing::Referral);
    if things.contains(&Thing::Referral) && !guild_said {
        want.referral = Some((first.chain_id, referral_notes(&rows)));
    }
    if guild_said {
        want.declared = Some(guild_wants(&guild_issued(seat, first)?, first.chain_id, wall_now()));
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
    let unread_all = |why: &str| Shown { rows: chains.iter().flat_map(|c| things.iter().map(move |t| Row { chain: *c, thing: *t, have: Have::Unread(why.to_string()) })).collect(), sent: Vec::new(), unquoted: unquoted_on(seat, chains) };
    let Some(first_line) = seat.line(first) else { return unread_all(R_NO_NODE) };
    let want = match want_of(seat, &first_line, &things) {
        Ok(w) => w,
        Err(e) => {
            let local: Vec<Thing> = things.iter().copied().filter(|t| matches!(t, Thing::Moves | Thing::Amanah | Thing::Doc) || (*t == Thing::Referral && seat.role != Role::Guild)).collect();
            let mut s = unread_all(&e);
            if !local.is_empty() {
                s.rows.retain(|r| !local.contains(&r.thing));
                s.rows.extend(check_on(seat, chains, &local).rows);
            }
            return s;
        }
    };
    let reads: Vec<(u64, Read)> = std::thread::scope(|sc| {
        let hands: Vec<(u64, std::thread::ScopedJoinHandle<Read>)> = chains
            .iter()
            .map(|c| {
                let (c, want, things) = (*c, &want, &things);
                (c, sc.spawn(move || match seat.line(c) {
                    Some(w) => read_on(seat, &w, things, want),
                    None => Read::failed(R_NO_NODE, want),
                }))
            })
            .collect();
        hands.into_iter().map(|(c, h)| (c, h.join().unwrap_or_else(|_| Read::failed(R_NOT_SENT, &want)))).collect()
    });
    let mut rows = Vec::new();
    for (c, read) in &reads {
        for t in &things {
            let shared = matches!(t, Thing::Status | Thing::Card | Thing::Roster | Thing::Covenant | Thing::Service | Thing::Members | Thing::Referral);
            if shared && *c == first {
                continue;
            }
            if let Some(have) = judged(*t, &want, read, &seat.me) {
                rows.push(Row { chain: *c, thing: *t, have });
            }
        }
    }
    Shown { rows, sent: Vec::new(), unquoted: unquoted_on(seat, chains) }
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
        Thing::Moves | Thing::Amanah => {
            let ids = match &row.have {
                Have::Lack(ids) => ids.clone(),
                _ => Vec::new(),
            };
            let mut last = Step { ok: true, says: String::new(), entry_id: String::new() };
            for id in ids {
                let (s, _) = crate::publish::anchor(&seat.data, &seat.account, &key, &w, &id);
                if !s.ok {
                    return s;
                }
                last = s;
            }
            last
        }
        Thing::Doc => match doc_bytes(&seat.data, &seat.account) {
            Some(doc) => crate::publish::register(&seat.data, &seat.account, &key, &w, &doc),
            None => bad(crate::publish::R_NO_VERSION),
        },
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
            Have::Lack(ids) if seat.role == Role::Guild => declared_fix(seat, &key, &w, first_line.as_ref(), ids),
            Have::Lack(ids) => referral_fix(seat, signer, &key, &w, ids),
            _ => Step { ok: true, says: String::new(), entry_id: String::new() },
        },
    }
}

enum Asked {
    Terms(crate::publish::referral::DeclarationAsk),
    Dues(crate::publish::referral::DuesAsk),
}

fn asked_of(d: &Declared, issued: &galeed_cli::v4::referral::Issued) -> Asked {
    use crate::publish::referral::{DeclarationAsk, DuesAsk};
    let note = |id: &str| issued.notes.iter().find(|(i, _)| i.eq_ignore_ascii_case(id)).map(|(_, n)| n.clone()).unwrap_or_default();
    match d {
        Declared::Terms(id, t) => Asked::Terms(DeclarationAsk { broker: t.broker.clone(), share_bps: Some(t.bps), payout: t.payout.clone(), from: Some(t.from), until: Some(t.until), client_days: Some(t.client_days), note_md: note(id), ..DeclarationAsk::default() }),
        Declared::Dues(id, x) => Asked::Dues(DuesAsk { payout: x.payout.clone(), dues_bps: Some(x.bps), from: Some(x.from), until: Some(x.until), note_md: note(id), ..DuesAsk::default() }),
    }
}

fn asked_doc(a: &Asked, at: &str, now: u64, chain: u64) -> Option<Vec<u8>> {
    use crate::publish::referral as rr;
    let none = galeed_cli::v4::referral::Issued::default();
    match a {
        Asked::Terms(a) => rr::terms_of(a, chain, now, &none).and_then(|t| rr::guild_declaration_doc(at, now, &t, a)).ok(),
        Asked::Dues(a) => rr::dues_of(a, chain, now, &none).and_then(|d| rr::guild_dues_doc(at, now, &d, a)).ok(),
    }
}

fn declared_fix(seat: &Seat, key: &galeed::cryptox::Privkey, w: &Wire, first: Option<&Wire>, ids: &[String]) -> Step {
    use crate::publish::referral::{guild_declare, guild_dues_declare};
    let bad = |says: &str| Step { ok: false, says: says.to_string(), entry_id: String::new() };
    let Some(f) = first else { return bad(R_NO_NODE) };
    let issued = match guild_issued(seat, f) {
        Ok(i) => i,
        Err(e) => return bad(&e),
    };
    let mut last = Step { ok: true, says: String::new(), entry_id: String::new() };
    for d in guild_wants(&issued, f.chain_id, wall_now()).iter().filter(|d| ids.iter().any(|i| i.eq_ignore_ascii_case(d.id()))) {
        let sent = match asked_of(d, &issued) {
            Asked::Terms(a) => guild_declare(&seat.data, &seat.account, key, w, &a),
            Asked::Dues(a) => guild_dues_declare(&seat.data, &seat.account, key, w, &a),
        };
        if !sent.step.ok {
            return sent.step;
        }
        last = sent.step;
    }
    last
}

fn referral_fix(seat: &Seat, signer: &crate::account::Signer, key: &galeed::cryptox::Privkey, w: &Wire, ids: &[String]) -> Step {
    use crate::publish::referral::{add_client, declare, ClientAsk, DeclarationAsk};
    let mut last = Step { ok: true, says: String::new(), entry_id: String::new() };
    for id in ids {
        let notes = referral_notes(&seat.ledger());
        let Some(n) = notes.iter().find(|n| n.id == *id) else { continue };
        let step = match &n.note {
            Note::Declaration(t, _) if t.chain_id == w.chain_id => crate::publish::anchor(&seat.data, &seat.account, key, w, id).0,
            Note::Declaration(t, own) => {
                let ask = DeclarationAsk { broker: t.broker.clone(), share_bps: Some(t.bps), payout: t.payout.clone(), from: Some(t.from), until: Some(t.until), client_days: Some(t.client_days), note_md: own.clone(), ..DeclarationAsk::default() };
                declare(&seat.data, signer, w, &ask).step
            }
            Note::Client(c) if terms_of(&notes, &c.declaration).is_some_and(|t| t.chain_id == w.chain_id) => crate::publish::anchor(&seat.data, &seat.account, key, w, id).0,
            Note::Client(c) => {
                let held = |d: &str| held_on(seat, w, &[d.to_string()]).is_ok_and(|h| !h.is_empty());
                let Some(twin) = twins_of(&notes, &c.declaration, w.chain_id).into_iter().find(|t| held(&t.id)).map(|t| t.id.clone()) else { return Step { ok: false, says: R_NOT_SENT.to_string(), entry_id: String::new() } };
                let ask = |until: Option<u64>| ClientAsk { declaration: twin.clone(), client: c.client.clone(), until, strict: false };
                let sent = add_client(&seat.data, signer, w, &ask(Some(c.until)));
                if !sent.step.ok && sent.step.says.starts_with(galeed_cli::names::R_REFERRAL_TERM) {
                    add_client(&seat.data, signer, w, &ask(None)).step
                } else {
                    sent.step
                }
            }
        };
        if !step.ok {
            return step;
        }
        last = step;
    }
    last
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


pub fn follow(data: &Path, signer: &crate::account::Signer, role: Role, thing: Thing, now: u64) -> Vec<(u64, crate::moves::Carried)> {
    use crate::moves::Carried;
    let seat = Seat::of(data, signer.key(), role);
    let set = seat.set();
    if set.len() < 2 {
        return Vec::new();
    }
    let shown = fix(&seat, signer, None, &[thing], now);
    set.iter()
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
        .collect()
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
    Todo,
    Failed(String),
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
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked {
    pub pre: Vec<(Pre, Result<(), String>)>,
    pub nodes: usize,
    pub gas: Option<u128>,
}

impl Plan {
    pub fn ready(&self) -> bool {
        self.pre.iter().all(|(_, r)| r.is_ok())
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
}

impl Carry {
    pub fn new(record: Chain, role: Role) -> Carry {
        Carry { record, role, plan: None, legs: Leg::of(role).iter().map(|l| (*l, LegState::Todo)).collect(), running: false, asked: false, said: None }
    }

    pub fn started(&self) -> bool {
        self.legs.iter().any(|(_, s)| *s == LegState::Done) || self.legs.iter().any(|(_, s)| matches!(s, LegState::Failed(_)))
    }

    pub fn done(&self) -> bool {
        self.legs.iter().all(|(_, s)| *s == LegState::Done)
    }

    pub fn unfinished(&self) -> bool {
        self.legs.iter().any(|(_, s)| *s != LegState::Done)
    }

    pub fn stopped(&self) -> Option<(Leg, &str)> {
        self.legs.iter().find_map(|(l, s)| match s {
            LegState::Failed(w) => Some((*l, w.as_str())),
            _ => None,
        })
    }
}

fn pending(seat: &Seat, chain: u64) -> Option<Chain> {
    seat.settings()?.chain(chain).cloned()
}

fn keep_watch(seat: &Seat, record: &Chain) -> Result<(), String> {
    let home = seat.home().ok_or_else(|| R_NO_HOME.to_string())?;
    let mut s = crate::settings::Settings::read(&home).map_err(|f| f.said().to_string())?;
    if s.chain(record.chain_id).is_some() {
        return Ok(());
    }
    s.put_chain(Chain { standing: Standing::Watch, ..record.clone() });
    s.write(&home).map_err(|f| f.said().to_string())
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

pub fn precheck(seat: &Seat, record: &Chain, contracts: Option<&crate::own::Verdicts>) -> Checked {
    let set = seat.set();
    let mut out = Vec::new();
    let nodes: Vec<String> = record.nodes.clone();
    let checked = match contracts {
        Some(v) => v.clone(),
        None => crate::own::check_contracts(record, &nodes),
    };
    out.push((Pre::Contracts, match crate::own::said_of(&checked) {
        Some((_, w)) => Err(crate::lang::with_detail(R_CONTRACTS, w)),
        None => Ok(()),
    }));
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
    net.plan_fees(&eps, w.chain_id, sender, &to, &data, &mut weakest).map(|(_, f)| f.cap_wei()).map_err(|f| crate::publish::says_of(&f))
}

fn word20(s: &str) -> Option<[u8; 20]> {
    galeed::hexform::decode(s.trim()).and_then(|b| <[u8; 20]>::try_from(b).ok())
}

pub struct Moved {
    pub body: Value,
    pub left: Vec<String>,
    pub quotes_left: Vec<crate::amanah::LeftQuote>,
}

const ITEMS: [&str; 2] = [crate::amanah::member::VENUES, crate::amanah::member::STANDARDS];

fn venues_on(w: &Wire, body: &Value, to: u64) -> Moved {
    let mut body = body.clone();
    let mut left = Vec::new();
    let mut quotes_left = Vec::new();
    let mut carried: Vec<(String, String, Option<String>)> = Vec::new();
    if let Value::Obj(m) = &mut body {
        for key in ITEMS {
            let Some((_, Value::Arr(items))) = m.iter_mut().find(|(k, _)| k == key) else { continue };
            let have: Vec<(u64, String)> = items.iter().filter_map(|i| Some((int_of(i, "chainId")?, i.get("contract").and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase()))).collect();
            let mut more = Vec::new();
            for i in items.iter() {
                let Some(chain) = int_of(i, "chainId") else { continue };
                if chain == to {
                    continue;
                }
                let contract = i.get("contract").and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
                let code = i.get("codeHash").and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
                if have.iter().any(|(c, a)| *c == to && *a == contract) || more.iter().any(|x: &Value| x.get("contract").and_then(Value::as_str).is_some_and(|a| a.eq_ignore_ascii_case(&contract)) && x.get("codeHash").and_then(Value::as_str).is_some_and(|h| h.eq_ignore_ascii_case(&code))) {
                    continue;
                }
                let here = if key == crate::amanah::member::STANDARDS {
                    crate::amanah::kinds::preset_for(chain, &code).and_then(|p| p.on(to)).map(|(h, b)| (h.to_string(), b))
                } else {
                    match crate::publish::venue_code_at(w, &contract) {
                        Ok(Some(h)) if h.eq_ignore_ascii_case(&code) => Some((code.clone(), 0)),
                        _ => None,
                    }
                };
                match here {
                    Some((code_to, from)) => {
                        let mut copy = i.clone();
                        if let Value::Obj(c) = &mut copy {
                            for (k, v) in c.iter_mut() {
                                if k == "chainId" {
                                    *v = Value::Int(to);
                                }
                                if k == "fromBlock" && key == crate::amanah::member::STANDARDS {
                                    *v = Value::Int(from);
                                }
                                if k == "codeHash" && key == crate::amanah::member::STANDARDS {
                                    *v = Value::Str(code_to.clone());
                                }
                            }
                        }
                        let typed = if key == crate::amanah::member::STANDARDS { crate::amanah::kinds::preset_for(chain, &code).map(|p| p.quote_type.clone()) } else { crate::publish::read_type_strings(w, &contract).ok().map(|(qt, _)| qt) };
                        carried.push(if contract.is_empty() { (code.clone(), code_to.clone(), typed) } else { (contract.clone(), contract.clone(), typed) });
                        more.push(copy);
                    }
                    None => left.push(if contract.is_empty() { code } else { contract }),
                }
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
                match crate::amanah::carry_quote(&quote, to, id_to).map(|r| r.and_then(|c| c.encode().map(|b| (c.key, b)).map_err(|_| unread()))) {
                    Some(Ok((key, bytes))) => {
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
    left.sort();
    left.dedup();
    Moved { body, left, quotes_left }
}

fn int_of(v: &Value, k: &str) -> Option<u64> {
    match v.get(k) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    }
}

fn latest_version(rows: &[crate::ledger::Row]) -> Option<crate::amanah::Version> {
    crate::amanah::versions(rows).into_iter().max_by_key(|v| v.seq)
}

fn carries_to(body: &Value, to: u64) -> bool {
    ITEMS.iter().any(|k| match body.get(k) {
        Some(Value::Arr(a)) => a.iter().any(|i| int_of(i, "chainId") == Some(to)),
        _ => false,
    })
}

fn wants_version(seat: &Seat, w: &Wire) -> Option<Moved> {
    let latest = latest_version(&seat.ledger())?;
    if carries_to(&latest.body, w.chain_id) {
        return None;
    }
    let moved = venues_on(w, &latest.body, w.chain_id);
    carries_to(&moved.body, w.chain_id).then_some(moved)
}

pub fn not_carried(seat: &Seat, w: &Wire) -> (Vec<String>, Vec<crate::amanah::LeftQuote>) {
    match latest_version(&seat.ledger()) {
        Some(latest) => {
            let m = venues_on(w, &latest.body, w.chain_id);
            (m.left, m.quotes_left)
        }
        None => (Vec::new(), Vec::new()),
    }
}

pub fn plan(seat: &Seat, record: &Chain, contracts: Option<&crate::own::Verdicts>) -> Plan {
    let Checked { pre, nodes, gas } = precheck(seat, record, contracts);
    let mut fees = Vec::new();
    let mut left = Vec::new();
    let mut quotes_left = Vec::new();
    let Some(w) = crate::endpoints::record_line(record) else { return Plan { pre, nodes, gas, fees, left, quotes_left } };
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
                Have::Lack(ids) => ids.clone(),
                _ => Vec::new(),
            })).unwrap_or(mv);
            if !missing.is_empty() {
                fees.push(Fee { chain: record.chain_id, leg: Leg::Moves, count: missing.len(), wei: anchor_fee(&w, &missing) });
            }
            let latest = latest_version(&rows);
            let fresh = wants_version(seat, &w);
            (left, quotes_left) = not_carried(seat, &w);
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
            if let Some(doc) = doc_bytes(&seat.data, &seat.account) {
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
            let notes = referral_notes(&rows);
            let owed = referral_lack(&notes, set.first().copied().unwrap_or(0), record.chain_id, &[], wall_now());
            if !owed.is_empty() {
                fees.push(Fee { chain: record.chain_id, leg: Leg::Referral, count: owed.len(), wei: anchor_fee(&w, &owed) });
            }
        }
        Role::Guild => {
            let first_logs = set.first().and_then(|c| seat.line(*c)).and_then(|f| net_of(&f).ok().and_then(|(net, eps)| galeed_cli::v4::identity_logs(&net, &eps, f.chain_id, &f.registry.trim().to_ascii_lowercase(), 0, std::slice::from_ref(&seat.me)).ok()).map(|(l, _)| l));
            for (leg, kind) in [(Leg::Card, galeed_roster::Kind::Guildcard), (Leg::Roster, galeed_roster::Kind::Roster), (Leg::Covenant, galeed_roster::Kind::Guildamanah)] {
                let Some(doc) = first_logs.as_ref().and_then(|l| l.candidate_of(&seat.me, kind)).map(|p| p.document.clone()) else { continue };
                if leg.thing().is_some_and(lacking) {
                    fees.push(Fee { chain: record.chain_id, leg, count: 1, wei: fee_of(&w, &sender, galeed_anchor::tx::Call::Publish { registry, document: doc }) });
                }
            }
            if lacking(Thing::Status) && check.is_some() {
                fees.push(Fee { chain: record.chain_id, leg: Leg::Status, count: 1, wei: fee_of(&w, &sender, galeed_anchor::tx::Call::SetStatus { active: false, registry }) });
            }
            if lacking(Thing::Referral) {
                let lack: Option<Vec<String>> = check.as_ref().and_then(|c| c.rows.iter().find(|r| r.thing == Thing::Referral)).and_then(|r| match &r.have {
                    Have::Lack(ids) => Some(ids.clone()),
                    _ => None,
                });
                let first = set.first().and_then(|c| seat.line(*c));
                if let Some(issued) = first.as_ref().and_then(|f| guild_issued(seat, f).ok()) {
                    let now = wall_now();
                    let at = crate::roster::on_chain(&seat.data, &seat.account, None).map(|a| crate::roster::written_address(&a)).unwrap_or_else(|_| seat.me.clone());
                    let first_chain = first.as_ref().map_or(0, |f| f.chain_id);
                    let docs: Vec<Vec<u8>> = guild_wants(&issued, first_chain, now).iter().filter(|d| lack.as_ref().is_none_or(|ids| ids.iter().any(|i| i.eq_ignore_ascii_case(d.id())))).filter_map(|d| asked_doc(&asked_of(d, &issued), &at, now, record.chain_id)).collect();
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
    Plan { pre, nodes, gas, fees, left, quotes_left }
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
        Err(e) => return Shown { rows: things.iter().map(|t| Row { chain: record.chain_id, thing: *t, have: Have::Unread(e.clone()) }).collect(), sent: Vec::new(), unquoted: Vec::new() },
    };
    let read = read_on(seat, &w, things, &want);
    Shown { rows: things.iter().filter_map(|t| judged(*t, &want, &read, &seat.me).map(|have| Row { chain: record.chain_id, thing: *t, have })).collect(), sent: Vec::new(), unquoted: Vec::new() }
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

pub fn doc_over(data: &Path, account: &str, judge: &str, chains: &[u64], entry_id: &str, card: &crate::amanah::Card) -> Result<Vec<u8>, String> {
    let (basis, issued) = basis_over(data, account, chains)?;
    let doc = crate::amanah::judge_doc(judge, issued, entry_id, account, basis, card).map_err(|t| t.name().to_string())?;
    crate::amanah::keep_doc(data, account, entry_id, &doc)?;
    Ok(doc)
}

fn doc_now(seat: &Seat, signer: &crate::account::Signer, chains: &[u64]) -> Result<(), String> {
    let latest = latest_version(&seat.ledger()).ok_or_else(|| crate::publish::R_NO_VERSION.to_string())?;
    let card = crate::amanah::Card::read(&seat.data, &seat.account);
    doc_over(&seat.data, &seat.account, signer.key(), chains, &latest.entry_id, &card).map(|_| ())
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

fn leg_now(seat: &Seat, record: &Chain, leg: Leg) -> LegState {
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
                return LegState::Done;
            }
            if !doc_lists(seat, &all) {
                return LegState::Todo;
            }
            let rows = check_on(seat, &all, &[Thing::Doc]);
            if rows.rows.iter().all(|r| r.have == Have::In) { LegState::Done } else { LegState::Todo }
        }
        Leg::Amanah => {
            let Some(w) = seat.line(chain) else { return LegState::Todo };
            if wants_version(seat, &w).is_some() {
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

pub fn legs_now(seat: &Seat, record: &Chain) -> Vec<(Leg, LegState)> {
    Leg::of(seat.role).iter().map(|l| (*l, leg_now(seat, record, *l))).collect()
}

fn run_leg(seat: &Seat, signer: &crate::account::Signer, record: &Chain, leg: Leg, now: u64) -> Step {
    let ok = Step { ok: true, says: String::new(), entry_id: String::new() };
    let chain = record.chain_id;
    match leg {
        Leg::Set => match promote(seat, chain) {
            Ok(()) => ok,
            Err(e) => Step { ok: false, says: e, entry_id: String::new() },
        },
        Leg::Amanah => {
            let Some(w) = seat.line(chain) else { return Step { ok: false, says: R_NO_NODE.to_string(), entry_id: String::new() } };
            if let Some(moved) = wants_version(seat, &w) {
                let minted = mint_version(seat, signer, moved.body);
                if !minted.ok {
                    return minted;
                }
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
            if doc_bytes(&seat.data, &seat.account).is_some() && !doc_lists(seat, &all) {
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

pub fn carry(seat: &Seat, signer: &crate::account::Signer, record: &Chain, now: u64) -> Vec<(Leg, LegState)> {
    if let Err(e) = keep_watch(seat, record) {
        return Leg::of(seat.role).iter().map(|l| (*l, LegState::Failed(e.clone()))).collect();
    }
    let record = pending(seat, record.chain_id).unwrap_or_else(|| record.clone());
    let mut out = Vec::new();
    let mut stopped = None;
    for leg in Leg::of(seat.role) {
        if let Some(why) = &stopped {
            out.push((*leg, LegState::Failed(String::clone(why))));
            continue;
        }
        if leg_now(seat, &record, *leg) == LegState::Done {
            out.push((*leg, LegState::Done));
            continue;
        }
        let s = run_leg(seat, signer, &record, *leg, now);
        if s.ok && leg_now(seat, &record, *leg) == LegState::Done {
            out.push((*leg, LegState::Done));
        } else {
            let why = if s.ok { leg_unread(seat, &record, *leg).unwrap_or_else(|| R_NOT_SENT.to_string()) } else { s.says };
            out.push((*leg, LegState::Failed(why.clone())));
            stopped = Some(why);
        }
    }
    out
}

pub fn legs_face(legs: &[(Leg, LegState)]) -> Value {
    Value::Arr(
        legs.iter()
            .map(|(l, s)| {
                let mut m = vec![("step".to_string(), Value::Str(l.word().to_string())), ("state".to_string(), Value::Str(match s {
                    LegState::Done => "done",
                    LegState::Todo => "todo",
                    LegState::Failed(_) => "stopped",
                }.to_string()))];
                if let LegState::Failed(w) = s {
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
                    "done" => LegState::Done,
                    "todo" => LegState::Todo,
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
        ("notCarried".to_string(), Value::Arr(p.left.iter().map(|x| Value::Str(x.clone())).collect())),
        (QUOTES_NOT_CARRIED.to_string(), Value::Arr(p.quotes_left.iter().map(left_quote_face).collect())),
        ("sends".to_string(), Value::Int(count as u64)),
        ("wei".to_string(), Value::Str(wei.to_string())),
        ("unread".to_string(), Value::Int(unread as u64)),
    ])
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
    v.get("pre")?;
    let nodes = int_of(v, "nodes").unwrap_or(0) as usize;
    let gas = text(v, "gas").and_then(|g| g.parse::<u128>().ok());
    Some(Plan { pre, nodes, gas, fees, left, quotes_left })
}

pub fn carried_chain(chains: &[Chain], chain: u64) -> Option<&Chain> {
    chains.iter().find(|c| c.chain_id == chain)
}

pub fn half_added(s: &crate::settings::Settings) -> Option<&Chain> {
    s.chains.iter().find(|c| c.standing == Standing::Watch)
}

pub fn carry_job(seat: &Seat, signer: &crate::account::Signer, record: &Chain, now: u64) -> (bool, String, Value) {
    let face = |legs: &[(Leg, LegState)], plan: Option<&Plan>| {
        let mut m = vec![("chain".to_string(), Value::Int(record.chain_id)), ("steps".to_string(), legs_face(legs)), ("done".to_string(), Value::Bool(!legs.is_empty() && legs.iter().all(|(_, s)| *s == LegState::Done)))];
        if let Some(p) = plan {
            m.push(("plan".to_string(), plan_face(p)));
        }
        Value::Obj(m)
    };
    let Some(s) = seat.settings() else { return (false, R_NO_HOME.to_string(), face(&[], None)) };
    if s.test_mode() {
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
    let record = held.clone().unwrap_or_else(|| record.clone());
    if held.as_ref().is_some_and(|c| c.standing.anchors()) {
        let legs = legs_now(seat, &record);
        if legs.iter().all(|(_, s)| *s == LegState::Done) {
            return (false, R_LISTED.to_string(), face(&legs, None));
        }
    }
    let mut planned = None;
    if held.is_none() {
        let p = plan(seat, &record, None);
        if let Some((_, Err(why))) = p.pre.iter().find(|(_, r)| r.is_err()) {
            return (false, why.clone(), face(&[], Some(&p)));
        }
        planned = Some(p);
    }
    let legs = carry(seat, signer, &record, now);
    match legs.iter().find_map(|(_, s)| match s {
        LegState::Failed(w) => Some(w.clone()),
        _ => None,
    }) {
        Some(why) => (false, why, face(&legs, planned.as_ref())),
        None => (true, String::new(), face(&legs, planned.as_ref())),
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
        let moved = venues_on(&w, &body, 10);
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
        let moved = venues_on(&w, &body, 10);
        assert_eq!(moved.left, vec!["0x00000000000000000000000000000000000000000000000000000000000000aa".to_string()]);
        assert!(!carries_to(&moved.body, 10));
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
    fn the_confirm_cards_fees_and_the_steps_read_back_and_a_fee_not_read_is_counted_apart() {
        let p = Plan {
            pre: vec![(Pre::Gas, Err(R_NO_GAS.into())), (Pre::Nodes, Ok(()))],
            nodes: 2,
            gas: Some(0),
            fees: vec![Fee { chain: 10, leg: Leg::Moves, count: 2, wei: Ok(40) }, Fee { chain: 1, leg: Leg::Doc, count: 1, wei: Err("cases.chain-unread".into()) }],
            left: vec!["0xcc".into()],
            quotes_left: vec![crate::amanah::LeftQuote { chain: 10, key: "1:0xcc:0xee".into(), token: "0xee".into() }],
        };
        let face = plan_face(&p);
        assert_eq!(face.get(QUOTES_NOT_CARRIED).and_then(|q| if let Value::Arr(a) = q { a.first() } else { None }).and_then(|x| x.get("then")).and_then(Value::as_str), Some("token-add --chain 10; amanah-publish --draft"), "去处点名两枚动词");
        let back = plan_of(&face).unwrap();
        assert_eq!(back, p);
        assert_eq!(back.total(), (3, 40, 1));
        assert!(!back.ready());
        let legs = vec![(Leg::Moves, LegState::Done), (Leg::Amanah, LegState::Failed("align.no-gas".into())), (Leg::Set, LegState::Todo)];
        assert_eq!(legs_of(&legs_face(&legs)), legs);
    }

    #[test]
    fn each_seat_aligns_its_own_closed_set_and_carries_it_in_its_own_order() {
        assert_eq!(Thing::of(Role::Judge), &[Thing::Moves, Thing::Amanah, Thing::Doc, Thing::Status, Thing::Referral]);
        assert_eq!(Thing::of(Role::Guild), &[Thing::Card, Thing::Roster, Thing::Covenant, Thing::Status, Thing::Members, Thing::Referral]);
        assert_eq!(Thing::of(Role::Verifier), &[Thing::Service]);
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
    use galeed_cli::v4::referral::{Client, Terms};

    fn decl(id: &str, chain: u64, until: u64) -> Noted {
        Noted { id: id.into(), note: Note::Declaration(Terms { chain_id: chain, broker: "0xb1".into(), bps: 1000, from: 10, until, client_days: 30, payout: "0xp1".into(), replaces: None, consent_tx: None }, String::new()) }
    }

    fn client(id: &str, of: &str, until: u64) -> Noted {
        Noted { id: id.into(), note: Note::Client(Client { declaration: of.into(), client: "0xc1".into(), until }) }
    }

    #[test]
    fn each_chain_wants_the_first_chains_declarations_and_client_notes_again_with_its_own_chain_id() {
        let first = vec![decl("0xd1", 1, 900), client("0xn1", "0xd1", 800)];
        assert_eq!(referral_lack(&first, 1, 10, &[], 100), vec!["0xd1".to_string(), "0xn1".to_string()], "nothing on 10 yet: the declaration, then its note");
        let minted = [first.clone(), vec![decl("0xd2", 10, 900)]].concat();
        assert_eq!(referral_lack(&minted, 1, 10, &[], 100), vec!["0xd2".to_string(), "0xn1".to_string()], "minted on 10 but not anchored there: anchor it");
        assert_eq!(referral_lack(&minted, 1, 10, &["0xd2".to_string()], 100), vec!["0xn1".to_string()], "anchored on 10: the note is owed");
        let noted = [minted.clone(), vec![client("0xn2", "0xd2", 801)]].concat();
        assert_eq!(referral_lack(&noted, 1, 10, &["0xd2".to_string()], 100), vec!["0xn2".to_string()]);
        assert!(referral_lack(&noted, 1, 10, &["0xd2".to_string(), "0xn2".to_string()], 100).is_empty(), "both on 10: aligned");
        assert_eq!(referral_ids_on(&noted, 1, 10, 100), vec!["0xd2".to_string(), "0xn2".to_string()], "only the twins on 10 are asked of 10");
    }

    #[test]
    fn a_lapsed_declaration_a_replacing_one_and_a_twin_with_other_terms_are_not_wanted_or_not_counted() {
        let lapsed = vec![decl("0xd1", 1, 50), client("0xn1", "0xd1", 40)];
        assert!(referral_lack(&lapsed, 1, 10, &[], 100).is_empty(), "out of term: not carried");
        let mut replacing = decl("0xd3", 1, 900);
        if let Note::Declaration(t, _) = &mut replacing.note {
            t.replaces = Some("0xd1".into());
            t.consent_tx = Some("0xtx".into());
        }
        assert!(referral_lack(&[replacing], 1, 10, &[], 100).is_empty(), "a replacement rests on the broker's consent on its own chain: not copied");
        let mut other = decl("0xd2", 10, 900);
        if let Note::Declaration(t, _) = &mut other.note {
            t.bps = 2000;
        }
        assert_eq!(referral_lack(&[decl("0xd1", 1, 900), other], 1, 10, &["0xd2".to_string()], 100), vec!["0xd1".to_string()], "other terms are not its twin");
    }

    #[test]
    fn the_judges_set_and_legs_carry_the_referral_step_last() {
        assert_eq!(Thing::of(Role::Judge).last(), Some(&Thing::Referral));
        assert_eq!(Leg::of(Role::Judge).last(), Some(&Leg::Referral));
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
        let (ok, why, _) = super::carry_job(&seat, &signer, &galeed_seal::ground::Chain::new(424_263, galeed_seal::ground::Standing::Watch, registry.0, 0), 0);
        assert!(!ok);
        assert_eq!(why, crate::lang::with_detail(super::R_CARRY_OTHER, 424_262), "the command line answers what the window answers");
        assert_eq!(crate::lang::Key::of_refusal(super::R_CARRY_OTHER), Some(crate::lang::Key::CarryOther));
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
            let want: Vec<(u64, super::Thing)> = chains.iter().flat_map(|c| super::Thing::of(s.role).iter().map(move |t| (*c, *t))).collect();
            let got: Vec<(u64, super::Thing)> = shown.rows.iter().map(|r| (r.chain, r.thing)).collect();
            assert_eq!(got, want, "{seat}: one row per chain and thing");
            assert!(shown.rows.iter().all(|r| matches!(r.have, super::Have::Unread(_))), "{seat}: every row unread: {:?}", shown.rows);
        }
    }

    #[test]
    fn a_follow_names_each_added_chain_it_could_not_send_on() {
        let (_turn, d, me) = two_dead_chains("verifier", 0x64);
        let registry = crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address");
        let home = crate::endpoints::family_home(&d, &crate::account::root_of(&d, &me)).expect("the seat's home");
        crate::settings::Settings::amend(&home, |s| s.put_chain(galeed_seal::ground::Chain::new(424_265, galeed_seal::ground::Standing::Earlier, registry.0, 0))).expect("a chain with no node");
        let signer = crate::account::Signer::of(&d, &me);
        let got = super::follow(&d, &signer, crate::roles::Role::Verifier, super::Thing::Service, 0);
        let chains: Vec<u64> = got.iter().map(|(c, _)| *c).collect();
        assert_eq!(chains, vec![424_264, 424_265], "each added chain, the first one left out: {got:?}");
        assert!(got.iter().all(|(_, c)| matches!(c, crate::moves::Carried::Owed(_))), "a node that refuses and no node at all are both owed: {got:?}");
        assert!(got.iter().all(|(_, c)| matches!(c, crate::moves::Carried::Owed(w) if !w.is_empty())), "each owed with its why: {got:?}");
    }

    #[test]
    fn a_one_chain_home_follows_nowhere() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x65; 16], "verifier");
        let signer = crate::account::Signer::of(&d, &me);
        assert!(super::follow(&d, &signer, crate::roles::Role::Verifier, super::Thing::Service, 0).is_empty());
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
mod guild_declared_tests {
    use galeed_cli::v4::referral::{Dues, Issued, Placed, Terms};

    fn placed<T>(item: T, id: &str) -> Placed<T> {
        Placed { item, id: id.to_string(), block: 5, order: 0, at: None, tx: None }
    }

    fn terms(chain: u64) -> Terms {
        Terms { chain_id: chain, broker: "0x00000000000000000000000000000000000000b1".into(), bps: 500, from: 10, until: 4_000_000_000, client_days: 30, payout: "0x00000000000000000000000000000000000000c1".into(), replaces: None, consent_tx: None }
    }

    fn dues(chain: u64) -> Dues {
        Dues { chain_id: chain, payout: "0x00000000000000000000000000000000000000c1".into(), bps: 100, from: 10, until: 4_000_000_000 }
    }

    #[test]
    fn a_guilds_live_declaration_and_dues_on_the_first_chain_are_owed_on_a_chain_that_lacks_them() {
        let first = Issued { declarations: vec![placed(terms(1), "0xd1")], dues: vec![placed(Ok(dues(1)), "0xe1")], ..Issued::default() };
        let want = super::guild_wants(&first, 1, 1_000);
        assert_eq!(want.len(), 2, "{want:?}");
        assert_eq!(super::guild_lack(&want, &Issued::default()), vec!["0xd1".to_string(), "0xe1".to_string()], "nothing on the other chain: both owed");
        let ten = Issued { declarations: vec![placed(terms(10), "0xd9")], dues: vec![placed(Ok(dues(10)), "0xe9")], ..Issued::default() };
        assert!(super::guild_lack(&want, &ten).is_empty(), "the same terms on the other chain, its own chain id: in");
        let ended = Issued { declarations: vec![placed(Terms { until: 500, ..terms(1) }, "0xd1")], ..Issued::default() };
        assert!(super::guild_wants(&ended, 1, 1_000).is_empty(), "an ended declaration is not carried");
        assert!(super::Thing::of(crate::roles::Role::Guild).contains(&super::Thing::Referral) && super::Leg::of(crate::roles::Role::Guild).contains(&super::Leg::Referral));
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
        let moved = venues_on(&w, b, 10);
        let Some(Value::Obj(qs)) = moved.body.get("quotes") else { panic!("quotes") };
        let cells = qs.iter().find(|(k, _)| k.starts_with("10:")).and_then(|(_, v)| galeed_venue::quote::cells_of(&q.type_string, &galeed::hexform::decode_form(v.as_str()?)));
        (cells, moved.quotes_left)
    }

    fn across(code_1: &str, usdc_1: &str, q: &crate::amanah::Quote) -> (Option<Vec<String>>, Vec<crate::amanah::LeftQuote>) {
        let item = |c: u64| crate::amanah::Item { chain_id: c, code_hash: code_1.to_string(), standard: true, ..crate::amanah::Item::default() };
        let part = item(1).key_part().to_string();
        let mut draft = crate::amanah::Draft { items: vec![item(1), item(10)], quotes: vec![crate::amanah::Quote { key: crate::amanah::quote_key(1, &part, Some(usdc_1)), ..q.clone() }], ..crate::amanah::Draft::default() };
        let got = crate::window::desk::studio::quotes_across(&mut draft, &[1, 10]);
        (draft.quotes.iter().find(|x| x.chain() == 10).map(|x| x.cells.clone()), got.left)
    }

    #[test]
    fn a_quote_carried_between_the_added_chains_maps_by_the_table_and_a_token_the_new_chain_lacks_is_named_not_carried() {
        let zero = "0x0000000000000000000000000000000000000000";
        let venue = "0x00000000000000000000000000000000000000d1";
        let (usdc_1, usdt_1) = (label_on(1, "USDC"), label_on(1, "USDT"));
        let usdc = crate::amanah::Quote { key: crate::amanah::quote_key(1, venue, Some(&usdc_1)), ..preset_quote(&usdc_1, zero, zero, zero) };
        let carried = crate::amanah::carry_quote(&usdc, 42_161, venue).expect("a quote off its own chain").expect("carried");
        assert_eq!((carried.key.clone(), carried.cells[0].clone()), (crate::amanah::quote_key(42_161, venue, Some(&label_on(42_161, "USDC"))), label_on(42_161, "USDC")), "主网 USDC 到 Arbitrum One 的 USDC,键与币格同换");
        let usdt = crate::amanah::Quote { key: crate::amanah::quote_key(1, venue, Some(&usdt_1)), ..preset_quote(&usdt_1, zero, zero, zero) };
        let left = crate::amanah::carry_quote(&usdt, 8453, venue).expect("a quote off its own chain").expect_err("Base 表里没有 USDT");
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
