use super::*;

pub const KIND_REFERRAL: &str = "galeed-desk.referral/1";
pub const KIND_CLIENT: &str = "galeed-desk.referral-client/1";
pub const B_REFERRAL: &str = "referral";
pub const B_REFERRAL_CLIENT: &str = "referralClient";
pub const KIND_DUES: &str = "galeed-desk.dues/1";

pub mod m {
    pub const CHAIN_ID: &str = "chainId";
    pub const BROKER: &str = "broker";
    pub const BROKER_BPS: &str = "brokerBps";
    pub const FROM: &str = "from";
    pub const UNTIL: &str = "until";
    pub const CLIENT_DAYS: &str = "clientDays";
    pub const PAYOUT: &str = "payout";
    pub const REPLACES: &str = "replaces";
    pub const CONSENT_TX: &str = "consentTx";
    pub const CLIENT: &str = "client";
    pub const DECLARATION: &str = "declaration";
    pub const NOTE_MD: &str = "note_md";
    pub const KIND: &str = "kind";
    pub const GUILD: &str = "guild";
    pub const ISSUED: &str = "issued";
    pub const DUES_BPS: &str = "duesBps";
}

pub const BPS_MAX: u64 = 10_000;
pub const CLIENT_DAYS_MAX: u64 = 36_500;
pub const DAY: u64 = 86_400;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Terms {
    pub chain_id: u64,
    pub broker: String,
    pub bps: u64,
    pub from: u64,
    pub until: u64,
    pub client_days: u64,
    pub payout: String,
    pub replaces: Option<String>,
    pub consent_tx: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Client {
    pub declaration: String,
    pub client: String,
    pub until: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dues {
    pub chain_id: u64,
    pub payout: String,
    pub bps: u64,
    pub from: u64,
    pub until: u64,
}

impl Dues {
    pub fn members(&self) -> Vec<(String, Value)> {
        let mut out = vec![
            (m::CHAIN_ID.to_string(), Value::Int(self.chain_id)),
            (m::DUES_BPS.to_string(), Value::Int(self.bps)),
            (m::FROM.to_string(), Value::Int(self.from)),
            (m::PAYOUT.to_string(), cmd::s(&lower(&self.payout))),
            (m::UNTIL.to_string(), Value::Int(self.until)),
        ];
        out.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
        out
    }

    pub fn read(v: &Value) -> Result<Dues, Unread> {
        let chain_id = int(v.get(m::CHAIN_ID)).ok_or(m::CHAIN_ID)?;
        let payout = nonzero20(v.get(m::PAYOUT)).ok_or(m::PAYOUT)?;
        let bps = int(v.get(m::DUES_BPS)).filter(|b| (1..=BPS_MAX).contains(b)).ok_or(m::DUES_BPS)?;
        let from = int(v.get(m::FROM)).ok_or(m::FROM)?;
        let until = int(v.get(m::UNTIL)).filter(|u| *u > from).ok_or(m::UNTIL)?;
        Ok(Dues { chain_id, payout, bps, from, until })
    }
}

pub type Unread = &'static str;

fn lower(s: &str) -> String {
    s.to_ascii_lowercase()
}

fn nonzero20(v: Option<&Value>) -> Option<String> {
    let s = v?.as_str()?;
    (hexform::is_hex20(s) && s.trim_start_matches("0x").bytes().any(|b| b != b'0')).then(|| s.to_string())
}

fn hex32(v: Option<&Value>) -> Option<String> {
    v?.as_str().filter(|s| hexform::is_hex32(s)).map(str::to_string)
}

fn int(v: Option<&Value>) -> Option<u64> {
    v?.as_int()
}

impl Terms {
    pub fn members(&self) -> Vec<(String, Value)> {
        let mut out = vec![
            (m::BROKER.to_string(), cmd::s(&lower(&self.broker))),
            (m::BROKER_BPS.to_string(), Value::Int(self.bps)),
            (m::CHAIN_ID.to_string(), Value::Int(self.chain_id)),
            (m::CLIENT_DAYS.to_string(), Value::Int(self.client_days)),
            (m::FROM.to_string(), Value::Int(self.from)),
            (m::PAYOUT.to_string(), cmd::s(&lower(&self.payout))),
            (m::UNTIL.to_string(), Value::Int(self.until)),
        ];
        if let Some(r) = &self.replaces {
            out.push((m::REPLACES.to_string(), cmd::s(&lower(r))));
        }
        if let Some(t) = &self.consent_tx {
            out.push((m::CONSENT_TX.to_string(), cmd::s(&lower(t))));
        }
        out.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
        out
    }

    pub fn read(v: &Value) -> Result<Terms, Unread> {
        let chain_id = int(v.get(m::CHAIN_ID)).ok_or(m::CHAIN_ID)?;
        let broker = nonzero20(v.get(m::BROKER)).ok_or(m::BROKER)?;
        let bps = int(v.get(m::BROKER_BPS)).filter(|b| (1..=BPS_MAX).contains(b)).ok_or(m::BROKER_BPS)?;
        let from = int(v.get(m::FROM)).ok_or(m::FROM)?;
        let until = int(v.get(m::UNTIL)).filter(|u| *u > from).ok_or(m::UNTIL)?;
        let client_days = int(v.get(m::CLIENT_DAYS)).filter(|d| (1..=CLIENT_DAYS_MAX).contains(d)).ok_or(m::CLIENT_DAYS)?;
        let payout = nonzero20(v.get(m::PAYOUT)).ok_or(m::PAYOUT)?;
        let replaces = match v.get(m::REPLACES) {
            None => None,
            got => Some(hex32(got).ok_or(m::REPLACES)?),
        };
        let consent_tx = match v.get(m::CONSENT_TX) {
            None => None,
            got => Some(hex32(got).ok_or(m::CONSENT_TX)?),
        };
        if replaces.is_some() != consent_tx.is_some() {
            return Err(if replaces.is_some() { m::CONSENT_TX } else { m::REPLACES });
        }
        Ok(Terms { chain_id, broker, bps, from, until, client_days, payout, replaces, consent_tx })
    }
}

impl Client {
    fn read_members(v: &Value, declaration: String) -> Result<Client, Unread> {
        let client = nonzero20(v.get(m::CLIENT)).ok_or(m::CLIENT)?;
        let until = int(v.get(m::UNTIL)).ok_or(m::UNTIL)?;
        Ok(Client { declaration, client, until })
    }
}

pub fn declaration_doc(guild: &str, issued: u64, terms: &Terms, note_md: Option<&str>) -> Result<Vec<u8>, galeed::token::Token> {
    let mut members = terms.members();
    members.push((m::GUILD.to_string(), cmd::s(&lower(guild))));
    members.push((m::ISSUED.to_string(), Value::Int(issued)));
    members.push((m::KIND.to_string(), cmd::s(KIND_REFERRAL)));
    if let Some(n) = note_md.filter(|n| !n.is_empty()) {
        members.push((m::NOTE_MD.to_string(), cmd::s(n)));
    }
    members.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    json::canonical(&Value::Obj(members))
}

pub fn client_doc(guild: &str, issued: u64, c: &Client) -> Result<Vec<u8>, galeed::token::Token> {
    let mut members = vec![
        (m::CLIENT.to_string(), cmd::s(&lower(&c.client))),
        (m::DECLARATION.to_string(), cmd::s(&lower(&c.declaration))),
        (m::GUILD.to_string(), cmd::s(&lower(guild))),
        (m::ISSUED.to_string(), Value::Int(issued)),
        (m::KIND.to_string(), cmd::s(KIND_CLIENT)),
        (m::UNTIL.to_string(), Value::Int(c.until)),
    ];
    members.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    json::canonical(&Value::Obj(members))
}

pub fn dues_doc(guild: &str, issued: u64, dues: &Dues, note_md: Option<&str>) -> Result<Vec<u8>, galeed::token::Token> {
    let mut members = dues.members();
    members.push((m::GUILD.to_string(), cmd::s(&lower(guild))));
    members.push((m::ISSUED.to_string(), Value::Int(issued)));
    members.push((m::KIND.to_string(), cmd::s(KIND_DUES)));
    if let Some(n) = note_md.filter(|n| !n.is_empty()) {
        members.push((m::NOTE_MD.to_string(), cmd::s(n)));
    }
    members.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    json::canonical(&Value::Obj(members))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuildDoc {
    Declaration { guild: String, terms: Terms, note_md: Option<String> },
    Client { guild: String, client: Client },
    Dues { guild: String, dues: Result<Dues, Unread>, note_md: Option<String> },
}

pub fn guild_doc(p: &ro::Publication) -> Option<Result<GuildDoc, Unread>> {
    match ro::decode(p) {
        Ok(ro::Doc::Unknown(k)) if k == KIND_REFERRAL || k == KIND_CLIENT || k == KIND_DUES => {}
        _ => return None,
    }
    let Some(v) = json::read_open(&p.document) else { return Some(Err(m::KIND)) };
    let kind = v.get(m::KIND).and_then(Value::as_str).unwrap_or_default().to_string();
    let read = || -> Result<GuildDoc, Unread> {
        let guild = v.get(m::GUILD).and_then(Value::as_str).filter(|g| hexform::is_hex20(g)).ok_or(m::GUILD)?.to_string();
        int(v.get(m::ISSUED)).ok_or(m::ISSUED)?;
        let note = || match v.get(m::NOTE_MD) {
            None => Ok(None),
            Some(Value::Str(s)) => Ok(Some(s.clone())),
            Some(_) => Err(m::NOTE_MD),
        };
        if kind == KIND_DUES {
            return Ok(GuildDoc::Dues { guild, dues: Dues::read(&v).and_then(|d| note().map(|_| d)), note_md: note().ok().flatten() });
        }
        if kind == KIND_REFERRAL {
            let terms = Terms::read(&v)?;
            let note_md = match v.get(m::NOTE_MD) {
                None => None,
                Some(Value::Str(s)) => Some(s.clone()),
                Some(_) => return Err(m::NOTE_MD),
            };
            Ok(GuildDoc::Declaration { guild, terms, note_md })
        } else {
            let declaration = hex32(v.get(m::DECLARATION)).ok_or(m::DECLARATION)?;
            Ok(GuildDoc::Client { guild, client: Client::read_members(&v, declaration)? })
        }
    };
    Some(read())
}

pub fn doc_refusal(doc: &[u8], guild: &str, kind: &str) -> Option<Unread> {
    match guild_doc(&ro::Publication::of(&lower(guild), 0, 0, doc)) {
        None => Some(m::KIND),
        Some(Err(name)) => Some(name),
        Some(Ok(GuildDoc::Declaration { guild: g, .. })) if kind == KIND_REFERRAL => (g != lower(guild)).then_some(m::GUILD),
        Some(Ok(GuildDoc::Client { guild: g, .. })) if kind == KIND_CLIENT => (g != lower(guild)).then_some(m::GUILD),
        Some(Ok(GuildDoc::Dues { dues: Err(name), .. })) if kind == KIND_DUES => Some(name),
        Some(Ok(GuildDoc::Dues { guild: g, .. })) if kind == KIND_DUES => (g != lower(guild)).then_some(m::GUILD),
        Some(Ok(_)) => Some(m::KIND),
    }
}


pub fn declaration_body(note_md: String, subject: &str, terms: &Terms) -> Value {
    cmd::with(crate::v1::annotation_body(note_md, Some(lower(subject))), B_REFERRAL, Value::Obj(terms.members()))
}

pub fn client_body(note_md: String, c: &Client) -> Value {
    let inner = Value::Obj(vec![(m::CLIENT.to_string(), cmd::s(&lower(&c.client))), (m::UNTIL.to_string(), Value::Int(c.until))]);
    cmd::with(crate::v1::annotation_body(note_md, Some(lower(&c.declaration))), B_REFERRAL_CLIENT, inner)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JudgeNote {
    Declaration(Terms),
    Client(Client),
}

pub fn judge_note(body: &Value) -> Option<Result<JudgeNote, Unread>> {
    if let Some(t) = body.get(B_REFERRAL) {
        return Some(Terms::read(t).map(JudgeNote::Declaration));
    }
    let c = body.get(B_REFERRAL_CLIENT)?;
    let Some(subject) = hex32(body.get(n::B_SUBJECT)) else { return Some(Err(n::B_SUBJECT)) };
    Some(Client::read_members(c, subject).map(JudgeNote::Client))
}

pub fn plain_annotation(body: &Value) -> bool {
    body.as_obj().is_some_and(|m| m.iter().all(|(k, _)| k == n::B_SUBJECT || k == n::B_NOTE_MD))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressFault {
    Empty,
    Shape,
    NoChecksum,
    Checksum,
    Zero,
}

impl AddressFault {
    pub fn word(self) -> &'static str {
        match self {
            AddressFault::Empty => "empty",
            AddressFault::Shape => "shape",
            AddressFault::NoChecksum => "no-checksum",
            AddressFault::Checksum => "checksum",
            AddressFault::Zero => "zero",
        }
    }
}

pub fn checksum(lower40: &str) -> String {
    let h = cryptox::keccak256(lower40.as_bytes());
    let mut out = String::from("0x");
    for (i, ch) in lower40.chars().enumerate() {
        let nibble = (h[i / 2] >> if i % 2 == 0 { 4 } else { 0 }) & 0x0f;
        out.push(if ch.is_ascii_alphabetic() && nibble >= 8 { ch.to_ascii_uppercase() } else { ch });
    }
    out
}

pub fn read_address(raw: &str, strict: bool) -> Result<String, AddressFault> {
    let v = raw.trim();
    if v.is_empty() {
        return Err(AddressFault::Empty);
    }
    let body = v.strip_prefix("0x").filter(|b| b.len() == 40 && b.bytes().all(|c| c.is_ascii_hexdigit())).ok_or(AddressFault::Shape)?;
    let lowered = body.to_ascii_lowercase();
    let one_case = body == lowered || body == body.to_ascii_uppercase();
    if one_case {
        if strict && body.bytes().any(|c| c.is_ascii_alphabetic()) {
            return Err(AddressFault::NoChecksum);
        }
    } else if checksum(&lowered) != v {
        return Err(AddressFault::Checksum);
    }
    if lowered.bytes().all(|c| c == b'0') {
        return Err(AddressFault::Zero);
    }
    Ok(format!("0x{lowered}"))
}

pub fn consent_tx_of(raw: &str) -> Option<String> {
    let v = raw.trim();
    let body = v.strip_prefix("0x")?;
    (body.len() == 64 && body.bytes().all(|c| c.is_ascii_hexdigit())).then(|| format!("0x{}", body.to_ascii_lowercase()))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed<T> {
    pub item: T,
    pub id: String,
    pub block: u64,
    pub order: u64,
    pub at: Option<u64>,
    pub tx: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Issued {
    pub declarations: Vec<Placed<Terms>>,
    pub clients: Vec<Placed<Client>>,
    pub dues: Vec<Placed<Result<Dues, Unread>>>,
    pub notes: Vec<(String, String)>,
    pub unread: Vec<(String, Unread)>,
}

pub fn guild_issued(logs: &ro::Logs, guild: &str, txs: &std::collections::BTreeMap<(u64, u64), String>) -> Issued {
    let record: Vec<String> = ro::record_keys(logs, &lower(guild));
    let mut out = Issued::default();
    let mut pubs: Vec<&ro::Publication> = logs.publications.iter().filter(|p| record.iter().any(|k| k.eq_ignore_ascii_case(&p.emitter))).collect();
    pubs.sort_by_key(|p| (p.block_number, p.log_index));
    let mut seen: Vec<String> = Vec::new();
    for p in pubs {
        let Some(read) = guild_doc(p) else { continue };
        if seen.contains(&p.word) {
            continue;
        }
        seen.push(p.word.clone());
        let doc = match read {
            Ok(d) => d,
            Err(name) => {
                out.unread.push((p.word.clone(), name));
                continue;
            }
        };
        let emitted = |g: &str| g.eq_ignore_ascii_case(&p.emitter) && ro::current_at(logs, &p.emitter, (p.block_number, p.log_index)).eq_ignore_ascii_case(&p.emitter);
        let tx = txs.get(&(p.block_number, p.log_index)).cloned();
        match doc {
            GuildDoc::Declaration { guild: g, terms, note_md } if emitted(&g) => {
                if let Some(n) = note_md.filter(|n| !n.is_empty()) {
                    out.notes.push((p.word.clone(), n));
                }
                out.declarations.push(Placed { item: terms, id: p.word.clone(), block: p.block_number, order: p.log_index, at: None, tx });
            }
            GuildDoc::Client { guild: g, client } if emitted(&g) => out.clients.push(Placed { item: client, id: p.word.clone(), block: p.block_number, order: p.log_index, at: None, tx }),
            GuildDoc::Dues { guild: g, dues, note_md } if emitted(&g) => {
                if let Some(n) = note_md.filter(|n| !n.is_empty()) {
                    out.notes.push((p.word.clone(), n));
                }
                out.dues.push(Placed { item: dues, id: p.word.clone(), block: p.block_number, order: p.log_index, at: None, tx });
            }
            _ => out.unread.push((p.word.clone(), m::GUILD)),
        }
    }
    out
}

pub fn registry_txs(logs: &[Value]) -> std::collections::BTreeMap<(u64, u64), String> {
    logs.iter()
        .filter_map(|l| {
            let pos = super::fetch::log_position(l)?;
            let tx = l.get("transactionHash").and_then(Value::as_str).filter(|t| hexform::is_hex32(&lower(t)))?;
            Some((pos, lower(tx)))
        })
        .collect()
}

pub fn judge_issued(entries: &[(Vec<u8>, Option<(u64, u64)>, Option<String>)]) -> Issued {
    let mut out = Issued::default();
    for (bytes, placed, tx) in entries {
        let Ok(e) = galeed::envelope::accept(bytes) else { continue };
        let id = hexform::encode(&e.entry_id);
        let Some(body) = e.body_of_type(galeed::body::ANNOTATION) else { continue };
        let seq = e.value.get(galeed::envelope::KEYS[3]).and_then(Value::as_int).unwrap_or(u64::MAX);
        let Some(read) = judge_note(body) else { continue };
        let note = match read {
            Ok(n) => n,
            Err(name) => {
                out.unread.push((id, name));
                continue;
            }
        };
        let (block, at) = placed.map_or((0, None), |(b, t)| (b, Some(t)));
        if let (JudgeNote::Declaration(_), Some(words)) = (&note, body.get(n::B_NOTE_MD).and_then(Value::as_str)) {
            if let Some((_, own)) = words.split_once("\n\n") {
                out.notes.push((id.clone(), own.to_string()));
            }
        }
        match note {
            JudgeNote::Declaration(t) => out.declarations.push(Placed { item: t, id, block, order: seq, at, tx: tx.clone() }),
            JudgeNote::Client(c) => out.clients.push(Placed { item: c, id, block, order: seq, at, tx: tx.clone() }),
        }
    }
    out
}

pub fn note_first_line(words: &str, user_md: &str) -> String {
    if user_md.trim().is_empty() {
        words.to_string()
    } else {
        format!("{words}\n\n{user_md}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terms() -> Terms {
        Terms { chain_id: 11155111, broker: "0x1111111111111111111111111111111111111111".into(), bps: 1250, from: 100, until: 200, client_days: 90, payout: "0x2222222222222222222222222222222222222222".into(), replaces: None, consent_tx: None }
    }

    #[test]
    fn the_checksum_form_is_eip55s() {
        for a in ["0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed", "0xfB6916095ca1df60bB79Ce92cE3Ea74c37c5d359", "0xdbF03B407c01E7cD3CBea99509d93f8DDDC8C6FB", "0xD1220A0cf47c7B9Be7A2E6BA89F429762e7b9aDb"] {
            assert_eq!(checksum(&a[2..].to_ascii_lowercase()), a);
            assert_eq!(read_address(a, true).unwrap(), a.to_ascii_lowercase());
        }
    }

    #[test]
    fn an_address_reads_by_its_form() {
        let good = "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed";
        let low = good.to_ascii_lowercase();
        let flipped = "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAeD";
        assert_eq!(read_address(&low, false).unwrap(), low);
        assert_eq!(read_address(&low, true), Err(AddressFault::NoChecksum));
        assert_eq!(read_address(flipped, false), Err(AddressFault::Checksum));
        assert_eq!(read_address(flipped, true), Err(AddressFault::Checksum));
        assert_eq!(read_address("0x0000000000000000000000000000000000000000", true), Err(AddressFault::Zero));
        assert_eq!(read_address("0x12", false), Err(AddressFault::Shape));
        assert_eq!(read_address("  ", false), Err(AddressFault::Empty));
    }

    #[test]
    fn a_guild_declaration_is_read_back_as_written() {
        let g = "0x3333333333333333333333333333333333333333";
        let bytes = declaration_doc(g, 50, &terms(), Some("细则")).unwrap();
        assert_eq!(doc_refusal(&bytes, g, KIND_REFERRAL), None);
        assert_eq!(doc_refusal(&bytes, "0x4444444444444444444444444444444444444444", KIND_REFERRAL), Some(m::GUILD));
        assert_eq!(doc_refusal(&bytes, g, KIND_CLIENT), Some(m::KIND));
        let mut bad = terms();
        bad.bps = 0;
        assert_eq!(doc_refusal(&declaration_doc(g, 50, &bad, None).unwrap(), g, KIND_REFERRAL), Some(m::BROKER_BPS));
        let mut half = terms();
        half.replaces = Some(format!("0x{}", "ab".repeat(32)));
        assert_eq!(doc_refusal(&declaration_doc(g, 50, &half, None).unwrap(), g, KIND_REFERRAL), Some(m::CONSENT_TX));
        let c = Client { declaration: format!("0x{}", "cd".repeat(32)), client: "0x5555555555555555555555555555555555555555".into(), until: 300 };
        assert_eq!(doc_refusal(&client_doc(g, 60, &c).unwrap(), g, KIND_CLIENT), None);
    }

    #[test]
    fn the_two_kinds_are_no_roster_candidate() {
        let g = "0x3333333333333333333333333333333333333333";
        let p = ro::Publication::of(g, 1, 0, &declaration_doc(g, 50, &terms(), None).unwrap());
        for k in [ro::Kind::Roster, ro::Kind::Guildcard, ro::Kind::Judge, ro::Kind::Guildamanah] {
            assert!(!ro::of_kind(&p, k));
        }
    }

    #[test]
    fn a_guilds_declarations_read_whatever_its_rosters_state() {
        let (g1, g2) = ("0x3333333333333333333333333333333333333333", "0x4444444444444444444444444444444444444444");
        let d1 = declaration_doc(g1, 10, &terms(), None).unwrap();
        let mut later = terms();
        later.from = 300;
        later.until = 400;
        let d2 = declaration_doc(g2, 20, &later, None).unwrap();
        let none = std::collections::BTreeMap::new();
        let unreadable = ro::Logs { publications: vec![ro::Publication::of(g1, 5, 0, b"not json"), ro::Publication::of(g1, 6, 0, &d1)], ..ro::Logs::default() };
        assert_eq!(guild_issued(&unreadable, g1, &none).declarations.len(), 1, "名单读不出");
        let retired = ro::Logs { publications: vec![ro::Publication::of(g1, 6, 0, &d1)], statuses: vec![ro::Status { emitter: g1.into(), block_number: 7, log_index: 0, active: false }], ..ro::Logs::default() };
        assert_eq!(guild_issued(&retired, g1, &none).declarations.len(), 1, "行会已停");
        let moved = ro::Logs {
            publications: vec![ro::Publication::of(g1, 6, 0, &d1), ro::Publication::of(g2, 12, 0, &d2)],
            declarations: vec![ro::Declaration { emitter: g1.into(), block_number: 8, log_index: 0, to: g2.into() }],
            accessions: vec![ro::Accession { emitter: g2.into(), block_number: 9, log_index: 0, holder: g1.into(), root: g1.into() }],
            ..ro::Logs::default()
        };
        let got = guild_issued(&moved, g1, &none);
        assert_eq!(got.declarations.iter().map(|d| d.block).collect::<Vec<_>>(), vec![6, 12], "行会换了地址:旧钥那一份与新钥那一份都是本会的");
    }

    #[test]
    fn a_judge_declaration_body_reads_back() {
        let v = format!("0x{}", "11".repeat(32));
        let b = declaration_body("中间人 · 12.5%".into(), &v, &terms());
        assert!(galeed::body::check(galeed::body::ANNOTATION, &b));
        assert_eq!(judge_note(&b), Some(Ok(JudgeNote::Declaration(terms()))));
        assert!(!plain_annotation(&b));
        let c = Client { declaration: v.clone(), client: "0x5555555555555555555555555555555555555555".into(), until: 9 };
        let cb = client_body("客户".into(), &c);
        assert_eq!(judge_note(&cb), Some(Ok(JudgeNote::Client(c))));
        assert!(plain_annotation(&crate::v1::annotation_body("x".into(), Some(v))));
        assert!(!plain_annotation(&crate::v7::leave_body("x".into(), "galeed:guild:1:0x3333333333333333333333333333333333333333")));
    }

    #[test]
    fn a_consent_transaction_is_judged_by_its_form() {
        assert_eq!(consent_tx_of(&format!("0x{}", "AB".repeat(32))), Some(format!("0x{}", "ab".repeat(32))));
        assert_eq!(consent_tx_of("0x12"), None);
        assert_eq!(consent_tx_of(&format!("0x{}", "zz".repeat(32))), None);
    }
}
