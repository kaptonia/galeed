use crate::KIND;
use galeed::hexform;
use galeed::json::{self, Value};
use galeed_roster::{Publication, ZERO};

pub const SEGMENTS_MAX: usize = 8;
pub const BPS_MAX: u64 = 10_000;
pub const DAYS_MAX: u64 = 36_500;
pub const DAY: u64 = 86_400;

pub mod m {
    pub const KIND: &str = "kind";
    pub const ACT: &str = "act";
    pub const GUILD: &str = "guild";
    pub const ISSUED: &str = "issued";
    pub const CHAIN_ID: &str = "chainId";
    pub const BROKER: &str = "broker";
    pub const FROM: &str = "from";
    pub const UNTIL: &str = "until";
    pub const SCHEDULE: &str = "schedule";
    pub const BPS: &str = "bps";
    pub const DAYS: &str = "days";
    pub const SPLIT: &str = "split";
    pub const PAYOUT: &str = "payout";
    pub const GUILD_PAYEE: &str = "guildPayee";
    pub const GUILD_BPS: &str = "guildBps";
    pub const PAYEE: &str = "payee";
    pub const REPLACES: &str = "replaces";
    pub const BY: &str = "by";
    pub const NOTE_MD: &str = "note_md";
    pub const DECLARATION: &str = "declaration";
    pub const CLIENT: &str = "client";
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Act {
    Referral,
    Client,
    Dues,
    Consent,
}

impl Act {
    pub const ALL: [Act; 4] = [Act::Referral, Act::Client, Act::Dues, Act::Consent];

    pub const fn word(self) -> &'static str {
        match self {
            Act::Referral => "referral",
            Act::Client => "client",
            Act::Dues => "dues",
            Act::Consent => "consent",
        }
    }

    pub fn of_word(w: &str) -> Option<Act> {
        Act::ALL.into_iter().find(|a| a.word() == w)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Hash,
    Json,
    Kind,
    Act,
    Guild,
    Issued,
    Chain,
    Broker,
    Period,
    Schedule,
    Target,
    Replaces,
    Note,
    Declaration,
    Client,
    Until,
    Bps,
    By,
}

impl Fault {
    pub const fn name(self) -> &'static str {
        match self {
            Fault::Hash => "E_HASH",
            Fault::Json => "E_JSON",
            Fault::Kind => "E_KIND",
            Fault::Act => "E_ACT",
            Fault::Guild => "E_GUILD",
            Fault::Issued => "E_ISSUED",
            Fault::Chain => "E_CHAIN",
            Fault::Broker => "E_BROKER",
            Fault::Period => "E_PERIOD",
            Fault::Schedule => "E_SCHEDULE",
            Fault::Target => "E_TARGET",
            Fault::Replaces => "E_REPLACES",
            Fault::Note => "E_NOTE",
            Fault::Declaration => "E_DECLARATION",
            Fault::Client => "E_CLIENT",
            Fault::Until => "E_UNTIL",
            Fault::Bps => "E_BPS",
            Fault::By => "E_BY",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    pub bps: u64,
    pub days: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Share {
    pub payee: String,
    pub bps: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReferralTo {
    Address(String),
    Split { guild: Option<Share> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DuesTo {
    Address(String),
    Split { payee: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Referral {
    pub chain_id: u64,
    pub broker: String,
    pub from: u64,
    pub until: u64,
    pub schedule: Vec<Segment>,
    pub to: ReferralTo,
    pub replaces: Option<String>,
    pub note_md: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Client {
    pub declaration: String,
    pub client: String,
    pub until: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dues {
    pub chain_id: u64,
    pub bps: u64,
    pub from: u64,
    pub until: u64,
    pub to: DuesTo,
    pub note_md: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Consent {
    pub replaces: String,
    pub by: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Body {
    Referral(Referral),
    Client(Client),
    Dues(Dues),
    Consent(Consent),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub guild: String,
    pub issued: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    pub issue: Option<Issue>,
    pub body: Body,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unread {
    pub fault: Fault,
    pub act: Option<Act>,
}

fn int(v: &Value, k: &str, fault: Fault) -> Result<u64, Fault> {
    v.get(k).and_then(Value::as_int).ok_or(fault)
}

fn address(v: &Value, k: &str, fault: Fault) -> Result<String, Fault> {
    v.get(k).and_then(Value::as_str).filter(|s| hexform::is_hex20(s) && *s != ZERO).map(str::to_string).ok_or(fault)
}

fn hex32(v: &Value, k: &str, fault: Fault) -> Result<String, Fault> {
    v.get(k).and_then(Value::as_str).filter(|s| hexform::is_hex32(s)).map(str::to_string).ok_or(fault)
}

fn note(v: &Value) -> Result<Option<String>, Fault> {
    v.get(m::NOTE_MD).map(|n| n.as_str().map(str::to_string).ok_or(Fault::Note)).transpose()
}

fn period(v: &Value) -> Result<(u64, u64), Fault> {
    let (from, until) = (int(v, m::FROM, Fault::Period)?, int(v, m::UNTIL, Fault::Period)?);
    if until > from { Ok((from, until)) } else { Err(Fault::Period) }
}

fn schedule(v: &Value) -> Result<Vec<Segment>, Fault> {
    let rows = v.get(m::SCHEDULE).and_then(Value::as_arr).filter(|a| (1..=SEGMENTS_MAX).contains(&a.len())).ok_or(Fault::Schedule)?;
    let last = rows.len() - 1;
    rows.iter()
        .enumerate()
        .map(|(i, r)| {
            let bps = r.as_obj().and_then(|_| r.get(m::BPS)).and_then(Value::as_int).filter(|b| (1..=BPS_MAX).contains(b)).ok_or(Fault::Schedule)?;
            let days = r.get(m::DAYS).map(|d| d.as_int().filter(|d| (1..=DAYS_MAX).contains(d)).ok_or(Fault::Schedule)).transpose()?;
            if days.is_none() && i != last { Err(Fault::Schedule) } else { Ok(Segment { bps, days }) }
        })
        .collect()
}

enum Named<'a> {
    Address(String),
    Split(&'a Value),
}

fn named(v: &Value) -> Result<Named<'_>, Fault> {
    match (v.get(m::SPLIT), v.get(m::PAYOUT)) {
        (None, Some(_)) => address(v, m::PAYOUT, Fault::Target).map(Named::Address),
        (Some(s), None) if s.is_obj() => Ok(Named::Split(s)),
        _ => Err(Fault::Target),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Carrier {
    Guild,
    Judge,
}

fn referral(v: &Value, carrier: Carrier) -> Result<Referral, Fault> {
    let chain_id = int(v, m::CHAIN_ID, Fault::Chain)?;
    let broker = address(v, m::BROKER, Fault::Broker)?;
    let (from, until) = period(v)?;
    let schedule = schedule(v)?;
    let to = match named(v)? {
        Named::Address(_) if schedule.len() != 1 => return Err(Fault::Target),
        Named::Address(a) => ReferralTo::Address(a),
        Named::Split(s) => match (s.get(m::GUILD_PAYEE), s.get(m::GUILD_BPS)) {
            (None, None) => ReferralTo::Split { guild: None },
            (Some(_), Some(_)) if carrier == Carrier::Guild => {
                let payee = address(s, m::GUILD_PAYEE, Fault::Target)?;
                let bps = int(s, m::GUILD_BPS, Fault::Target)?;
                if bps < 1 || schedule.iter().any(|x| x.bps.saturating_add(bps) > BPS_MAX) {
                    return Err(Fault::Target);
                }
                ReferralTo::Split { guild: Some(Share { payee, bps }) }
            }
            _ => return Err(Fault::Target),
        },
    };
    let replaces = v.get(m::REPLACES).map(|_| hex32(v, m::REPLACES, Fault::Replaces)).transpose()?;
    Ok(Referral { chain_id, broker, from, until, schedule, to, replaces, note_md: note(v)? })
}

fn client(v: &Value) -> Result<Client, Fault> {
    let declaration = hex32(v, m::DECLARATION, Fault::Declaration)?;
    let client = address(v, m::CLIENT, Fault::Client)?;
    let until = v.get(m::UNTIL).map(|u| u.as_int().ok_or(Fault::Until)).transpose()?;
    Ok(Client { declaration, client, until })
}

fn dues(v: &Value) -> Result<Dues, Fault> {
    let chain_id = int(v, m::CHAIN_ID, Fault::Chain)?;
    let bps = int(v, m::BPS, Fault::Bps).and_then(|b| if (1..=BPS_MAX).contains(&b) { Ok(b) } else { Err(Fault::Bps) })?;
    let (from, until) = period(v)?;
    let to = match named(v)? {
        Named::Address(a) => DuesTo::Address(a),
        Named::Split(s) => DuesTo::Split { payee: address(s, m::PAYEE, Fault::Target)? },
    };
    Ok(Dues { chain_id, bps, from, until, to, note_md: note(v)? })
}

fn consent(v: &Value) -> Result<Consent, Fault> {
    Ok(Consent { replaces: hex32(v, m::REPLACES, Fault::Replaces)?, by: hex32(v, m::BY, Fault::By)? })
}

fn act_of(v: &Value) -> Result<Act, Fault> {
    v.get(m::ACT).and_then(Value::as_str).and_then(Act::of_word).ok_or(Fault::Act)
}

pub fn read_document(p: &Publication) -> Result<Document, Unread> {
    let early = |fault: Fault| Unread { fault, act: None };
    if hexform::encode(&galeed::cryptox::keccak256(&p.document)) != p.word {
        return Err(early(Fault::Hash));
    }
    let v = json::read_open(&p.document).filter(Value::is_obj).ok_or(early(Fault::Json))?;
    if v.get(m::KIND).and_then(Value::as_str) != Some(KIND) {
        return Err(early(Fault::Kind));
    }
    let act = act_of(&v).map_err(early)?;
    let read = || -> Result<Document, Fault> {
        if act == Act::Consent {
            return Ok(Document { issue: None, body: Body::Consent(consent(&v)?) });
        }
        let guild = v.get(m::GUILD).and_then(Value::as_str).filter(|g| *g == p.emitter).ok_or(Fault::Guild)?.to_string();
        let issue = Some(Issue { guild, issued: int(&v, m::ISSUED, Fault::Issued)? });
        let body = match act {
            Act::Referral => Body::Referral(referral(&v, Carrier::Guild)?),
            Act::Client => Body::Client(client(&v)?),
            Act::Dues | Act::Consent => Body::Dues(dues(&v)?),
        };
        Ok(Document { issue, body })
    };
    read().map_err(|fault| Unread { fault, act: Some(act) })
}

pub fn read_body(v: &Value) -> Result<Body, Fault> {
    match act_of(v)? {
        Act::Referral => referral(v, Carrier::Judge).map(Body::Referral),
        Act::Client => client(v).map(Body::Client),
        Act::Dues | Act::Consent => Err(Fault::Act),
    }
}

pub fn of_kind(document: &[u8]) -> bool {
    json::read_open(document).is_some_and(|v| v.get(m::KIND).and_then(Value::as_str) == Some(KIND))
}

fn s(x: &str) -> Value {
    Value::Str(x.to_string())
}

fn obj(members: Vec<(&str, Value)>) -> Value {
    Value::Obj(members.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

pub fn schedule_value(rows: &[Segment]) -> Value {
    Value::Arr(
        rows.iter()
            .map(|x| {
                let mut row = vec![(m::BPS, Value::Int(x.bps))];
                row.extend(x.days.map(|d| (m::DAYS, Value::Int(d))));
                obj(row)
            })
            .collect(),
    )
}

impl Body {
    pub fn act(&self) -> Act {
        match self {
            Body::Referral(_) => Act::Referral,
            Body::Client(_) => Act::Client,
            Body::Dues(_) => Act::Dues,
            Body::Consent(_) => Act::Consent,
        }
    }

    pub fn members(&self) -> Vec<(&'static str, Value)> {
        let mut out = Vec::new();
        match self {
            Body::Referral(r) => {
                out.extend([(m::CHAIN_ID, Value::Int(r.chain_id)), (m::BROKER, s(&r.broker)), (m::FROM, Value::Int(r.from)), (m::UNTIL, Value::Int(r.until)), (m::SCHEDULE, schedule_value(&r.schedule))]);
                out.push(match &r.to {
                    ReferralTo::Address(a) => (m::PAYOUT, s(a)),
                    ReferralTo::Split { guild: None } => (m::SPLIT, obj(Vec::new())),
                    ReferralTo::Split { guild: Some(g) } => (m::SPLIT, obj(vec![(m::GUILD_PAYEE, s(&g.payee)), (m::GUILD_BPS, Value::Int(g.bps))])),
                });
                out.extend(r.replaces.as_deref().map(|x| (m::REPLACES, s(x))));
                out.extend(r.note_md.as_deref().map(|x| (m::NOTE_MD, s(x))));
            }
            Body::Client(c) => {
                out.extend([(m::DECLARATION, s(&c.declaration)), (m::CLIENT, s(&c.client))]);
                out.extend(c.until.map(|u| (m::UNTIL, Value::Int(u))));
            }
            Body::Dues(d) => {
                out.extend([(m::CHAIN_ID, Value::Int(d.chain_id)), (m::BPS, Value::Int(d.bps)), (m::FROM, Value::Int(d.from)), (m::UNTIL, Value::Int(d.until))]);
                out.push(match &d.to {
                    DuesTo::Address(a) => (m::PAYOUT, s(a)),
                    DuesTo::Split { payee } => (m::SPLIT, obj(vec![(m::PAYEE, s(payee))])),
                });
                out.extend(d.note_md.as_deref().map(|x| (m::NOTE_MD, s(x))));
            }
            Body::Consent(c) => out.extend([(m::REPLACES, s(&c.replaces)), (m::BY, s(&c.by))]),
        }
        out
    }
}

fn unchecked(body: &Body) -> bool {
    let _ = body;
    false
}


fn read_back(read: Result<Body, Fault>, body: &Body) -> Result<(), Fault> {
    if unchecked(body) || read? == *body { Ok(()) } else { Err(Fault::Json) }
}

pub fn document_bytes(issue: Option<&Issue>, body: &Body) -> Result<Vec<u8>, Fault> {
    let mut members = vec![(m::KIND, s(KIND)), (m::ACT, s(body.act().word()))];
    if let Some(i) = issue.filter(|_| body.act() != Act::Consent) {
        members.extend([(m::GUILD, s(&i.guild)), (m::ISSUED, Value::Int(i.issued))]);
    }
    members.extend(body.members());
    let bytes = json::canonical(&obj(members)).map_err(|_| Fault::Json)?;
    let emitter = issue.map_or(ZERO, |i| i.guild.as_str());
    read_back(read_document(&Publication::of(emitter, 0, 0, &bytes)).map(|d| d.body).map_err(|u| u.fault), body)?;
    Ok(bytes)
}

pub fn entry_body(body: &Body) -> Result<Value, Fault> {
    let mut members = vec![(m::ACT, s(body.act().word()))];
    members.extend(body.members());
    let v = obj(members);
    json::canonical(&v).map_err(|_| Fault::Json)?;
    read_back(read_body(&v), body)?;
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    const B: &str = "0x00000000000000000000000000000000000000b1";
    const G: &str = "0x00000000000000000000000000000000000000a1";

    fn declared() -> Referral {
        Referral { chain_id: 1, broker: B.into(), from: 10, until: 20, schedule: vec![Segment { bps: 9_000, days: Some(30) }, Segment { bps: 100, days: None }], to: ReferralTo::Split { guild: Some(Share { payee: G.into(), bps: 1_000 }) }, replaces: None, note_md: Some("约定".into()) }
    }

    #[test]
    fn what_the_desk_writes_its_own_reading_reads_back() {
        let issue = Issue { guild: G.into(), issued: 7 };
        let id = format!("0x{}", "5a".repeat(32));
        let all = [
            Body::Referral(declared()),
            Body::Referral(Referral { to: ReferralTo::Address(B.into()), schedule: vec![Segment { bps: 1, days: None }], replaces: Some(id.clone()), note_md: None, ..declared() }),
            Body::Client(Client { declaration: id.clone(), client: B.into(), until: None }),
            Body::Dues(Dues { chain_id: 1, bps: 10_000, from: 0, until: 1, to: DuesTo::Split { payee: G.into() }, note_md: None }),
            Body::Consent(Consent { replaces: id.clone(), by: id.clone() }),
        ];
        for b in &all {
            let bytes = document_bytes(Some(&issue), b).expect("bytes");
            assert_eq!(json::accept(&bytes).map(|v| json::canon_bytes(&v)).as_deref(), Ok(bytes.as_slice()), "canonical bytes");
            let p = Publication::of(G, 3, 4, &bytes);
            assert_eq!(read_document(&p).map(|d| d.body), Ok(b.clone()));
        }
    }

    #[test]
    fn a_document_the_desks_own_reading_refuses_is_never_made() {
        let issue = Issue { guild: G.into(), issued: 7 };
        let refused = |b: Body| document_bytes(Some(&issue), &b).unwrap_err();
        assert_eq!(refused(Body::Referral(Referral { to: ReferralTo::Split { guild: Some(Share { payee: G.into(), bps: 1_001 }) }, ..declared() })), Fault::Target, "victim: a guild whose own share leaves the first segment above the whole");
        assert_eq!(refused(Body::Referral(Referral { until: 10, ..declared() })), Fault::Period);
        assert_eq!(refused(Body::Referral(Referral { broker: B.to_uppercase().replace("0X", "0x"), ..declared() })), Fault::Broker);
        assert_eq!(refused(Body::Referral(Referral { to: ReferralTo::Address(G.into()), ..declared() })), Fault::Target, "an address takes one segment");
        assert_eq!(entry_body(&Body::Referral(declared())), Err(Fault::Target), "a judge declares no guild's share");
        assert_eq!(entry_body(&Body::Dues(Dues { chain_id: 1, bps: 1, from: 0, until: 1, to: DuesTo::Address(G.into()), note_md: None })), Err(Fault::Act), "a judge takes no dues");
        assert_eq!(refused(Body::Referral(Referral { chain_id: json::INT_MAX + 1, ..declared() })), Fault::Json);
    }

    #[test]
    fn a_document_of_a_later_version_or_another_guild_is_not_read() {
        let doc = |kind: &str, guild: &str| format!(r#"{{"act":"consent","by":"0x{0}","guild":"{guild}","kind":"{kind}","replaces":"0x{0}"}}"#, "11".repeat(32)).into_bytes();
        let read = |b: &[u8]| read_document(&Publication::of(B, 1, 1, b)).map_err(|u| (u.fault, u.act)).map(|d| d.body.act());
        assert_eq!(read(&doc("galeed.payout/2", G)), Err((Fault::Kind, None)));
        assert_eq!(read(&doc(KIND, G)), Ok(Act::Consent), "a consent names no guild that is read");
        let dues = document_bytes(Some(&Issue { guild: G.into(), issued: 1 }), &Body::Dues(Dues { chain_id: 1, bps: 1, from: 0, until: 1, to: DuesTo::Address(B.into()), note_md: None })).unwrap();
        assert_eq!(read(&dues), Err((Fault::Guild, Some(Act::Dues))), "published by another address");
        let mut p = Publication::of(G, 1, 1, &dues);
        p.word = format!("0x{}", "00".repeat(32));
        assert_eq!(read_document(&p).unwrap_err().fault, Fault::Hash);
    }
}
