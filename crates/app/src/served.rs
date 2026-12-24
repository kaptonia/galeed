use galeed::hexform;
use galeed::json::{self, Value};
use galeed_cli::service::{Counter, Element};
use std::path::{Path, PathBuf};

const BOOK_FILE: &str = galeed_store::places::fixed::SUBSCRIPTIONS;

pub mod key {
    pub const KIND: &str = "kind";
    pub const FROM: &str = "from";
    pub const SEAT: &str = "seat";
    pub const VERIFIER: &str = "verifier";
    pub const AT: &str = "at";
    pub const ROWS: &str = "rows";
    pub const STATE: &str = "state";
    pub const INVITATION: &str = "invitation";
    pub const LISTED: &str = "listed";
    pub const READ_AT: &str = "readAt";
    pub const VERDICT: &str = "verdict";
    pub const SERVES: &str = "serves";
    pub const TOKEN: &str = "token";
    pub const INDEX: &str = "index";
    pub const ELEMENTS: &str = "elements";
    pub const ELEMENT: &str = "element";
    pub const ADDRS: &str = "addrs";
    pub const GUILD_JUDGES: &str = "guildJudges";
    pub const NAMES_ME: &str = "namesMe";
    pub const SINCE: &str = "since";
    pub const FIRST_LISTED: &str = "firstListed";
    pub const CURRENT: &str = "current";
    pub const OWED: &str = "owed";
    pub const SOURCING: &str = "sourcing";
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Pending,
    Shelved,
}

impl State {
    pub const ALL: [State; 2] = [State::Pending, State::Shelved];
    pub fn name(self) -> &'static str {
        match self {
            State::Pending => "pending",
            State::Shelved => "shelved",
        }
    }
    pub fn of(s: &str) -> Option<State> {
        State::ALL.into_iter().find(|x| x.name() == s)
    }
}

pub const K_OWED_UNREAD: &str = "owedUnread";

pub const R_NOT_AN_INVITATION: &str = "subscription-not-an-invitation";
pub const R_NOT_FOR_ME: &str = "subscription-not-for-me";
pub const R_UNKNOWN: &str = "subscription-unknown";
pub const R_INVITER: &str = "subscription-inviter-unread";
pub const R_INVITER_UNPUBLISHED: &str = "subscription-inviter-unread:unpublished";
pub const R_NO_REGISTRY: &str = "subscription-no-registry";
pub const R_LIST_UNREAD: &str = "subscription-list-unread";
pub const R_NOT_LISTED: &str = "subscription-not-listed";
pub const R_NOT_MIGRATED: &str = "subscription-not-migrated";
pub const R_CHAIN_UNREAD: &str = "subscription-chain-unread";
pub const REFUSALS: [&str; 9] = [R_NOT_AN_INVITATION, R_NOT_FOR_ME, R_UNKNOWN, R_INVITER, R_NO_REGISTRY, R_LIST_UNREAD, R_NOT_LISTED, R_NOT_MIGRATED, R_CHAIN_UNREAD];

pub fn kind_literal() -> String {
    galeed::literals::by_use(galeed::literals::USE_SUBSCRIPTION_KIND).unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invitation {
    pub from: String,
    pub seat: String,
    pub verifier: String,
    pub at: u64,
}

impl Invitation {
    pub fn bytes(&self) -> Result<Vec<u8>, galeed::token::Token> {
        json::canonical(&Value::Obj(vec![
            (key::AT.to_string(), Value::Int(self.at)),
            (key::FROM.to_string(), Value::Str(self.from.clone())),
            (key::KIND.to_string(), Value::Str(kind_literal())),
            (key::SEAT.to_string(), Value::Str(self.seat.clone())),
            (key::VERIFIER.to_string(), Value::Str(self.verifier.clone())),
        ]))
    }

    pub fn of_bytes(b: &[u8]) -> Option<Invitation> {
        let v = json::read_open(b).filter(|v| json::canonical(v).as_deref() == Ok(b))?;
        if v.get(key::KIND).and_then(Value::as_str) != Some(kind_literal().as_str()) {
            return None;
        }
        let addr = |x: Option<&Value>| x.and_then(Value::as_str).filter(|a| hexform::is_hex20(a)).map(|a| a.to_ascii_lowercase());
        let seat = v.get(key::SEAT).and_then(Value::as_str)?;
        if seat != galeed::literals::SEAT_JUDGE && seat != galeed::literals::SEAT_GUILD {
            return None;
        }
        let Some(Value::Int(at)) = v.get(key::AT) else { return None };
        Some(Invitation { from: addr(v.get(key::FROM))?, seat: seat.to_string(), verifier: addr(v.get(key::VERIFIER))?, at: *at })
    }
}

pub fn invitation(from: &str, seat: &str, verifier: &str, at: u64) -> Result<Invitation, String> {
    if !hexform::is_hex20(verifier) {
        return Err(R_NOT_AN_INVITATION.to_string());
    }
    Ok(Invitation { from: from.to_ascii_lowercase(), seat: seat.to_string(), verifier: named_verifier(from, verifier), at })
}

fn named_verifier(from: &str, verifier: &str) -> String {
    let _ = from;
    verifier.to_ascii_lowercase()
}


fn for_me(named: &str, verifier: &str) -> bool {
    named.eq_ignore_ascii_case(verifier)
}


pub fn invitation_file_name(verifier: &str) -> String {
    format!("subscription-{verifier}.json")
}

pub fn invitation_at(dir: &std::path::Path, verifier: &str, bytes: &[u8]) -> std::path::PathBuf {
    let plain = dir.join(invitation_file_name(verifier));
    if std::fs::read(&plain).map_or(true, |have| have == bytes) {
        return plain;
    }
    dir.join(format!("subscription-{verifier}-{}.json", &galeed::hexform::encode(&galeed::cryptox::sha256(bytes)).trim_start_matches("0x")[..12]))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub invitation: Invitation,
    pub state: State,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    Service(Vec<String>),
    None,
    Unread { token: String, index: Option<u64> },
    Mismatch,
}

impl Said {
    pub fn of(r: &galeed_papers::service::Reading) -> Said {
        use galeed_papers::service::Reading;
        match r {
            Reading::Service(l) => Said::Service(l.clone()),
            Reading::None => Said::None,
            Reading::Unread(rej) => Said::Unread { token: rej.token.name().to_string(), index: rej.index },
            Reading::Mismatch => Said::Mismatch,
        }
    }
    pub fn verdict(&self) -> &'static str {
        use galeed_papers::service as s;
        match self {
            Said::Service(_) => s::SERVICE,
            Said::None => s::SERVICE_NONE,
            Said::Unread { .. } => s::SERVICE_UNREAD,
            Said::Mismatch => s::SERVICE_MISMATCH,
        }
    }
    pub fn serves(&self) -> &[String] {
        match self {
            Said::Service(l) => l,
            _ => &[],
        }
    }
    pub fn token(&self) -> Option<&str> {
        match self {
            Said::Unread { token, .. } => Some(token),
            _ => None,
        }
    }
    pub fn face(&self) -> Value {
        let mut m = Vec::new();
        if let Said::Unread { index: Some(i), .. } = self {
            m.push((key::INDEX.to_string(), Value::Int(*i)));
        }
        if let Said::Service(l) = self {
            m.push((key::SERVES.to_string(), strs(l)));
        }
        if let Said::Unread { token, .. } = self {
            m.push((key::TOKEN.to_string(), Value::Str(token.clone())));
        }
        m.push((key::VERDICT.to_string(), Value::Str(self.verdict().to_string())));
        Value::Obj(m)
    }
    pub fn of_face(v: &Value) -> Option<Said> {
        use galeed_papers::service as s;
        Some(match v.get(key::VERDICT)?.as_str()? {
            s::SERVICE => Said::Service(strs_of(v.get(key::SERVES))?),
            s::SERVICE_NONE => Said::None,
            s::SERVICE_MISMATCH => Said::Mismatch,
            s::SERVICE_UNREAD => Said::Unread {
                token: v.get(key::TOKEN)?.as_str()?.to_string(),
                index: match v.get(key::INDEX) {
                    Some(Value::Int(i)) => Some(*i),
                    _ => None,
                },
            },
            _ => return None,
        })
    }
}

fn strs(l: &[String]) -> Value {
    Value::Arr(l.iter().map(|a| Value::Str(a.clone())).collect())
}

fn strs_of(v: Option<&Value>) -> Option<Vec<String>> {
    match v {
        Some(Value::Arr(a)) => a.iter().map(|x| x.as_str().map(str::to_string)).collect(),
        _ => None,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Owed {
    #[default]
    Nothing,
    List(Vec<String>),
    Unread(String),
}

impl Owed {
    pub fn list(&self) -> Option<&[String]> {
        match self {
            Owed::List(l) => Some(l),
            _ => None,
        }
    }

    pub fn unread(&self) -> Option<&str> {
        match self {
            Owed::Unread(why) => Some(why),
            _ => None,
        }
    }

    fn holds(&self, element: &str) -> bool {
        self.unread().is_some() || self.list().is_some_and(|l| l.iter().any(|x| x == element))
    }

    fn face(&self) -> Option<Value> {
        match self {
            Owed::Nothing => None,
            Owed::List(l) => Some(Value::Obj(vec![(key::SERVES.to_string(), strs(l))])),
            Owed::Unread(why) => Some(Value::Obj(vec![(key::TOKEN.to_string(), Value::Str(why.clone()))])),
        }
    }

    fn of_face(v: Option<&Value>) -> Owed {
        let Some(v) = v else { return Owed::Nothing };
        match (strs_of(v.get(key::SERVES)), v.get(key::TOKEN).and_then(Value::as_str)) {
            (Some(l), _) => Owed::List(l),
            (None, Some(why)) => Owed::Unread(why.to_string()),
            _ => Owed::Nothing,
        }
    }
}

pub fn owed_of(before: &[Said]) -> Owed {
    match before.iter().find(|s| **s != Said::None) {
        None => Owed::Nothing,
        Some(Said::Service(l)) if l.is_empty() => Owed::Nothing,
        Some(Said::Service(l)) => Owed::List(l.clone()),
        Some(_) => Owed::Unread(R_LIST_UNREAD.to_string()),
    }
}

fn owed_on(net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, registry: &str, me: &str, said: &Said, moved: bool) -> Owed {
    if *said != Said::None {
        return Owed::Nothing;
    }
    let read = || -> Result<Vec<Said>, Value> {
        let keys = galeed_cli::v4::keys_before(net, eps, chain, me, moved)?;
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        Ok(galeed_cli::service::readings(net, eps, chain, registry, &keys)?.0.iter().map(Said::of).collect())
    };
    read().map_or_else(|face| Owed::Unread(named_of(&face)), |before| owed_of(&before))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub said: Said,
    pub current: String,
    pub owed: Owed,
    pub read_at: u64,
    pub sourcing: String,
    pub elements: Vec<Element>,
    pub since: Vec<(String, u64)>,
}

impl Listed {
    pub fn signed_by(&self, key: Option<&str>) -> bool {
        key.is_some_and(|k| k.eq_ignore_ascii_case(&self.current))
    }

    pub fn since_of(&self, element: &str) -> Option<u64> {
        self.since.iter().find(|(a, _)| a == element).map(|(_, t)| *t)
    }
}

fn book_path(data: &Path, verifier: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, &verifier.to_ascii_lowercase()).map(|p| p.join(BOOK_FILE))
}

fn book(data: &Path, verifier: &str) -> Result<Value, String> {
    Ok(crate::kept::load(book_path(data, verifier).as_deref())?.unwrap_or(Value::Obj(vec![])))
}

fn put(data: &Path, verifier: &str, k: &str, v: Option<Value>) -> Result<(), String> {
    let turn = crate::kept::changing();
    let path = book_path(data, verifier).ok_or_else(|| verifier.to_string())?;
    let mut m = match book(data, verifier)? {
        Value::Obj(m) => m,
        _ => Vec::new(),
    };
    m.retain(|(x, _)| x != k);
    if let Some(v) = v {
        m.push((k.to_string(), v));
    }
    m.sort_by(|a, b| a.0.cmp(&b.0));
    crate::kept::rewrite(&turn, &path, &Value::Obj(m))
}

pub fn rows(data: &Path, verifier: &str) -> Result<Vec<Row>, String> {
    let list = match book(data, verifier)?.get(key::ROWS) {
        Some(Value::Arr(a)) => a.clone(),
        _ => Vec::new(),
    };
    Ok(list
        .iter()
        .filter_map(|r| {
            let invitation = Invitation::of_bytes(&json::canonical(r.get(key::INVITATION)?).ok()?)?;
            let state = State::of(r.get(key::STATE).and_then(Value::as_str)?)?;
            Some(Row { invitation, state })
        })
        .collect())
}

fn write_rows(data: &Path, verifier: &str, rows: &[Row]) -> Result<(), String> {
    let face = |r: &Row| {
        Value::Obj(vec![
            (key::INVITATION.to_string(), r.invitation.bytes().ok().and_then(|b| json::read_open(&b)).unwrap_or(Value::Null)),
            (key::STATE.to_string(), Value::Str(r.state.name().to_string())),
        ])
    };
    put(data, verifier, key::ROWS, Some(Value::Arr(rows.iter().map(face).collect())))
}

pub fn receive(data: &Path, verifier: &str, bytes: &[u8]) -> Result<Row, String> {
    let inv = Invitation::of_bytes(bytes).ok_or_else(|| R_NOT_AN_INVITATION.to_string())?;
    if !for_me(&inv.verifier, verifier) && !crate::moves::of_record(data, verifier, &inv.verifier) {
        return Err(R_NOT_FOR_ME.to_string());
    }
    let _turn = crate::kept::changing();
    let mut all = rows(data, verifier)?;
    all.retain(|r| r.invitation.from != inv.from);
    let row = Row { invitation: inv, state: State::Pending };
    all.push(row.clone());
    write_rows(data, verifier, &all)?;
    galeed::marks::mark(galeed::marks::Feature::R5);
    Ok(row)
}

pub fn shelve(data: &Path, verifier: &str, from: &str) -> Result<Row, String> {
    let _turn = crate::kept::changing();
    let mut all = rows(data, verifier)?;
    let r = all.iter_mut().find(|r| r.invitation.from.eq_ignore_ascii_case(from)).ok_or_else(|| R_UNKNOWN.to_string())?;
    r.state = State::Shelved;
    let row = r.clone();
    write_rows(data, verifier, &all)?;
    Ok(row)
}

fn settle_invitation(data: &Path, verifier: &str, from: &str) -> Result<(), String> {
    let _turn = crate::kept::changing();
    let mut all = rows(data, verifier)?;
    all.retain(|r| !r.invitation.from.eq_ignore_ascii_case(from));
    write_rows(data, verifier, &all)
}

fn element_face(e: &Element) -> Value {
    let mut m = vec![(key::ADDRS.to_string(), strs(&e.addrs)), (key::ELEMENT.to_string(), Value::Str(e.element.clone()))];
    if let Some(j) = &e.guild_judges {
        m.push((key::GUILD_JUDGES.to_string(), strs(j)));
    }
    m.push((key::NAMES_ME.to_string(), Value::Str(e.names_me.name().to_string())));
    if let Counter::Unread(t) = &e.names_me {
        m.push((key::TOKEN.to_string(), Value::Str(t.clone())));
    }
    m.sort_by(|a, b| a.0.cmp(&b.0));
    Value::Obj(m)
}

fn element_of(v: &Value) -> Option<Element> {
    Some(Element {
        element: v.get(key::ELEMENT)?.as_str()?.to_string(),
        addrs: strs_of(v.get(key::ADDRS))?,
        guild_judges: strs_of(v.get(key::GUILD_JUDGES)),
        names_me: Counter::of(v.get(key::NAMES_ME)?.as_str()?, v.get(key::TOKEN).and_then(Value::as_str))?,
    })
}

pub fn listed(data: &Path, verifier: &str) -> Option<Listed> {
    let b = book(data, verifier).ok()?;
    let l = b.get(key::LISTED)?;
    let elements = match l.get(key::ELEMENTS) {
        Some(Value::Arr(a)) => a.iter().filter_map(element_of).collect(),
        _ => Vec::new(),
    };
    let since = match l.get(key::FIRST_LISTED) {
        Some(Value::Obj(m)) => m
            .iter()
            .filter_map(|(a, t)| match t {
                Value::Int(t) => Some((a.clone(), *t)),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    let read_at = match l.get(key::READ_AT) {
        Some(Value::Int(n)) => *n,
        _ => 0,
    };
    let sourcing = l.get(key::SOURCING).and_then(Value::as_str).unwrap_or_default().to_string();
    let current = l.get(key::CURRENT).and_then(Value::as_str).unwrap_or_default().to_string();
    Some(Listed { said: Said::of_face(l.get(key::VERDICT)?)?, current, owed: Owed::of_face(l.get(key::OWED)), read_at, sourcing, elements, since })
}

pub(crate) fn keep_listed(data: &Path, verifier: &str, l: &Listed) -> Result<(), String> {
    let mut since: Vec<(String, Value)> = l.since.iter().map(|(a, t)| (a.clone(), Value::Int(*t))).collect();
    since.sort_by(|a, b| a.0.cmp(&b.0));
    let mut m = vec![
        (key::CURRENT.to_string(), Value::Str(l.current.clone())),
        (key::ELEMENTS.to_string(), Value::Arr(l.elements.iter().map(element_face).collect())),
        (key::FIRST_LISTED.to_string(), Value::Obj(since)),
        (key::READ_AT.to_string(), Value::Int(l.read_at)),
        (key::SOURCING.to_string(), Value::Str(l.sourcing.clone())),
        (key::VERDICT.to_string(), l.said.face()),
    ];
    m.extend(l.owed.face().map(|o| (key::OWED.to_string(), o)));
    m.sort_by(|a, b| a.0.cmp(&b.0));
    put(data, verifier, key::LISTED, Some(Value::Obj(m)))
}

pub fn wire_of(data: &Path, verifier: &str) -> Result<crate::publish::Wire, String> {
    let (chain_id, registry) = crate::endpoints::registry(data, verifier).ok_or_else(|| R_NO_REGISTRY.to_string())?;
    let w = crate::endpoints::wire(data, verifier, Some(chain_id)).ok_or_else(|| R_NO_REGISTRY.to_string())?;
    Ok(w.with_registry(registry))
}

fn named_of(face: &Value) -> String {
    galeed_cli::codes::said_by(face).unwrap_or_else(|| R_CHAIN_UNREAD.to_string())
}

pub fn refresh(data: &Path, verifier: &str, line: &crate::publish::Line, chain: u64, registry: &str, now: u64) -> Result<Listed, String> {
    let (net, eps) = line.open(chain)?;
    refresh_on(data, verifier, &net, &eps, chain, registry, now)
}

#[allow(clippy::too_many_arguments)]
fn refresh_on(data: &Path, verifier: &str, net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, registry: &str, now: u64) -> Result<Listed, String> {
    let me = match crate::moves::own_current_on(data, verifier, net, eps, chain) {
        galeed_papers::current::Current::Key(k) => k,
        galeed_papers::current::Current::Unresolved => crate::moves::last_kept(data, verifier),
    };
    let (reading, _, read_sourcing) = galeed_cli::service::reading(net, eps, chain, registry, &me).map_err(|f| named_of(&f))?;
    let said = Said::of(&reading);
    let owed = owed_on(net, eps, chain, registry, &me, &said, crate::moves::record_of(data, verifier).len() > 1);
    let (mut elements, rows_sourcing) = galeed_cli::service::elements(net, eps, chain, registry, &me, said.serves(), galeed_cli::v4::Whole::Served).map_err(|f| named_of(&f))?;
    let before = listed(data, verifier);
    for e in before.as_ref().map(|l| l.elements.clone()).unwrap_or_default() {
        if !said.serves().contains(&e.element) && !elements.iter().any(|x| x.element == e.element) {
            elements.push(e);
        }
    }
    let mut since = before.map(|l| l.since).unwrap_or_default();
    since.retain(|(a, _)| said.serves().contains(a) || owed.holds(a) || !matches!(said, Said::Service(_) | Said::None));
    for a in said.serves() {
        if !since.iter().any(|(x, _)| x == a) {
            since.push((a.clone(), now));
        }
    }
    let sourcing = galeed_venue::read::weaker(read_sourcing, rows_sourcing).to_string();
    let l = Listed { said, current: me.to_ascii_lowercase(), owed, read_at: now, sourcing, elements, since };
    keep_listed(data, verifier, &l)?;
    galeed::marks::mark(galeed::marks::Feature::R5);
    Ok(l)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Accept(String),
    Remove(String),
    Clear,
    Again,
}

pub fn planned(now_said: &Said, change: &Change, owed: Option<&[String]>) -> Result<Vec<String>, String> {
    let current = match now_said {
        Said::Service(l) => l.clone(),
        Said::None => Vec::new(),
        _ => return Err(R_LIST_UNREAD.to_string()),
    };
    let mut out = match change {
        Change::Accept(a) => current.into_iter().chain(std::iter::once(a.to_ascii_lowercase())).collect(),
        Change::Remove(a) => {
            let a = a.to_ascii_lowercase();
            if !current.contains(&a) {
                return Err(R_NOT_LISTED.to_string());
            }
            current.into_iter().filter(|x| *x != a).collect()
        }
        Change::Clear => Vec::new(),
        Change::Again => owed.ok_or_else(|| R_NOT_MIGRATED.to_string())?.to_vec(),
    };
    out.sort();
    out.dedup();
    Ok(out)
}

fn refused(r: &str) -> Value {
    Value::Obj(vec![(galeed_cli::names::K_OK.to_string(), Value::Bool(false)), (galeed::answer::REFUSED.to_string(), Value::Str(r.to_string()))])
}

fn ok(face: &Value) -> bool {
    face.get(galeed_cli::names::K_OK) == Some(&Value::Bool(true))
}

fn registry_of(registry: &str) -> Result<([u8; 20], [u8; 32]), String> {
    let registry: [u8; 20] = crate::panel::hex20(registry).ok_or_else(|| R_NO_REGISTRY.to_string())?;
    let want: [u8; 32] = crate::panel::hex32(&crate::publish::registry_code_hash()).ok_or_else(|| crate::publish::SHAPE.to_string())?;
    Ok((registry, want))
}

#[allow(clippy::too_many_arguments)]
pub fn publish(data: &Path, verifier: &str, key: &galeed::cryptox::Privkey, line: &crate::publish::Line, chain: u64, registry: &str, change: &Change, at: u64) -> Value {
    publish_with(data, verifier, key, line, chain, registry, change, None, at)
}

#[allow(clippy::too_many_arguments)]
fn publish_with(data: &Path, verifier: &str, key: &galeed::cryptox::Privkey, line: &crate::publish::Line, chain: u64, registry: &str, change: &Change, carried: Option<Vec<String>>, at: u64) -> Value {
    let (net, eps) = match line.open(chain) {
        Ok(x) => x,
        Err(e) => return refused(&e),
    };
    let (registry_b, want) = match registry_of(registry) {
        Ok(x) => x,
        Err(r) => return refused(&r),
    };
    let me = hexform::encode(&key.address());
    let now_said = match galeed_cli::service::reading(&net, &eps, chain, registry, &me) {
        Ok((r, _, _)) => Said::of(&r),
        Err(face) => return face,
    };
    if let Change::Accept(from) = change {
        if let Err(r) = inviter_reads(&net, &eps, chain, registry, data, verifier, from) {
            return refused(&r);
        }
    }
    let owed_now = match (change, carried) {
        (Change::Again, None) => match owed_on(&net, &eps, chain, registry, &me, &now_said, crate::moves::record_of(data, verifier).len() > 1) {
            Owed::Nothing => None,
            Owed::List(l) => Some(l),
            Owed::Unread(why) => return refused(&why),
        },
        (_, carried) => carried,
    };
    let list = match planned(&now_said, change, owed_now.as_deref()) {
        Ok(l) => l,
        Err(r) => return refused(&r),
    };
    let face = galeed_cli::service::publish(&net, &eps, chain, &registry_b, &want, key, &list, at);
    if ok(&face) {
        let _ = refresh_on(data, verifier, &net, &eps, chain, registry, at);
        match change {
            Change::Accept(from) => {
                let _ = settle_invitation(data, verifier, from);
            }
            _ => {}
        }
        galeed::marks::mark(galeed::marks::Feature::R5);
    }
    face
}

fn inviter_reads(net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, registry: &str, data: &Path, verifier: &str, from: &str) -> Result<(), String> {
    let row = rows(data, verifier)?.into_iter().find(|r| r.invitation.from.eq_ignore_ascii_case(from)).ok_or_else(|| R_UNKNOWN.to_string())?;
    let (logs, _) = galeed_cli::service::logs_of(net, eps, chain, registry, std::slice::from_ref(&row.invitation.from)).map_err(|f| named_of(&f))?;
    match galeed_cli::service::role_of(&logs, &row.invitation.from) {
        Some(seat) if seat == row.invitation.seat => Ok(()),
        None if unpublished(&logs, &row.invitation.from) => Err(R_INVITER_UNPUBLISHED.to_string()),
        _ => Err(R_INVITER.to_string()),
    }
}

fn unpublished(logs: &galeed_roster::Logs, from: &str) -> bool {
    [galeed_roster::Kind::Roster, galeed_roster::Kind::Judge].iter().all(|k| logs.candidate_of(from, *k).is_none())
}

pub fn owed(data: &Path, verifier: &str) -> Option<Vec<String>> {
    listed(data, verifier)?.owed.list().map(<[String]>::to_vec)
}

fn read_after_move(data: &Path, household: &str, line: &crate::publish::Line, chain: u64, registry: &str, now: u64) {
    let Err(why) = refresh(data, household, line, chain, registry, now) else { return };
    let was = listed(data, household).unwrap_or(Listed { said: Said::Unread { token: why.clone(), index: None }, current: String::new(), owed: Owed::Nothing, read_at: now, sourcing: String::new(), elements: Vec::new(), since: Vec::new() });
    let _ = keep_listed(data, household, &Listed { owed: Owed::Unread(why), ..was });
}

#[allow(clippy::too_many_arguments)]
fn migrate(data: &Path, household: &str, key: &galeed::cryptox::Privkey, new: &crate::moves::NewKey, line: &crate::publish::Line, chain: u64, registry: &str, step: &dyn Fn(u8), carried_list: &mut Vec<String>) -> Value {
    let from = galeed::hexform::encode(&key.address());
    if new.address().is_some_and(|a| galeed_cli::succession::to_itself(&from, &a)) {
        return refused(crate::tenure::R_CYCLE);
    }
    if let Err(face) = crate::moves::own(new, galeed::literals::SEAT_VERIFIER) {
        return face;
    }
    if let Err(r) = crate::pen::here(data, household) {
        return refused(&r.name());
    }
    let taker = match crate::moves::ready(data, new, chain) {
        Ok(t) => t,
        Err(why) => return refused(&why),
    };
    let to = taker.to();
    if galeed_cli::succession::to_itself(&from, &to) {
        return refused(crate::tenure::R_CYCLE);
    }
    let (net, eps) = match line.open(chain) {
        Ok(x) => x,
        Err(e) => return refused(&e),
    };
    *carried_list = match galeed_cli::service::reading(&net, &eps, chain, registry, &from) {
        Ok((r, _, _)) => Said::of(&r).serves().to_vec(),
        Err(face) => return face,
    };
    step(1);
    let mut face = galeed_cli::v4::move_record(&net, &eps, chain, &from, Some(key), &taker.taker());
    if !crate::moves::stands(&face) {
        return face;
    }
    if crate::moves::landed(&face) {
        let carried = crate::moves::carry_on(data, household, chain, &from, key, &taker.taker());
        if let Err(why) = crate::moves::keep_carry(data, household, &from, &to, &carried) {
            face = galeed_cli::cmd::with(face, galeed::answer::REFUSED, Value::Str(why));
        }
        face = crate::moves::carried_face(face, &carried);
        match crate::moves::settle_landed(data, household, &from, &to) {
            Ok(retired) => face = galeed_cli::cmd::with(face, "retired", retired),
            Err(e) => return galeed_cli::cmd::with(face, galeed::answer::REFUSED, Value::Str(e)),
        }
        if matches!(new, crate::moves::NewKey::Held(_)) {
            face = galeed_cli::cmd::with(face, crate::moves::K_SWEPT, crate::moves::swept_said(crate::moves::sweep_on_move(data, household, line, chain, key, &to)));
        }
    }
    galeed::marks::mark(galeed::marks::Feature::R5);
    face
}

pub const R_PENDING: &str = "succession.pending";

fn not_landed(face: &Value) -> Option<String> {
    if let Some(says) = crate::moves::landing_unread(face) {
        return Some(says);
    }
    (!crate::moves::landed(face)).then(|| R_PENDING.to_string())
}

#[allow(clippy::too_many_arguments)]
pub fn rotate(data: &Path, household: &str, old_key: &galeed::cryptox::Privkey, new: &crate::moves::NewKey, line: &crate::publish::Line, chain: u64, registry: &str, at: u64, step: &dyn Fn(u8)) -> (bool, String, Value) {
    let mut list = Vec::new();
    let face = migrate(data, household, old_key, new, line, chain, registry, step, &mut list);
    if !crate::moves::stands(&face) {
        return (false, crate::moves::short_of(&face).unwrap_or_else(|| named_of(&face)), face);
    }
    let to = face.get(galeed_cli::names::RD_TO).and_then(Value::as_str).unwrap_or_default().to_string();
    if let Some(says) = not_landed(&face) {
        return (false, says, face);
    }
    if face.get(galeed::answer::REFUSED).is_some() {
        read_after_move(data, household, line, chain, registry, at);
        return (true, to, face);
    }
    let signer = match new {
        crate::moves::NewKey::Held(s) => s.again(data),
        crate::moves::NewKey::Request(_) | crate::moves::NewKey::Declared(_) => {
            read_after_move(data, household, line, chain, registry, at);
            return (true, to, Value::Obj(vec![(crate::publish::K_AFTER.to_string(), owed_elsewhere()), ("move".to_string(), face)]));
        }
    };
    let new_key = |_: &str| crate::publish::signing_key(data, &signer).map_err(|r| r.name());
    step(2);
    let again = again_under(data, household, &to, new_key, line, chain, registry, list, at);
    if !ok(&again) {
        read_after_move(data, household, line, chain, registry, at);
    }
    let resigned = match crate::publish::signing_key(data, &signer) {
        Ok(k) => resign_landed(data, household, &k, line),
        Err(r) => refused(&r.name()),
    };
    (true, to, Value::Obj(vec![("again".to_string(), again), ("move".to_string(), face), (K_RESIGNED.to_string(), resigned)]))
}

pub const K_RESIGNED: &str = "resigned";

pub fn owed_elsewhere() -> Value {
    let kinds = [galeed_papers::doc::Kind::Service.literal(), galeed_papers::doc::Kind::Report.literal()];
    Value::Obj(vec![(crate::tenure::K_REPUBLISH.to_string(), Value::Arr(kinds.iter().map(|k| Value::Str(k.to_string())).collect()))])
}

pub fn resign_landed(data: &Path, household: &str, key: &galeed::cryptox::Privkey, line: &crate::publish::Line) -> Value {
    match (crate::reports::resign_moved(data, household, key, line), crate::inbox::resign_abandoned(data, household, key)) {
        (Value::Arr(mut rows), Ok(more)) => {
            rows.extend(more);
            Value::Arr(rows)
        }
        (Value::Arr(_), Err(e)) => refused(&e),
        (face, _) => face,
    }
}


#[allow(clippy::too_many_arguments)]
fn again_under(data: &Path, household: &str, to: &str, new_key: impl FnOnce(&str) -> Result<galeed::cryptox::Privkey, String>, line: &crate::publish::Line, chain: u64, registry: &str, list: Vec<String>, at: u64) -> Value {
    match new_key(to) {
        Ok(k) => publish_with(data, household, &k, line, chain, registry, &Change::Again, Some(list), at),
        Err(r) => refused(&r),
    }
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pairing {
    pub element: String,
    pub address: String,
}

pub fn pairings(l: &Listed, seat: &[String]) -> Vec<Pairing> {
    let mut out: Vec<Pairing> = Vec::new();
    for e in standing(l) {
        for a in &e.addrs {
            if seat.iter().any(|s| s.eq_ignore_ascii_case(a)) && !out.iter().any(|p| p.element == e.element && p.address == *a) {
                out.push(Pairing { element: e.element.clone(), address: a.clone() });
            }
        }
    }
    out
}

fn standing(l: &Listed) -> Vec<&Element> {
    l.elements.iter().filter(|e| l.said.serves().contains(&e.element)).collect()
}


pub fn guilds_listing(l: &Listed, judge_addrs: &[String]) -> Vec<String> {
    standing(l)
        .into_iter()
        .filter(|e| e.guild_judges.as_ref().is_some_and(|j| j.iter().any(|x| judge_addrs.iter().any(|a| a.eq_ignore_ascii_case(x)))))
        .map(|e| e.element.clone())
        .collect()
}

pub fn employers(l: &Listed) -> Vec<String> {
    let mut out: Vec<String> = standing(l)
        .into_iter()
        .flat_map(|e| match &e.guild_judges {
            Some(j) => j.clone(),
            None => e.addrs.clone(),
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

fn cited_scope(l: &Listed) -> Vec<String> {
    let Some(owed) = l.owed.list() else { return employers(l) };
    let mut out: Vec<String> = owed
        .iter()
        .flat_map(|a| match l.elements.iter().find(|e| e.element == *a) {
            Some(e) => e.guild_judges.clone().unwrap_or_else(|| e.addrs.clone()),
            None => vec![a.clone()],
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cited {
    pub case: Value,
    pub date: u64,
    pub judge: String,
    pub at: Option<u64>,
}

pub fn cited(data: &Path, verifier: &str) -> Result<(Vec<String>, Vec<Cited>), String> {
    Ok(cited_of(listed(data, verifier).as_ref(), &crate::inbox::all_notes(data, verifier)?, |_| None))
}

pub fn cited_of(listed: Option<&Listed>, notes: &[crate::inbox::Note], held: impl Fn(&str) -> Option<Option<u64>>) -> (Vec<String>, Vec<Cited>) {
    let scope = listed.map(cited_scope).unwrap_or_default();
    let mut out: Vec<Cited> = Vec::new();
    for (judge, pile) in crate::inbox::piles_of(notes) {
        if !in_scope(&scope, &judge) {
            continue;
        }
        for bytes in pile {
            let Some(entry) = json::read_open(&bytes) else { continue };
            if entry.get(galeed::envelope::KEY_ENTRY_TYPE).and_then(Value::as_str) != Some(galeed_papers::literals::DISPATCH) {
                continue;
            }
            let Some(said) = entry.get(galeed::envelope::KEY_BODY).and_then(|b| b.get(crate::inbox::key::NOTE_HASH)).and_then(Value::as_str) else { continue };
            if let Some(n) = notes.iter().find(|n| n.hash.eq_ignore_ascii_case(said)) {
                let c = Cited { case: n.case.clone(), date: n.issued, judge: judge.clone(), at: held(&n.hash).unwrap_or_else(|| n.moment()) };
                if !out.contains(&c) {
                    out.push(c);
                }
            }
        }
    }
    galeed::marks::mark(galeed::marks::Feature::R5);
    (scope, out)
}

fn in_scope(scope: &[String], judge: &str) -> bool {
    scope.iter().any(|s| s.eq_ignore_ascii_case(judge))
}


pub fn dispatches_of(data: &Path, verifier: &str, e: &Element) -> usize {
    crate::inbox::all_notes(data, verifier).map(|ns| dispatches_in(&ns, e)).unwrap_or(0)
}

pub fn dispatches_in(notes: &[crate::inbox::Note], e: &Element) -> usize {
    let names: &[String] = e.guild_judges.as_deref().unwrap_or(&e.addrs);
    notes.iter().filter(|n| names.iter().any(|a| a.eq_ignore_ascii_case(&n.judge))).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_inviter_with_only_a_referral_declaration_out_has_published_nothing() {
        let g = "0x3333333333333333333333333333333333333333";
        let declared = galeed_payout::doc::document_bytes(Some(&galeed_payout::doc::Issue { guild: g.into(), issued: 1 }), &galeed_payout::doc::Body::Referral(galeed_payout::doc::Referral { chain_id: 31337, broker: "0x1111111111111111111111111111111111111111".into(), from: 1, until: 2, schedule: vec![galeed_payout::doc::Segment { bps: 1250, days: Some(90) }], to: galeed_payout::doc::ReferralTo::Split { guild: None }, replaces: None, note_md: None })).unwrap();
        let logs = |ps: Vec<galeed_roster::Publication>| galeed_roster::Logs { publications: ps, ..galeed_roster::Logs::default() };
        assert!(unpublished(&logs(vec![]), g), "什么都没发");
        assert!(unpublished(&logs(vec![galeed_roster::Publication::of(g, 5, 0, &declared)]), g), "只发了分成声明仍是尚未发布");
        assert!(!unpublished(&logs(vec![galeed_roster::Publication::of(g, 5, 0, b"not json")]), g), "读不出的发布是两类的候选");
        let roster = format!(r#"{{"chainId":31337,"guild":"{g}","issued":1,"judges":[],"kind":"galeed.roster/1"}}"#);
        assert!(!unpublished(&logs(vec![galeed_roster::Publication::of(g, 5, 0, &declared), galeed_roster::Publication::of(g, 6, 0, roster.as_bytes())]), g), "名单已发");
    }

    #[test]
    fn inviting_the_same_verifier_again_lands_beside_the_last_invitation() {
        let dir = std::env::temp_dir().join(format!("gl-t147-invite-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let v = "0x2222222222222222222222222222222222222222";
        let first = invitation("0x1111111111111111111111111111111111111111", galeed::literals::SEAT_GUILD, v, 1).unwrap().bytes().unwrap();
        let again = invitation("0x1111111111111111111111111111111111111111", galeed::literals::SEAT_GUILD, v, 2).unwrap().bytes().unwrap();
        let at1 = invitation_at(&dir, v, &first);
        assert_eq!(at1, dir.join(invitation_file_name(v)), "空处落在原名");
        crate::actions::land_export(&at1, &first).unwrap();
        assert_eq!(invitation_at(&dir, v, &first), at1, "同一份再导即那一份");
        let at2 = invitation_at(&dir, v, &again);
        assert_ne!(at2, at1, "另一份落在旁边");
        crate::actions::land_export(&at2, &again).expect("重邀不被拒");
        assert_eq!(std::fs::read(&at1).unwrap(), first, "原名那一份不动");
        assert_eq!(invitation_at(&dir, v, &again), at2, "同名即同字节");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_verifier_move_whose_landing_went_unread_says_the_read_not_pending() {
        let face = |landed: &str| json::read_open(format!(r#"{{"ok":true,"landed":{landed}}}"#).as_bytes()).unwrap();
        let unread = not_landed(&face(r#"{"ok":false,"reason":"E_UNREACHABLE","token":"book-log-unreadable"}"#)).expect("said");
        assert_ne!(unread, R_PENDING, "读不成不说待承接");
        assert_eq!(not_landed(&face("false")), Some(R_PENDING.to_string()));
        assert_eq!(not_landed(&face("true")), None);
    }

    const G: &str = "0x00000000000000000000000000000000000000a1";
    const J: &str = "0x00000000000000000000000000000000000000a2";
    const J2: &str = "0x00000000000000000000000000000000000000a3";

    fn element(e: &str, addrs: &[&str], judges: Option<&[&str]>) -> Element {
        Element { element: e.into(), addrs: addrs.iter().map(|a| a.to_string()).collect(), guild_judges: judges.map(|j| j.iter().map(|a| a.to_string()).collect()), names_me: Counter::OneSided }
    }

    fn listed_of(serves: &[&str], elements: Vec<Element>) -> Listed {
        Listed { said: Said::Service(serves.iter().map(|a| a.to_string()).collect()), current: String::new(), owed: Owed::Nothing, read_at: 1, sourcing: "agreed".into(), elements, since: Vec::new() }
    }

    #[test]
    fn owed_is_what_the_nearest_key_before_that_ever_spoke_left_standing() {
        let list = |a: &[&str]| Said::Service(a.iter().map(|x| x.to_string()).collect());
        let unread = || Said::Unread { token: "E_KIND".into(), index: None };
        for (before, want) in [
            (vec![], Owed::Nothing),
            (vec![Said::None, Said::None], Owed::Nothing),
            (vec![Said::None, list(&[J])], Owed::List(vec![J.into()])),
            (vec![list(&[J]), list(&[G])], Owed::List(vec![J.into()])),
            (vec![list(&[]), list(&[J])], Owed::Nothing),
            (vec![unread(), list(&[J])], Owed::Unread(R_LIST_UNREAD.into())),
            (vec![Said::Mismatch], Owed::Unread(R_LIST_UNREAD.into())),
        ] {
            assert_eq!(owed_of(&before), want, "{before:?}");
            assert_eq!(Owed::of_face(want.face().as_ref()), want, "kept as read");
        }
    }

    #[test]
    fn what_the_served_judges_cited_stays_listed_until_the_new_key_publishes() {
        let was = listed_of(&[G, J], vec![element(G, &[G], Some(&[J2])), element(J, &[J], None)]);
        let moved = Listed { said: Said::None, owed: Owed::List(vec![G.into(), J.into()]), ..was.clone() };
        assert_eq!(cited_scope(&moved), cited_scope(&was), "victim: a verifier whose cited records vanish with the key change");
        assert_eq!(cited_scope(&was), employers(&was));
        assert!(cited_scope(&Listed { owed: Owed::Nothing, ..moved.clone() }).is_empty(), "nobody served, nothing owed");
        assert_eq!(cited_scope(&Listed { elements: Vec::new(), ..moved }), vec![J.to_string(), G.to_string()].into_iter().collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>(), "a home that never read them: by the addresses listed");
    }

    #[test]
    fn an_element_pairs_by_any_address_of_its_walk_and_says_which() {
        let l = listed_of(&[J], vec![element(J, &[J2, J], None)]);
        assert_eq!(pairings(&l, &[J2.into()]), vec![Pairing { element: J.into(), address: J2.into() }], "换过钥的判官:元素按踪迹解析到现址");
        assert!(pairings(&l, &["0x00000000000000000000000000000000000000ff".into()]).is_empty(), "世系中未签之钥不在席址之内即配不上");
    }

    #[test]
    fn a_guild_element_puts_its_listed_judges_in_view_and_a_removed_one_stands_no_more() {
        let guild = element(G, &[G], Some(&[J]));
        let l = listed_of(&[G], vec![guild.clone()]);
        assert_eq!(employers(&l), vec![J.to_string()]);
        assert_eq!(guilds_listing(&l, &[J.into()]), vec![G.to_string()]);
        let removed = Listed { said: Said::Service(vec![]), current: String::new(), owed: Owed::Nothing, read_at: 2, sourcing: "agreed".into(), elements: vec![guild], since: Vec::new() };
        assert!(pairings(&removed, &[G.into()]).is_empty(), "移除即不在役");
        assert!(employers(&removed).is_empty());
    }

    #[test]
    fn a_change_is_planned_on_the_list_as_read_and_an_unread_list_admits_none() {
        assert_eq!(planned(&Said::None, &Change::Accept(J.into()), None), Ok(vec![J.to_string()]));
        assert_eq!(planned(&Said::Service(vec![G.into(), J.into()]), &Change::Remove(G.into()), None), Ok(vec![J.to_string()]));
        assert_eq!(planned(&Said::Service(vec![J.into()]), &Change::Remove(G.into()), None), Err(R_NOT_LISTED.to_string()));
        assert_eq!(planned(&Said::Service(vec![J.into()]), &Change::Clear, None), Ok(vec![]));
        assert_eq!(planned(&Said::None, &Change::Again, Some(&[J.into()])), Ok(vec![J.to_string()]));
        assert_eq!(planned(&Said::None, &Change::Again, None), Err(R_NOT_MIGRATED.to_string()));
        assert_eq!(planned(&Said::Mismatch, &Change::Clear, None), Err(R_LIST_UNREAD.to_string()), "读不出的名单上不改");
        let unread = Said::Unread { token: "E_KIND".into(), index: None };
        assert_eq!(Said::of_face(&unread.face()), Some(unread));
    }

    #[test]
    fn an_invitation_names_only_its_verifier_and_another_one_is_not_taken() {
        let d = std::env::temp_dir().join(format!("galeed-served-inv-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for a in [J, J2] {
            crate::archive::bed(&d, a).unwrap();
        }
        let inv = invitation(G, galeed::literals::SEAT_GUILD, J, 1).unwrap();
        assert_eq!(receive(&d, J2, &inv.bytes().unwrap()).err().as_deref(), Some(R_NOT_FOR_ME));
        assert_eq!(receive(&d, J, &inv.bytes().unwrap()).unwrap().state, State::Pending);
        assert_eq!(shelve(&d, J, G).unwrap().state, State::Shelved);
        assert!(Invitation::of_bytes(&inv.bytes().unwrap()).is_some_and(|i| i.verifier == J), "邀请只带席别与点名");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_landed_move_with_nothing_in_flight_writes_nothing() {
        let d = std::env::temp_dir().join(format!("galeed-served-resign-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        crate::archive::bed(&d, J).unwrap();
        let papers = galeed_store::places::papers_dir(&d, J).unwrap();
        let listed = |p: &std::path::Path| std::fs::read_dir(p).map(|r| r.flatten().map(|e| e.file_name()).collect::<Vec<_>>()).unwrap_or_default();
        let before = listed(&papers);
        let mut b = [0u8; 32];
        b[31] = 7;
        let key = galeed::cryptox::Privkey::from_bytes(&b).unwrap();
        let wire = crate::endpoints::unset(galeed_cli::chain::first().id);
        assert_eq!(resign_landed(&d, J, &key, &crate::publish::Line::Wire(&wire)), Value::Arr(Vec::new()));
        assert_eq!(listed(&papers), before, "no book written");
        let _ = std::fs::remove_dir_all(&d);
    }
}
