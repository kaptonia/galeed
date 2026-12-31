use crate::amanah;
use galeed::json::Value;
use galeed_venue::seat::field;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Text,
    Entry,
}

impl Key {
    pub fn name(self) -> &'static str {
        match self {
            Key::Text => galeed_cli::names::HIT_TEXT,
            Key::Entry => galeed_cli::names::HIT_ENTRY_ID,
        }
    }
    pub const ALL: [Key; 2] = [Key::Text, Key::Entry];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub key: Key,
    pub entry_id: String,
    pub version: u64,
    pub track: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Indexed {
    pub entry_id: String,
    pub version: u64,
    pub track: String,
    pub text_sha256: String,
    pub offered: bool,
    pub body: Option<Value>,
    pub anchored_on: Option<u64>,
    pub anchored: Vec<u64>,
}

pub fn index(versions: &[amanah::Version], offered: &std::collections::BTreeSet<String>, anchored_on: &dyn Fn(&str) -> Option<u64>) -> Vec<Indexed> {
    index_on(versions, offered, anchored_on, &|_: &str| Vec::new())
}

pub fn index_on(versions: &[amanah::Version], offered: &std::collections::BTreeSet<String>, anchored_on: &dyn Fn(&str) -> Option<u64>, chains_of: &dyn Fn(&str) -> Vec<u64>) -> Vec<Indexed> {
    versions
        .iter()
        .map(|v| Indexed {
            anchored: {
                let mut c = chains_of(&v.entry_id);
                c.extend(anchored_on(&v.entry_id));
                c.sort();
                c.dedup();
                c
            },
            entry_id: v.entry_id.clone(),
            version: v.version,
            track: v.track.clone(),
            text_sha256: v.text_sha256.clone(),
            offered: v.track == galeed_cli::names::TRACK_PERSONAL && offered.contains(&v.entry_id.to_ascii_lowercase()),
            body: Some(v.body.clone()),
            anchored_on: anchored_on(&v.entry_id),
        })
        .collect()
}

pub fn offered_here(data: &std::path::Path, address: &str) -> Result<std::collections::BTreeSet<String>, String> {
    offered_on(data, address, &Default::default(), 0)
}

pub fn offered_on(data: &std::path::Path, address: &str, book: &galeed_roster::Logs, _chain: u64) -> Result<std::collections::BTreeSet<String>, String> {
    let lineage = crate::ledger::seat_lineage(data, address, address)?;
    let entries: Vec<Vec<u8>> = crate::ledger::read(data, address).rows().map(|r| r.iter().map(|x| x.bytes.clone()).collect()).unwrap_or_default();
    let handed = galeed_cli::ledger::handed_keys(&entries);
    Ok(galeed_cli::v3::provided(book, address, &lineage, &handed, &amanah::stored_docs(data, address)))
}

pub fn offered_read(data: &std::path::Path, address: &str, wire: &crate::publish::Wire, versions: &[amanah::Version], local: std::collections::BTreeSet<String>) -> Result<std::collections::BTreeSet<String>, String> {
    let unoffered = versions.iter().any(|v| v.track == galeed_cli::names::TRACK_PERSONAL && !local.contains(&v.entry_id.to_ascii_lowercase()));
    if !unoffered {
        return Ok(local);
    }
    let (net, eps) = crate::publish::Line::Wire(wire).open(wire.chain_id)?;
    let logs = if wire.registry.trim().is_empty() {
        galeed_cli::v4::chain_record_logs(&net, &eps, wire.chain_id, address)
    } else {
        galeed_cli::v4::identity_logs(&net, &eps, wire.chain_id, &wire.registry, eps.start(wire.chain_id), &[address.to_string()]).map(|(l, _)| l)
    };
    let mut got = offered_on(data, address, &logs.map_err(|f| crate::publish::says_of(&f))?, wire.chain_id)?;
    got.extend(local);
    Ok(got)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Frozen {
    Hit(Hit),
    NotOffered(Hit),
    GuildCopy,
    Unknown,
}

pub use galeed_cli::v3::Terms;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rested {
    pub on: Frozen,
    pub own: Option<Value>,
}

impl Rested {
    pub fn hit(&self) -> Option<&Hit> {
        match &self.on {
            Frozen::Hit(h) | Frozen::NotOffered(h) => Some(h),
            Frozen::GuildCopy | Frozen::Unknown => None,
        }
    }

    pub fn pool(&self) -> Option<&str> {
        self.hit().map(|h| h.track.as_str()).filter(|t| *t != galeed_cli::names::TRACK_PERSONAL)
    }

    pub fn unplaced(&self) -> bool {
        self.hit().is_some_and(|h| h.version == UNPLACED)
    }
}

fn versions_in(index: &[Indexed]) -> (Vec<galeed_cli::v3::Version>, std::collections::BTreeSet<String>) {
    (index.iter().filter_map(|i| galeed_cli::v3::version_of_entry(i.body.as_ref()?, &i.entry_id)).collect(), index.iter().filter(|i| i.offered).map(|i| i.entry_id.to_ascii_lowercase()).collect())
}

fn rests<'a>(word: &str, versions: &'a [galeed_cli::v3::Version], offered: &std::collections::BTreeSet<String>, terms: &Terms) -> galeed_cli::v3::Rests<'a> {
    galeed_cli::v3::rests(word, versions, offered, terms)
}


pub fn rested(index: &[Indexed], amanah_hash: &str, terms: &Terms) -> Rested {
    if amanah_hash.trim().is_empty() || is_zero_word(amanah_hash) {
        return Rested { on: Frozen::Unknown, own: None };
    }
    let (versions, offered) = versions_in(index);
    let r = rests(amanah_hash, &versions, &offered, terms);
    let as_hit = |key: Key, v: &galeed_cli::v3::Version| {
        let at = index.iter().find(|i| i.entry_id.eq_ignore_ascii_case(&v.entry_id));
        Hit { key, entry_id: at.map_or_else(|| v.entry_id.clone(), |i| i.entry_id.clone()), version: if r.apart { UNPLACED } else { at.map_or(0, |i| i.version) }, track: v.track.clone() }
    };
    let on = match r.on {
        galeed_cli::v3::Frozen::Named(v) => Frozen::Hit(as_hit(Key::Entry, v)),
        galeed_cli::v3::Frozen::Pool(v) => Frozen::Hit(as_hit(Key::Text, v)),
        galeed_cli::v3::Frozen::NotOffered(v) => Frozen::NotOffered(as_hit(Key::Entry, v)),
        galeed_cli::v3::Frozen::GuildCopy(_) => Frozen::GuildCopy,
        galeed_cli::v3::Frozen::Unknown => Frozen::Unknown,
    };
    let own = match r.on {
        galeed_cli::v3::Frozen::Pool(v) if r.own() => Some(v.quotes.clone()),
        _ => None,
    };
    Rested { on, own }
}


pub fn carried(index: &[Indexed], amanah_hash: &str) -> Result<(), &'static str> {
    let unpriced = Terms { quote_hash: "", token: "", chain: 0, contract: "", code_hash: "" };
    match rested(index, amanah_hash, &unpriced).on {
        Frozen::Hit(_) | Frozen::NotOffered(_) => Ok(()),
        Frozen::GuildCopy => Err(SAYS_GUILD_COPY),
        Frozen::Unknown => Err(SAYS_NO_HIT),
    }
}

pub fn terms_of<'a>(seat: &'a galeed_venue::seat::Seat, chain: u64, contract: &'a str, code_hash: &'a str) -> Terms<'a> {
    Terms { quote_hash: &seat.quote_hash, token: &seat.token, chain, contract, code_hash }
}

pub const UNPLACED: u64 = 0;

pub fn version_words(version: u64) -> String {
    use crate::lang::{fill1, t, Key};
    if version == UNPLACED { t(Key::VersionUnplaced).to_string() } else { fill1(Key::GuildVersion, &version.to_string()) }
}

pub fn is_zero_word(hex: &str) -> bool {
    let t = hex.trim().trim_start_matches("0x");
    !t.is_empty() && t.bytes().all(|b| b == b'0')
}

pub fn effective_chain(anchor_chain: Option<u64>, standard: bool, case_chain: u64) -> Option<u64> {
    if !standard {
        return Some(case_chain);
    }
    anchor_chain.filter(|n| *n != 0)
}

pub fn boundary_chain(anchored_on_case: bool, declared: Option<u64>, standard: bool, case_chain: u64) -> Option<u64> {
    if standard && anchored_on_case {
        return effective_chain(Some(case_chain), standard, case_chain);
    }
    effective_chain(declared, standard, case_chain)
}

pub fn declared_anchor_chain(body: &Value) -> Option<u64> {
    match body.get(amanah::member::ANCHOR_CHAIN) {
        Some(Value::Int(n)) if *n != 0 => Some(*n),
        _ => None,
    }
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Quote {
    NotFrozen,
    Agrees,
    NoShare,
    Differs { want: String, got: String },
    Unproven,
}

impl Quote {
    pub const fn name(&self) -> &'static str {
        match self {
            Quote::NotFrozen => "not-frozen",
            Quote::Agrees => "agrees",
            Quote::NoShare => "no-share",
            Quote::Differs { .. } => "differs",
            Quote::Unproven => "unproven",
        }
    }

    pub fn locked(&self) -> galeed_cli::v3::Locked {
        match self {
            Quote::Agrees => galeed_cli::v3::Locked::Own,
            Quote::NotFrozen => galeed_cli::v3::Locked::NoQuote,
            Quote::NoShare | Quote::Differs { .. } => galeed_cli::v3::Locked::Apart,
            Quote::Unproven => galeed_cli::v3::Locked::Unproven,
        }
    }

    pub fn disagrees(&self) -> bool {
        matches!(self, Quote::NoShare | Quote::Differs { .. })
    }
}

pub fn quote_check(shares: &[Share], terms: &Terms, quote_keys: &str) -> Quote {
    use galeed_cli::v3::{locked_on, quote_digest, Locked, Version};
    let quotes = shares.iter().map(|(k, b)| (k.clone(), b.as_ref().map_or(Value::Null, |b| Value::Str(galeed::hexform::encode(b))))).collect();
    let keys = Some(quote_keys.trim()).filter(|k| !k.is_empty()).map(str::to_string);
    let published = Version { entry_id: String::new(), text_sha256: String::new(), version: Value::Null, track: String::new(), quotes: Value::Obj(quotes), standards: vec![(terms.code_hash.to_ascii_lowercase(), keys)] };
    match locked_on(&published, terms) {
        _ if !terms.priced() => Quote::NotFrozen,
        Locked::Own => Quote::Agrees,
        _ => quote_digest(&published, terms).map_or(Quote::NoShare, |got| Quote::Differs { want: terms.quote_hash.trim().to_string(), got }),
    }
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accept {
    Offer,
    Agrees,
    Differs,
}

impl Accept {
    pub const fn name(&self) -> &'static str {
        match self {
            Accept::Offer => "offer",
            Accept::Agrees => "agrees",
            Accept::Differs => "differs",
        }
    }
}

pub fn accept_check(accepted: u64, mode: &str) -> Accept {
    if accepted == 0 {
        return if mode == galeed_cli::names::MODE_VENUE { Accept::Differs } else { Accept::Offer };
    }
    Accept::Agrees
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    pub case_id: String,
    pub seat: u64,
    pub hit: Option<Hit>,
    pub guild_copy: bool,
    pub not_offered: bool,
    pub covenant: Option<Value>,
    pub quote_type: Option<String>,
    pub extra_type: Option<String>,
    pub chain: Option<u64>,
    pub quote: Quote,
    pub accept: Accept,
}

impl Resolved {
    pub fn apart(&self) -> bool {
        self.hit.is_some() && self.quote.disagrees()
    }

    pub fn locked(&self) -> galeed_cli::v3::Locked {
        if self.quote.disagrees() && !self.apart() { galeed_cli::v3::Locked::Unproven } else { self.quote.locked() }
    }

    pub fn ready_to_rule(&self) -> bool {
        self.not_ready().is_none()
    }

    pub fn not_ready(&self) -> Option<&'static str> {
        if self.hit.is_none() {
            return Some(if self.guild_copy { SAYS_GUILD_COPY } else { SAYS_NO_HIT });
        }
        match (&self.quote, self.accept) {
            (Quote::NoShare, _) => Some(SAYS_NO_SHARE),
            (Quote::Differs { .. }, _) => Some(SAYS_QUOTE),
            (Quote::Unproven, _) => Some(crate::offers::SAYS_UNREAD),
            (_, Accept::Differs) => Some(SAYS_ACCEPT),
            _ => None,
        }
    }

    pub fn note(&self) -> Option<&'static str> {
        (self.hit.is_some() && self.not_offered).then_some(SAYS_NOT_OFFERED).or(self.copy_behind().then_some(SAYS_COPY_BEHIND))
    }

    pub fn copy_behind(&self) -> bool {
        self.quote == Quote::Agrees && self.hit.as_ref().is_some_and(|h| h.version == UNPLACED && h.track != galeed_cli::names::TRACK_PERSONAL)
    }

    pub fn version_words(&self) -> Option<String> {
        self.hit.as_ref().map(|h| if self.copy_behind() { crate::lang::t(crate::lang::Key::VersionCopyBehind).to_string() } else { version_words(h.version) })
    }

    pub fn says(&self) -> Option<&'static str> {
        if self.hit.is_none() {
            return Some(if self.guild_copy { SAYS_GUILD_COPY } else { SAYS_NO_HIT });
        }
        if self.chain.is_none() {
            return Some(SAYS_NO_CHAIN);
        }
        match (&self.quote, self.accept) {
            (Quote::NoShare, _) => Some(SAYS_NO_SHARE),
            (Quote::Differs { .. }, _) => Some(SAYS_QUOTE),
            (Quote::Unproven, _) => Some(crate::offers::SAYS_UNREAD),
            (_, Accept::Differs) => Some(SAYS_ACCEPT),
            _ => None,
        }
    }
}

pub fn not_to_rule(stage: crate::stage::Stage, r: Option<&Resolved>) -> Option<crate::lang::Key> {
    if stage.offered() || stage.ended() {
        return Some(crate::lang::Key::CasesDetailNotToRule);
    }
    if stage.past() {
        return Some(crate::lang::Key::RefusalSeatPastWindow);
    }
    match r {
        None => Some(crate::lang::Key::CasesDetailRuleReading),
        Some(r) => r.not_ready().map(|says| crate::lang::Key::of_said(says).unwrap_or(crate::lang::Key::CasesDetailNotToRule)),
    }
}

pub const SAYS_NO_HIT: &str = "resolve.no-hit";
pub const SAYS_GUILD_COPY: &str = galeed_cli::names::R_GUILD_COPY;
pub const SAYS_NOT_OFFERED: &str = "resolve.version-not-offered";
pub const SAYS_COPY_BEHIND: &str = "resolve.copy-behind";
pub const SAYS_NO_CHAIN: &str = "resolve.no-chain";
pub const SAYS_NO_SHARE: &str = "resolve.no-share";
pub const SAYS_QUOTE: &str = "resolve.quote";
pub const SAYS_ACCEPT: &str = "resolve.accept";

pub type Share = (String, Option<Vec<u8>>);

pub fn shares_of_draft(quotes: &[amanah::Quote]) -> Vec<Share> {
    quotes.iter().map(|q| (q.key.clone(), q.encode().ok())).collect()
}

pub fn shares_of_body(body: &Value) -> Vec<Share> {
    match body.get(amanah::member::QUOTES) {
        Some(Value::Obj(rows)) => rows
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().and_then(|h| galeed::hexform::decode_digits(h.strip_prefix("0x")?.as_bytes())).filter(|b| !b.is_empty())))
            .collect(),
        _ => Vec::new(),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn resolve(index: &[Indexed], body: &Value, quotes: &[amanah::Quote], covenant: Option<&Value>, quote_type: Option<&str>, case_id: &str, seat: u64, seat_face: &Value, chain_id: u64, contract: &str, code_hash: &str, standard: bool) -> Resolved {
    let s = |k: &str| seat_face.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let n = |k: &str| match seat_face.get(k) {
        Some(Value::Int(x)) => *x,
        _ => 0,
    };
    let (token, quote_hash) = (s(field::TOKEN), s(field::QUOTE_HASH));
    let terms = Terms { quote_hash: &quote_hash, token: &token, chain: chain_id, contract, code_hash };
    let rested = rested(index, &s(field::AMANAH_HASH), &terms);
    let not_offered = matches!(rested.on, Frozen::NotOffered(_));
    let guild_copy = matches!(rested.on, Frozen::GuildCopy);
    let got = rested.hit().cloned();
    let covenant = rested.own.as_ref().or(covenant);
    let own = got.as_ref().and_then(|h| index.iter().find(|i| i.entry_id == h.entry_id));
    let pool = own.is_some_and(|i| i.track != galeed_cli::names::TRACK_PERSONAL);
    let shares = if pool { covenant.map(|q| shares_of_body(&Value::Obj(vec![(amanah::member::QUOTES.to_string(), q.clone())]))).unwrap_or_default() } else { shares_for(own, quotes) };
    let on_case = |i: Option<&Indexed>| i.is_some_and(|i| i.anchored.contains(&chain_id));
    let (mode, chain, keys) = match own {
        Some(i) if i.track != galeed_cli::names::TRACK_PERSONAL => {
            let mode = guild_mode(pick_share(&shares, chain_id, contract, code_hash, &token, ""), quote_type);
            (mode.to_string(), boundary_chain(on_case(own), i.anchored_on, standard, chain_id), String::new())
        }
        _ => {
            let policy = own.and_then(|i| i.body.as_ref()).unwrap_or(body);
            (mode_of(policy, chain_id, contract, code_hash, standard), boundary_chain(on_case(own), declared_anchor_chain(policy), standard, chain_id), quote_keys_of(policy, chain_id, code_hash, standard))
        }
    };
    Resolved {
        case_id: case_id.to_string(),
        seat,
        chain: got.is_some().then_some(chain).flatten(),
        quote: quote_check(&shares, &terms, &keys),
        accept: accept_check(n(field::ACCEPTED), &mode),
        hit: got,
        guild_copy,
        not_offered,
        covenant: if pool { covenant.cloned() } else { None },
        quote_type: quote_type.map(str::to_string),
        extra_type: None,
    }
}

fn shares_for(own: Option<&Indexed>, quotes: &[amanah::Quote]) -> Vec<Share> {
    match own.and_then(|i| i.body.as_ref()) {
        Some(b) => shares_of_body(b),
        None => shares_of_draft(quotes),
    }
}


fn guild_mode(share: Option<&[u8]>, quote_type: Option<&str>) -> &'static str {
    let auto = share.zip(quote_type).and_then(|(bytes, ty)| galeed_venue::quote::cell_of(ty, bytes, &[amanah::field::AUTO_ACCEPT]));
    if auto.as_deref() == Some(TRUE_CELL) { galeed_cli::names::MODE_VENUE } else { galeed_cli::names::MODE_MANUAL }
}


const TRUE_CELL: &str = "true";

fn pick_share<'a>(shares: &'a [Share], chain_id: u64, contract: &str, code_hash: &str, token: &str, quote_keys: &str) -> Option<&'a [u8]> {
    let want = amanah::want_keys(chain_id, contract, code_hash, token, quote_keys)?;
    want.iter().find_map(|k| shares.iter().find(|(key, _)| key == k)).and_then(|(_, b)| b.as_deref())
}

fn item_on<'a>(body: &'a Value, chain: u64, contract: &str, code_hash: &str, standard: bool) -> Option<&'a Value> {
    let (list, key, want) = if standard { (amanah::member::STANDARDS, amanah::member::CODE_HASH, code_hash) } else { (amanah::member::VENUES, amanah::member::CONTRACT, contract) };
    let here = |it: &&Value| it.get(amanah::member::CHAIN_ID) == Some(&Value::Int(chain)) && it.get(key).and_then(Value::as_str).unwrap_or_default().eq_ignore_ascii_case(want);
    body.get(list)?.as_arr()?.iter().find(here)
}

pub fn quote_keys_of(body: &Value, chain: u64, code_hash: &str, standard: bool) -> String {
    let item = standard.then(|| item_on(body, chain, "", code_hash, true)).flatten();
    item.and_then(|it| it.get(amanah::member::QUOTE_KEYS)).and_then(Value::as_str).unwrap_or_default().to_string()
}

pub fn mode_of(body: &Value, chain: u64, contract: &str, code_hash: &str, standard: bool) -> String {
    let item = item_on(body, chain, contract, code_hash, standard);
    item.and_then(|it| it.get(amanah::member::ACCEPTANCE)).and_then(|a| a.get(amanah::member::MODE)).and_then(Value::as_str).unwrap_or(galeed_cli::names::MODE_MANUAL).to_string()
}

fn case_views(it: &Value) -> impl Iterator<Item = &Value> {
    use galeed_cli::names as n;
    it.get(n::S_VIEWS).and_then(Value::as_arr).into_iter().flatten().filter(|v| v.get(n::S_TARGET).and_then(Value::as_str).unwrap_or(n::S_TARGET_VENUE) == n::S_TARGET_VENUE)
}

pub fn view_of(body: &Value, chain: u64, contract: &str, code_hash: &str, standard: bool, role: &str) -> Option<(galeed_venue::read::ViewDecl, usize)> {
    use galeed_cli::names as n;
    let v = case_views(item_on(body, chain, contract, code_hash, standard)?).find(|v| v.get(n::S_ROLE).and_then(Value::as_str) == Some(role))?;
    let at = match v.get(n::S_AT) {
        Some(Value::Int(x)) => *x as usize,
        _ => 0,
    };
    Some((galeed_venue::read::view_decl(v)?, at))
}

pub fn views_of(body: &Value, chain: u64, contract: &str, code_hash: &str, standard: bool) -> Vec<crate::venue_data::Declared> {
    let named = |v: &Value| v.get(galeed_venue::read::view_key::FUNCTION).and_then(Value::as_str).unwrap_or_default().to_string();
    item_on(body, chain, contract, code_hash, standard).into_iter().flat_map(case_views).map(|v| crate::venue_data::Declared { function: named(v), decl: galeed_venue::read::view_decl(v) }).collect()
}

pub fn cap_of(body: &Value, chain: u64, contract: &str, code_hash: &str, standard: bool) -> Option<u64> {
    galeed_cli::v3::max_open(item_on(body, chain, contract, code_hash, standard)?.get(amanah::member::ACCEPTANCE).unwrap_or(&Value::Null))
}

#[cfg(test)]
mod tests {
    use super::*;

    use galeed_cli::names as n;

    const GUILD: &str = "galeed:guild:1:0x00000000000000000000000000000000000000aa";

    fn body(text: &str, guild: bool) -> Value {
        let mut m = vec![(n::B_TEXT_MD.to_string(), Value::Str(text.into())), (n::B_VERSION.to_string(), Value::Int(1))];
        if guild {
            m.push((n::B_TRACK.to_string(), Value::Obj(vec![(n::T_KIND.to_string(), Value::Str(n::TRACK_GUILD.into())), (n::T_POINTER.to_string(), Value::Str(GUILD.into()))])));
        }
        Value::Obj(m)
    }

    fn sha(text: &str) -> String {
        galeed::hexform::encode(&galeed::cryptox::sha256(text.as_bytes()))
    }

    fn index_of(offered: bool) -> Vec<Indexed> {
        vec![
            Indexed { entry_id: "0xe1".into(), version: 1, track: "personal".into(), text_sha256: sha("a"), offered, body: Some(body("a", false)), anchored_on: None, anchored: Vec::new() },
            Indexed { entry_id: "0xe2".into(), version: 2, track: GUILD.into(), text_sha256: sha("b"), offered: false, body: Some(body("b", true)), anchored_on: None, anchored: Vec::new() },
        ]
    }

    const UNPRICED: Terms = Terms { quote_hash: "", token: "", chain: 1, contract: "", code_hash: "" };

    #[test]
    fn a_word_binds_a_named_version_the_ledger_carries_or_a_pool_copy_and_nothing_else() {
        let hit = |ix: &[Indexed], w: &str| rested(ix, w, &UNPRICED).hit().cloned();
        let frozen = |ix: &[Indexed], w: &str| rested(ix, w, &UNPRICED).on;
        let ix = index_of(true);
        assert_eq!(hit(&ix, "0xe1").map(|h| (h.key, h.version)), Some((Key::Entry, 1)));
        assert_eq!(hit(&ix, &sha("b")).map(|h| (h.key, h.track)), Some((Key::Text, GUILD.to_string())));
        assert_eq!(hit(&ix, &sha("a")), None, "a named seat freezes the entry id, never the text");
        assert_eq!(hit(&ix, "0xe2"), None, "a pool copy's entry id is no pool word");
        assert!(matches!(frozen(&ix, "0xe2"), Frozen::GuildCopy), "a seat named under the guild copy's entry id: named, not unknown");
        assert_eq!((carried(&ix, "0xe2"), carried(&ix, "0xOTHER"), carried(&ix, "0xe1")), (Err(SAYS_GUILD_COPY), Err(SAYS_NO_HIT), Ok(())), "a guild copy is not the judge's own offer; a word nowhere in the ledger stays no-hit");
        let unoffered = index_of(false);
        assert!(matches!(frozen(&unoffered, "0xe1"), Frozen::NotOffered(h) if h.entry_id == "0xe1" && h.version == 1), "no document offered it: marked");
        assert_eq!(hit(&unoffered, "0xe1").map(|h| h.version), Some(1), "an unoffered version the ledger carries is the seat's version");
        assert_eq!(hit(&ix, "0xOTHER"), None);
        assert_eq!(hit(&ix, &format!("0x{}", "0".repeat(64))), None);
        assert_eq!(hit(&ix, ""), None);
    }

    #[test]
    fn the_effective_chain_is_one_chain_one_boundary() {
        let with = Value::Obj(vec![(amanah::member::ANCHOR_CHAIN.to_string(), Value::Int(1))]);
        let without = Value::Obj(vec![]);
        assert_eq!(effective_chain(declared_anchor_chain(&without), false, 31337), Some(31337));
        assert_eq!(effective_chain(declared_anchor_chain(&with), true, 31337), Some(1));
        assert_eq!(effective_chain(declared_anchor_chain(&without), true, 31337), None);
    }

    #[test]
    fn a_standard_venues_boundary_is_the_case_chain_where_the_version_is_anchored_and_else_the_declared_one() {
        assert_eq!(boundary_chain(true, Some(1), true, 10), Some(10), "anchored on the case's chain: that chain");
        assert_eq!(boundary_chain(false, Some(1), true, 10), Some(1), "not anchored there: the declared one");
        assert_eq!(boundary_chain(true, None, true, 10), Some(10));
        assert_eq!(boundary_chain(false, None, true, 10), None, "neither: no chain");
        assert_eq!(boundary_chain(false, Some(1), true, 1), Some(1), "a home on one chain answers as before");
        assert_eq!(boundary_chain(true, Some(1), true, 1), Some(1));
        assert_eq!(boundary_chain(true, Some(5), false, 10), Some(10), "an address item is the case's chain either way");
    }

    #[test]
    fn the_quote_reconciliation_names_which_way_it_disagrees() {
        let q = amanah::Quote::blank(&amanah::quote_key(1, "0xaa", Some("0xtok")), "(bool autoAccept)");
        let bytes = q.encode().unwrap();
        let want = galeed::hexform::encode(&galeed::cryptox::keccak256(&bytes));
        let qs = vec![q];
        let check = |token: &str, hash: &str| quote_check(&shares_of_draft(&qs), &Terms { quote_hash: hash, token, chain: 1, contract: "0xaa", code_hash: "0xcc" }, "");
        assert_eq!(check("0xtok", &want), Quote::Agrees);
        assert_eq!(check("0xtok", &format!("0x{}", "0".repeat(64))), Quote::NotFrozen);
        assert_eq!(check("0xOTHER", &want), Quote::NoShare);
        let differs = check("0xtok", "0xdead");
        assert!(matches!(differs, Quote::Differs { .. }) && differs.disagrees());
    }

    #[test]
    fn of_followed_versions_with_one_text_the_frozen_quote_says_which() {
        let key = amanah::quote_key(1, "0xaa", Some("0xtok"));
        let pointer = "galeed:guild:1:0x00000000000000000000000000000000000000b2";
        let copy = |n: u64, on: &str| {
            let mut q = amanah::Quote::blank(&key, "(bool autoAccept)");
            q.cells = vec![on.into()];
            let bytes = q.encode().unwrap();
            let body = Value::Obj(vec![(amanah::member::QUOTES.to_string(), Value::Obj(vec![(key.clone(), Value::Str(galeed::hexform::encode(&bytes)))])), (n::B_TEXT_MD.to_string(), Value::Str("a".into())), ("track".into(), Value::Obj(vec![("kind".into(), Value::Str("guild".into())), ("pointer".into(), Value::Str(pointer.into()))]))]);
            (galeed::hexform::encode(&galeed::cryptox::keccak256(&bytes)), Indexed { entry_id: format!("0xe{n}"), version: n, track: pointer.into(), text_sha256: sha("a"), offered: true, body: Some(body), anchored_on: None, anchored: Vec::new() })
        };
        let ((first, a), (second, b)) = (copy(1, "false"), copy(2, "true"));
        let index = vec![a, b];
        let version = |hash: &str| match rested(&index, &sha("a"), &Terms { quote_hash: hash, token: "0xtok", chain: 1, contract: "0xaa", code_hash: "0xcc" }).on {
            Frozen::Hit(h) => h.version,
            other => panic!("{other:?}"),
        };
        assert_eq!((version(&first), version(&second)), (1, 2), "victim: a judge shown the first version's venues for a case fixed to the second");
        assert_eq!(version(&format!("0x{}", "ab".repeat(32))), UNPLACED, "neither fits: said so, not the nearest taken");
        assert_eq!(version_words(UNPLACED), crate::lang::t(crate::lang::Key::VersionUnplaced));
    }

    const TYPE: &str = "(bool autoAccept,uint256 fee)";

    fn priced(fee: u64) -> (Value, String) {
        let key = amanah::quote_key(1, "0xaa", Some("0xtok"));
        let mut q = amanah::Quote::blank(&key, TYPE);
        q.cells = vec!["false".into(), fee.to_string()];
        let bytes = q.encode().unwrap();
        (Value::Obj(vec![(key, Value::Str(galeed::hexform::encode(&bytes)))]), galeed::hexform::encode(&galeed::cryptox::keccak256(&bytes)))
    }

    fn held(entry: &str, version: u64, text: &str, guild: bool, quotes: &Value) -> Indexed {
        let Value::Obj(mut m) = body(text, guild) else { unreachable!() };
        m.push((amanah::member::QUOTES.to_string(), quotes.clone()));
        Indexed { entry_id: entry.into(), version, track: if guild { GUILD.into() } else { galeed_cli::names::TRACK_PERSONAL.into() }, text_sha256: sha(text), offered: true, body: Some(Value::Obj(m)), anchored_on: None, anchored: Vec::new() }
    }

    fn drawn(index: &[Indexed], quote_hash: &str, covenant: &Value) -> Resolved {
        let face = Value::Obj(vec![
            (field::AMANAH_HASH.to_string(), Value::Str(sha("g"))),
            (field::TOKEN.to_string(), Value::Str("0xtok".into())),
            (field::QUOTE_HASH.to_string(), Value::Str(quote_hash.into())),
            (field::ACCEPTED.to_string(), Value::Int(9)),
        ]);
        resolve(index, &Value::Obj(vec![]), &[], Some(covenant), Some(TYPE), "0xc", 0, &face, 1, "0xaa", "0xcc", false)
    }

    #[test]
    fn a_drawn_case_is_reconciled_with_the_guild_copy_it_was_fixed_to_before_the_guilds_current_covenant() {
        let ((old, was), (new, now)) = (priced(100), priced(107));
        let one = vec![held("0xg1", 1, "g", true, &old)];
        let r = drawn(&one, &was, &new);
        assert!(r.ready_to_rule() && r.hit.as_ref().map(|h| h.version) == Some(1), "victim: a judge who cannot rule a case taken before the guild changed its fee: {r:?}");
        assert_eq!(r.covenant, Some(old.clone()), "the fee shown is the one the case was fixed to");
        let both = vec![held("0xg1", 1, "g", true, &old), held("0xg2", 2, "g", true, &new)];
        assert_eq!(drawn(&both, &now, &new).hit.map(|h| h.entry_id).as_deref(), Some("0xg2"));
        let r = drawn(&one, &now, &new);
        assert!(r.ready_to_rule() && r.copy_behind() && r.note() == Some(SAYS_COPY_BEHIND), "the guild's current version, not yet copied: to rule, and said so: {r:?}");
        assert_eq!(r.version_words().as_deref(), Some(crate::lang::t(crate::lang::Key::VersionCopyBehind)));
        assert!(!drawn(&both, &now, &new).copy_behind());
    }

    #[test]
    fn a_guild_copy_that_quotes_nothing_for_the_case_is_not_shown_as_the_version_it_was_fixed_to() {
        let (_, frozen) = priced(107);
        let (current, _) = priced(107);
        let elsewhere = Value::Obj(current.as_obj().unwrap().iter().map(|(_, v)| (amanah::quote_key(1, "0xaa", Some("0xother")), v.clone())).collect());
        let one = vec![held("0xg1", 1, "g", true, &elsewhere)];
        let r = drawn(&one, &frozen, &current);
        assert!(r.ready_to_rule() && r.copy_behind() && r.note() == Some(SAYS_COPY_BEHIND), "victim: a judge shown version 1 for a case the guild fixed to a later one: {r:?}");
        let r = drawn(&one, &frozen, &elsewhere);
        assert_eq!((r.hit.as_ref().map(|h| h.version), r.says(), r.copy_behind()), (Some(UNPLACED), Some(SAYS_NO_SHARE), false), "nothing quotes it: named, and no copy to update would help: {r:?}");
        let zero = format!("0x{}", "0".repeat(64));
        assert_eq!(drawn(&one, &zero, &current).hit.map(|h| h.version), Some(1), "a case fixed to no quote rests on its text alone");
    }

    #[test]
    fn a_judges_own_price_never_stands_for_the_guilds() {
        let ((copy, _), (own, frozen), (current, _)) = (priced(100), priced(250), priced(107));
        let index = vec![held("0xg1", 1, "g", true, &copy), held("0xp1", 1, "p", false, &own), held("0xp2", 2, "g", false, &own)];
        let r = drawn(&index, &frozen, &current);
        assert!(matches!(r.quote, Quote::Differs { .. }) && !r.ready_to_rule() && r.says() == Some(SAYS_QUOTE), "neither the copy nor the covenant quotes it: {r:?}");
        assert_eq!((r.hit.as_ref().map(|h| h.track.as_str()), r.note()), (Some(GUILD), None), "and no copy to update would help");
    }

    #[test]
    fn a_seat_whose_version_is_not_in_hand_is_not_said_to_lock_another_quote() {
        let (_, was) = priced(100);
        let r = drawn(&[], &was, &Value::Null);
        assert_eq!((r.hit.is_none(), &r.quote, r.apart(), r.locked()), (true, &Quote::NoShare, false, galeed_cli::v3::Locked::Unproven), "victim: a judge just drawn, whose guild published anew and whose copy is not taken yet, told the price is not his and shown no offer to take");
        assert_eq!(r.not_ready(), Some(SAYS_NO_HIT));
        let read_none = Resolved { quote: Quote::Unproven, hit: Some(Hit { key: Key::Text, entry_id: "0xg1".into(), version: 1, track: GUILD.into() }), ..r };
        assert_eq!((read_none.not_ready(), read_none.says(), read_none.ready_to_rule()), (Some(crate::offers::SAYS_UNREAD), Some(SAYS_NO_CHAIN), false), "the guild's covenant not read: said so, and nothing is signed on it");
    }

    #[test]
    fn a_case_frozen_at_a_published_version_is_reconciled_against_that_version_not_the_draft() {
        let key = amanah::quote_key(1, "0xaa", Some("0xtok"));
        let v1 = amanah::Quote::blank(&key, "(bool autoAccept)");
        let v1_bytes = v1.encode().unwrap();
        let frozen = galeed::hexform::encode(&galeed::cryptox::keccak256(&v1_bytes));
        let mut draft = v1.clone();
        draft.cells = vec!["true".into()];
        let body_v1 = Value::Obj(vec![(amanah::member::QUOTES.to_string(), Value::Obj(vec![(key.clone(), Value::Str(galeed::hexform::encode(&v1_bytes)))])), (n::B_TEXT_MD.to_string(), Value::Str("a".into()))]);
        let index = vec![Indexed { entry_id: "0xe1".into(), version: 1, track: galeed_cli::names::TRACK_PERSONAL.into(), text_sha256: sha("a"), offered: true, body: Some(body_v1), anchored_on: None, anchored: Vec::new() }];
        let face = Value::Obj(vec![
            (field::AMANAH_HASH.to_string(), Value::Str("0xe1".into())),
            (field::TOKEN.to_string(), Value::Str("0xtok".into())),
            (field::QUOTE_HASH.to_string(), Value::Str(frozen.clone())),
            (field::ACCEPTED.to_string(), Value::Int(1)),
        ]);
        let empty = Value::Obj(vec![]);
        let r = resolve(&index, &empty, std::slice::from_ref(&draft), None, None, "0xc", 0, &face, 1, "0xaa", "0xcc", false);
        assert_eq!(r.quote, Quote::Agrees, "按命中的 v1 比,草稿改了也不影响");
        let bare = vec![Indexed { body: None, ..index[0].clone() }];
        let r = resolve(&bare, &empty, std::slice::from_ref(&draft), None, None, "0xc", 0, &face, 1, "0xaa", "0xcc", false);
        assert!(r.hit.is_none(), "a version with no body in hand resolves nothing");
    }

    #[test]
    fn a_guild_track_hit_takes_acceptance_from_its_quote_and_the_chain_from_its_anchor() {
        let key = amanah::quote_key(1, "0xcc", Some("0xtok"));
        let ty = "(bool autoAccept)";
        let mut q = amanah::Quote::blank(&key, ty);
        q.cells = vec!["true".into()];
        let bytes = q.encode().unwrap();
        let frozen = galeed::hexform::encode(&galeed::cryptox::keccak256(&bytes));
        let mut guild_body = body("g", true);
        if let Value::Obj(m) = &mut guild_body {
            m.push((amanah::member::QUOTES.to_string(), Value::Obj(vec![(key.clone(), Value::Str(galeed::hexform::encode(&bytes)))])));
        }
        let mut personal = body("p", false);
        if let Value::Obj(m) = &mut personal {
            m.push((amanah::member::ANCHOR_CHAIN.to_string(), Value::Int(7)));
        }
        let index = vec![
            Indexed { entry_id: "0xp1".into(), version: 1, track: galeed_cli::names::TRACK_PERSONAL.into(), text_sha256: sha("p"), offered: true, body: Some(personal), anchored_on: Some(7), anchored: Vec::new() },
            Indexed { entry_id: "0xg1".into(), version: 1, track: GUILD.into(), text_sha256: sha("g"), offered: false, body: Some(guild_body), anchored_on: Some(5), anchored: Vec::new() },
        ];
        let face = |accepted: u64| {
            Value::Obj(vec![
                (field::AMANAH_HASH.to_string(), Value::Str(sha("g"))),
                (field::TOKEN.to_string(), Value::Str("0xtok".into())),
                (field::QUOTE_HASH.to_string(), Value::Str(frozen.clone())),
                (field::ACCEPTED.to_string(), Value::Int(accepted)),
            ])
        };
        let empty = Value::Obj(vec![]);
        let covenant = Value::Obj(vec![(key.clone(), Value::Str(galeed::hexform::encode(&bytes)))]);
        let r = resolve(&index, &empty, &[], Some(&covenant), Some(ty), "0xc", 0, &face(0), 1, "0xaa", "0xcc", true);
        assert_eq!(r.chain, Some(5), "标准项取行会轨那一版的锚定链");
        assert_eq!(r.quote, Quote::Agrees);
        assert_eq!(r.accept, Accept::Differs, "报价 autoAccept 为真即场所侧自动:落座即该接,没接即分歧");
        let r = resolve(&index, &empty, &[], Some(&covenant), Some(ty), "0xc", 0, &face(9), 1, "0xaa", "0xcc", true);
        assert_eq!(r.accept, Accept::Agrees);
        let r = resolve(&index, &empty, &[], Some(&covenant), None, "0xc", 0, &face(0), 1, "0xaa", "0xcc", true);
        assert_eq!(r.accept, Accept::Offer);
        let unanchored: Vec<Indexed> = index.iter().cloned().map(|mut i| { i.anchored_on = None; i }).collect();
        let r = resolve(&unanchored, &empty, &[], Some(&covenant), Some(ty), "0xc", 0, &face(9), 1, "0xaa", "0xcc", true);
        assert_eq!(r.chain, None);
    }

    #[test]
    fn accepted_zero_never_goes_to_the_ruling_queue() {
        assert_eq!(accept_check(0, galeed_cli::names::MODE_MANUAL), Accept::Offer);
        assert_eq!(accept_check(0, galeed_cli::names::MODE_DESK), Accept::Offer);
        assert_eq!(accept_check(0, galeed_cli::names::MODE_VENUE), Accept::Differs);
        assert_eq!(accept_check(1, galeed_cli::names::MODE_VENUE), Accept::Agrees);
    }

    #[test]
    fn a_grey_ruling_key_always_says_why_and_the_same_judgement_opens_the_verdict_page() {
        let ok = Resolved {
            case_id: "0xc".into(),
            seat: 0,
            not_offered: false, guild_copy: false, covenant: None, quote_type: None, extra_type: None, hit: Some(Hit { key: Key::Text, entry_id: "0xe1".into(), version: 1, track: "personal".into() }),
            chain: Some(1),
            quote: Quote::Agrees,
            accept: Accept::Agrees,
        };
        use crate::stage::Stage;
        let live = Stage::Disputed;
        assert_eq!(not_to_rule(live, Some(&ok)), None, "ready: the key is on");
        let shapes = [
            (Stage::Offer, Some(ok.clone())),
            (Stage::DisputedPast, Some(ok.clone())),
            (Stage::Ended, Some(ok.clone())),
            (live, None),
            (live, Some(Resolved { hit: None, ..ok.clone() })),
            (live, Some(Resolved { quote: Quote::NoShare, ..ok.clone() })),
            (live, Some(Resolved { accept: Accept::Differs, ..ok.clone() })),
        ];
        for (stage, r) in shapes {
            let why = not_to_rule(stage, r.as_ref());
            let words = why.map(|k| crate::lang::t(k).to_string()).unwrap_or_default();
            assert!(!words.trim().is_empty(), "victim: a judge facing a grey 撰写判词 with no reason ({stage:?}, {r:?})");
            if let Some(r) = &r {
                assert_eq!(r.ready_to_rule(), r.not_ready().is_none(), "one judgement");
            }
        }
    }

    #[test]
    fn a_case_enters_the_ruling_queue_only_when_all_three_agree() {
        let ok = Resolved {
            case_id: "0xc".into(),
            seat: 0,
            not_offered: false, guild_copy: false, covenant: None, quote_type: None, extra_type: None, hit: Some(Hit { key: Key::Text, entry_id: "0xe1".into(), version: 1, track: "personal".into() }),
            chain: Some(1),
            quote: Quote::Agrees,
            accept: Accept::Agrees,
        };
        assert!(ok.ready_to_rule() && ok.says().is_none());
        let missed = Resolved { not_offered: false, covenant: None, hit: None, ..ok.clone() };
        assert!(!missed.ready_to_rule() && missed.says() == Some(SAYS_NO_HIT));
        let no_share = Resolved { quote: Quote::NoShare, ..ok.clone() };
        assert!(!no_share.ready_to_rule() && no_share.says() == Some(SAYS_NO_SHARE));
        let bad_accept = Resolved { accept: Accept::Differs, ..ok.clone() };
        assert!(!bad_accept.ready_to_rule() && bad_accept.says() == Some(SAYS_ACCEPT));
        let unoffered = Resolved { not_offered: true, ..ok.clone() };
        assert!(unoffered.ready_to_rule() && unoffered.says().is_none() && unoffered.note() == Some(SAYS_NOT_OFFERED), "an unoffered version's seat is to rule, its offer a mark");
        let no_chain = Resolved { chain: None, ..ok };
        assert!(no_chain.says() == Some(SAYS_NO_CHAIN));
    }

    #[test]
    fn the_mode_and_the_cap_come_from_the_item_that_was_declared() {
        let item = |chain: u64, code: &str, mode: &str, cap: Option<u64>| {
            let mut acc = vec![(amanah::member::MODE.to_string(), Value::Str(mode.into()))];
            if let Some(n) = cap {
                acc.push((amanah::member::MAX_OPEN.to_string(), Value::Int(n)));
            }
            Value::Obj(vec![(amanah::member::ACCEPTANCE.to_string(), Value::Obj(acc)), (amanah::member::CHAIN_ID.to_string(), Value::Int(chain)), (amanah::member::CODE_HASH.to_string(), Value::Str(code.into()))])
        };
        let (desk, by_hand) = (galeed_cli::names::MODE_DESK, galeed_cli::names::MODE_MANUAL);
        for (first, then) in [((desk, Some(3)), (by_hand, None)), ((by_hand, None), (desk, Some(3)))] {
            let body = Value::Obj(vec![(amanah::member::STANDARDS.to_string(), Value::Arr(vec![item(1, "0xcc", first.0, first.1), item(10, "0xcc", then.0, then.1)]))]);
            let on = |chain: u64| (mode_of(&body, chain, "", "0xcc", true), cap_of(&body, chain, "", "0xcc", true));
            assert_eq!((on(1), on(10)), ((first.0.to_string(), first.1), (then.0.to_string(), then.1)), "victim: a judge who takes cases by hand on one network, whose desk takes one there by itself because the network listed first is automatic");
            assert_eq!(on(8453), (by_hand.to_string(), None), "a network the covenant does not name");
            assert_eq!((mode_of(&body, 1, "", "0xOTHER", true).as_str(), cap_of(&body, 1, "", "0xOTHER", true)), (by_hand, None));
        }
    }

    #[test]
    fn the_amount_cap_view_is_found_on_its_own_item_only() {
        use galeed_cli::names as n;
        use galeed_venue::read::view_key as k;
        let view = |role: &str, target: &str| {
            Value::Obj(vec![
                (k::FUNCTION.to_string(), Value::Str("capOf".into())),
                (k::INPUT.to_string(), Value::Str(k::INPUT_CASE_SEAT.into())),
                (k::RETURNS.to_string(), Value::Str("(uint256 cap)".into())),
                (k::LABEL.to_string(), Value::Str("cap".into())),
                (n::S_ROLE.to_string(), Value::Str(role.into())),
                (n::S_TARGET.to_string(), Value::Str(target.into())),
                (n::S_AT.to_string(), Value::Int(0)),
            ])
        };
        let item = |contract: &str, views: Vec<Value>| Value::Obj(vec![(amanah::member::CHAIN_ID.to_string(), Value::Int(1)), (amanah::member::CONTRACT.to_string(), Value::Str(contract.into())), (n::S_VIEWS.to_string(), Value::Arr(views))]);
        let body = Value::Obj(vec![(
            amanah::member::VENUES.to_string(),
            Value::Arr(vec![item("0xAA", vec![view(n::ROLE_PRICE, n::S_TARGET_VENUE), view(n::ROLE_AMOUNT_CAP, n::S_TARGET_VENUE)]), item("0xBB", vec![view(n::ROLE_AMOUNT_CAP, n::S_TARGET_BOOK)])]),
        )]);
        let (decl, at) = view_of(&body, 1, "0xaa", "", false, n::ROLE_AMOUNT_CAP).expect("0xAA 声明了");
        assert_eq!((decl.function.as_str(), at), ("capOf", 0));
        assert!(view_of(&body, 1, "0xbb", "", false, n::ROLE_AMOUNT_CAP).is_none(), "目标是名单簿的那一条不算");
        assert!(view_of(&body, 1, "0xcc", "", false, n::ROLE_AMOUNT_CAP).is_none(), "没有那一项");
        assert!(view_of(&body, 1, "", "0xaa", true, n::ROLE_AMOUNT_CAP).is_none(), "标准项按码找,不拿地址项顶");
    }
}
