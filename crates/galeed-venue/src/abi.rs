use galeed::cryptox;

pub const SEATED: &str = "Seated(address,bytes32,uint64)";
pub const COMMITTED: &str = "Committed(bytes32,address,bytes32)";
pub const ANCHORED: &str = galeed::kit::ANCHORED_CARRIED_SIGNATURE;

pub const SEAT_OF: &str = "seatOf(bytes32,uint64)";
pub const QUOTE_TYPE: &str = "quoteType()";
pub const EXTRA_TYPE: &str = "extraType()";
pub const PARTY_ROLES: &str = "partyRoles()";
pub const OUTCOME_OF: &str = "outcomeOf(bytes32,uint64,uint64,bytes)";
pub const ADVANCE_OF: &str = "advanceOf(bytes32,uint64)";
pub const ACCEPT: &str = "accept(bytes32,uint64)";
pub const COMMIT: &str = "commit(bytes32,bytes32)";
pub const RULE: &str = "rule(bytes32,uint64,bytes32,uint64,bytes,bytes)";
pub const RESIGN: &str = "resign(bytes32,uint64,bytes32,bytes)";
pub const ADVANCE: &str = "advance(bytes32,uint64)";
pub const SUCCESSION_BOOK: &str = "successionBook()";
pub const SET_PAYOUT: &str = "setPayout(address,address)";
pub const WITHDRAW: &str = "withdraw(address,address,address)";
pub const ACCOUNT_OF: &str = "accountOf(address,address)";
pub const ENGAGE: &str = "engage(bytes32,address[],bytes32[],bytes32,uint64,address)";
pub const ROUTE_GAS: &str = "routeGas()";

pub const FUNCTIONS: [&str; 17] = [
    SEAT_OF, QUOTE_TYPE, EXTRA_TYPE, PARTY_ROLES, OUTCOME_OF, ADVANCE_OF, ACCEPT, COMMIT, RULE, RESIGN, ADVANCE, SUCCESSION_BOOK, SET_PAYOUT, WITHDRAW, ACCOUNT_OF, ENGAGE, ROUTE_GAS,
];
pub const EVENTS: [&str; 3] = [SEATED, COMMITTED, ANCHORED];

pub const BOOK_CURRENT: &str = galeed_anchor::abi::BOOK_CURRENT;
pub const BOOK_ROOT: &str = galeed_anchor::abi::BOOK_ROOT;
pub const ROUTE_VIEW: &str = "(bytes32,uint64,bytes32,address,uint256,uint64,address[],address[],address[],bytes32,uint64,uint256,address)";
pub const ROUTE: &str = "route((bytes32,uint64,bytes32,address,uint256,uint64,address[],address[],address[],bytes32,uint64,uint256,address))";
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RouteViewIn {
    pub case_id: [u8; 32],
    pub seed: [u8; 32],
    pub terms: [u8; 32],
    pub members: Vec<[u8; 20]>,
    pub seated: Vec<[u8; 20]>,
    pub block_time: u64,
    pub chain_id: u64,
    pub venue: [u8; 20],
}

pub fn call_route(v: &RouteViewIn) -> Vec<u8> {
    let head = 13 * 32;
    let parties_tail = word_u64(0).to_vec();
    let mut members_tail = word_u64(v.members.len() as u64).to_vec();
    for m in &v.members {
        members_tail.extend_from_slice(&word(m));
    }
    let mut seated_tail = word_u64(v.seated.len() as u64).to_vec();
    for a in &v.seated {
        seated_tail.extend_from_slice(&word(a));
    }
    let mut tuple = Vec::new();
    for w in [v.case_id, word_u64(0), v.terms, [0u8; 32], [0u8; 32], word_u64(0)] {
        tuple.extend_from_slice(&w);
    }
    tuple.extend_from_slice(&word_u64(head as u64));
    tuple.extend_from_slice(&word_u64((head + parties_tail.len()) as u64));
    tuple.extend_from_slice(&word_u64((head + parties_tail.len() + members_tail.len()) as u64));
    for w in [v.seed, word_u64(v.block_time), word_u64(v.chain_id), word(&v.venue)] {
        tuple.extend_from_slice(&w);
    }
    tuple.extend_from_slice(&parties_tail);
    tuple.extend_from_slice(&members_tail);
    tuple.extend_from_slice(&seated_tail);
    let mut out = selector(ROUTE).to_vec();
    out.extend_from_slice(&word_u64(32));
    out.extend_from_slice(&tuple);
    out
}

pub const ROUTER_RULES: &str = "rules()";

pub fn selector(signature: &str) -> [u8; 4] {
    let h = cryptox::keccak256(signature.as_bytes());
    [h[0], h[1], h[2], h[3]]
}


pub fn topic0(signature: &str) -> [u8; 32] {
    cryptox::keccak256(signature.as_bytes())
}

pub fn word(b: &[u8]) -> [u8; 32] {
    let mut w = [0u8; 32];
    let n = b.len().min(32);
    w[32 - n..].copy_from_slice(&b[b.len() - n..]);
    w
}

pub fn word_u64(n: u64) -> [u8; 32] {
    word(&n.to_be_bytes())
}

pub fn call_words(signature: &str, words: &[[u8; 32]]) -> Vec<u8> {
    let mut out = selector(signature).to_vec();
    for w in words {
        out.extend_from_slice(w);
    }
    out
}

fn tail(bytes: &[u8]) -> Vec<u8> {
    let mut out = word_u64(bytes.len() as u64).to_vec();
    out.extend_from_slice(bytes);
    while out.len() % 32 != 0 {
        out.push(0);
    }
    out
}

pub fn call_rule(case_id: &[u8; 32], seat: u64, entry_id: &[u8; 32], rung: u64, entry: &[u8], extra: &[u8]) -> Vec<u8> {
    let mut out = selector(RULE).to_vec();
    let head = 6 * 32;
    let entry_tail = tail(entry);
    out.extend_from_slice(case_id);
    out.extend_from_slice(&word_u64(seat));
    out.extend_from_slice(entry_id);
    out.extend_from_slice(&word_u64(rung));
    out.extend_from_slice(&word_u64(head as u64));
    out.extend_from_slice(&word_u64((head + entry_tail.len()) as u64));
    out.extend_from_slice(&entry_tail);
    out.extend_from_slice(&tail(extra));
    out
}

pub fn call_resign(case_id: &[u8; 32], seat: u64, entry_id: &[u8; 32], entry: &[u8]) -> Vec<u8> {
    let mut out = selector(RESIGN).to_vec();
    out.extend_from_slice(case_id);
    out.extend_from_slice(&word_u64(seat));
    out.extend_from_slice(entry_id);
    out.extend_from_slice(&word_u64(4 * 32));
    out.extend_from_slice(&tail(entry));
    out
}

pub const TRANSFER: &str = "Transfer(address,address,uint256)";

pub enum Datum<'a> {
    Word([u8; 32]),
    Dynamic(&'a [u8]),
}

pub fn event_log(signature: &str, indexed: &[[u8; 32]], data: &[Datum]) -> (Vec<[u8; 32]>, Vec<u8>) {
    let mut topics = vec![topic0(signature)];
    topics.extend_from_slice(indexed);
    let head_len = data.len() * 32;
    let (mut head, mut tails) = (Vec::new(), Vec::new());
    for d in data {
        match d {
            Datum::Word(w) => head.extend_from_slice(w),
            Datum::Dynamic(b) => {
                head.extend_from_slice(&word_u64((head_len + tails.len()) as u64));
                tails.extend_from_slice(&tail(b));
            }
        }
    }
    head.extend_from_slice(&tails);
    (topics, head)
}

pub fn carried_bytes(data: &[u8], hash: &[u8; 32]) -> Option<Vec<u8>> {
    galeed::kit::carried_anchor(data, hash)
}

pub fn call_outcome_of(case_id: &[u8; 32], seat: u64, rung: u64, extra: &[u8]) -> Vec<u8> {
    let mut out = selector(OUTCOME_OF).to_vec();
    out.extend_from_slice(case_id);
    out.extend_from_slice(&word_u64(seat));
    out.extend_from_slice(&word_u64(rung));
    out.extend_from_slice(&word_u64(4 * 32));
    out.extend_from_slice(&tail(extra));
    out
}

pub fn call_engage(terms: &[u8; 32], members: &[[u8; 20]], amanahs: &[[u8; 32]], roster: &[u8; 32], expires: u64, router: &[u8; 20]) -> Vec<u8> {
    let mut out = selector(ENGAGE).to_vec();
    let head = 6 * 32;
    let members_at = head;
    let amanahs_at = head + 32 + members.len() * 32;
    out.extend_from_slice(terms);
    out.extend_from_slice(&word_u64(members_at as u64));
    out.extend_from_slice(&word_u64(amanahs_at as u64));
    out.extend_from_slice(roster);
    out.extend_from_slice(&word_u64(expires));
    out.extend_from_slice(&word(router));
    out.extend_from_slice(&word_u64(members.len() as u64));
    for m in members {
        out.extend_from_slice(&word(m));
    }
    out.extend_from_slice(&word_u64(amanahs.len() as u64));
    for a in amanahs {
        out.extend_from_slice(a);
    }
    out
}


pub const STATUS: &str = "status()";
pub const PANEL: &str = "panel()";
pub const REDRAW: &str = "redraw(address[],bytes32[])";
pub const PANEL_FROZEN: &str = "PanelFrozen(address,address,uint256,bytes32,address)";
pub const DRAW_ARMED: &str = "DrawArmed(uint64,uint64)";
pub const PANEL_COUNT: &str = "panelCount(address,bytes32)";
pub const BOOK_COUNT: &str = "count(address,bytes32)";
pub const PANEL_AT: &str = "panelAt(address,bytes32,uint256)";
pub const BOOK_ENGAGED: &str = "Engaged(address,bytes32,uint256,address,address[],bytes32[],bytes32,uint64,address,bytes32)";

pub fn encode_panel(members: &[[u8; 20]], words: &[[u8; 32]]) -> Vec<u8> {
    let mut out = word_u64(64).to_vec();
    out.extend_from_slice(&word_u64((64 + 32 + 32 * members.len()) as u64));
    out.extend_from_slice(&word_u64(members.len() as u64));
    for m in members {
        out.extend_from_slice(&word(m));
    }
    out.extend_from_slice(&word_u64(words.len() as u64));
    for w in words {
        out.extend_from_slice(w);
    }
    out
}

pub fn panel_hash(members: &[[u8; 20]], words: &[[u8; 32]]) -> [u8; 32] {
    cryptox::keccak256(&encode_panel(members, words))
}

pub fn call_redraw(members: &[[u8; 20]], words: &[[u8; 32]]) -> Vec<u8> {
    let mut out = selector(REDRAW).to_vec();
    out.extend_from_slice(&encode_panel(members, words));
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ty {
    Bool,
    Address,
    Uint(usize),
    Int(usize),
    Bytes(usize),
    Array(Box<Ty>, usize),
    Tuple(Vec<Ty>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShapeFault {
    NotTuple,
    Blank,
    Dynamic(String),
    Unknown(String),
    TooLarge,
}

impl ShapeFault {
    pub fn name(&self) -> &'static str {
        match self {
            ShapeFault::NotTuple => "type-not-tuple",
            ShapeFault::Blank => "type-blank",
            ShapeFault::Dynamic(_) => "type-dynamic",
            ShapeFault::Unknown(_) => "type-unknown",
            ShapeFault::TooLarge => "type-too-large",
        }
    }
}

pub const MAX_DEPTH: usize = 16;
pub const MAX_LEAVES: usize = 1024;

fn top_level(list: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut from) = (0i32, 0usize);
    for (i, c) in list.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                out.push(&list[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(&list[from..]);
    out
}

fn field_of(item: &str) -> Result<(&str, &str), ShapeFault> {
    let item = item.trim();
    let tail_from = item.rfind([')', ']']).map_or(0, |i| i + 1);
    match item[tail_from..].find(char::is_whitespace) {
        Some(at) => {
            let (ty, name) = item.split_at(tail_from + at);
            let name = name.trim();
            if name.split_whitespace().count() > 1 {
                return Err(ShapeFault::Unknown(item.to_string()));
            }
            Ok((ty.trim(), name))
        }
        None => Ok((item, "")),
    }
}

fn parse_ty(text: &str, depth: usize) -> Result<Ty, ShapeFault> {
    if depth > MAX_DEPTH {
        return Err(ShapeFault::TooLarge);
    }
    let t = text.trim();
    if let Some(head) = t.strip_suffix(']') {
        let open = head.rfind('[').ok_or_else(|| ShapeFault::Unknown(t.to_string()))?;
        let (inner, k) = (&head[..open], &head[open + 1..]);
        if k.is_empty() {
            return Err(ShapeFault::Dynamic(t.to_string()));
        }
        let n = width(k).ok_or_else(|| ShapeFault::Unknown(t.to_string()))?;
        return Ok(Ty::Array(Box::new(parse_ty(inner, depth + 1)?), n));
    }
    if t.starts_with('(') {
        let inner = t.strip_prefix('(').and_then(|x| x.strip_suffix(')')).ok_or_else(|| ShapeFault::Unknown(t.to_string()))?;
        if inner.trim().is_empty() {
            return Err(ShapeFault::Unknown(t.to_string()));
        }
        return top_level(inner).into_iter().map(|item| field_of(item).and_then(|(ty, _)| parse_ty(ty, depth + 1))).collect::<Result<Vec<_>, _>>().map(Ty::Tuple);
    }
    match t {
        "bool" => Ok(Ty::Bool),
        "address" => Ok(Ty::Address),
        "bytes" | "string" => Err(ShapeFault::Dynamic(t.to_string())),
        _ if t.starts_with("uint") => width(&t[4..]).filter(|b| (8..=256).contains(b) && b % 8 == 0).map(Ty::Uint).ok_or_else(|| ShapeFault::Unknown(t.to_string())),
        _ if t.starts_with("int") => width(&t[3..]).filter(|b| (8..=256).contains(b) && b % 8 == 0).map(Ty::Int).ok_or_else(|| ShapeFault::Unknown(t.to_string())),
        _ if t.starts_with("bytes") => width(&t[5..]).filter(|l| (1..=32).contains(l)).map(Ty::Bytes).ok_or_else(|| ShapeFault::Unknown(t.to_string())),
        _ => Err(ShapeFault::Unknown(t.to_string())),
    }
}

impl Ty {
    fn leaf_name(&self) -> Option<String> {
        match self {
            Ty::Bool => Some("bool".into()),
            Ty::Address => Some("address".into()),
            Ty::Uint(b) => Some(format!("uint{b}")),
            Ty::Int(b) => Some(format!("int{b}")),
            Ty::Bytes(l) => Some(format!("bytes{l}")),
            Ty::Array(..) | Ty::Tuple(_) => None,
        }
    }

    fn leaves(&self, path: &str, out: &mut Vec<(String, String)>) -> Result<(), ShapeFault> {
        match self {
            Ty::Array(t, n) => {
                for i in 0..*n {
                    if out.len() > MAX_LEAVES {
                        return Err(ShapeFault::TooLarge);
                    }
                    t.leaves(&format!("{path}[{i}]"), out)?;
                }
            }
            Ty::Tuple(ts) => {
                for (j, t) in ts.iter().enumerate() {
                    t.leaves(&format!("{path}.{j}"), out)?;
                }
            }
            leaf => {
                if out.len() >= MAX_LEAVES {
                    return Err(ShapeFault::TooLarge);
                }
                out.push((leaf.leaf_name().unwrap_or_default(), path.to_string()));
            }
        }
        Ok(())
    }
}

pub fn shape(type_string: &str) -> Result<Vec<(String, String)>, ShapeFault> {
    if !type_string.is_empty() && type_string.trim().is_empty() {
        return Err(ShapeFault::Blank);
    }
    let inner = type_string.trim().strip_prefix('(').and_then(|x| x.strip_suffix(')')).ok_or(ShapeFault::NotTuple)?;
    let mut out = Vec::new();
    if inner.trim().is_empty() {
        return Ok(out);
    }
    for item in top_level(inner) {
        let (ty, name) = field_of(item)?;
        parse_ty(ty, 0)?.leaves(name, &mut out)?;
    }
    Ok(out)
}


pub fn tuple_types(type_string: &str) -> Option<Vec<(String, String)>> {
    shape(type_string).ok()
}

pub fn static_len(type_string: &str) -> Option<usize> {
    shape(type_string).ok().map(|cells| 32 * cells.len())
}

enum Static {
    Bool,
    Address,
    Uint(usize),
    Int(usize),
    Bytes(usize),
}

fn width(suffix: &str) -> Option<usize> {
    (!suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()) && !suffix.starts_with('0')).then(|| suffix.parse::<usize>().ok()).flatten()
}

fn static_of(ty: &str) -> Option<Static> {
    match parse_ty(ty, 0).ok()? {
        Ty::Bool => Some(Static::Bool),
        Ty::Address => Some(Static::Address),
        Ty::Uint(b) => Some(Static::Uint(b)),
        Ty::Int(b) => Some(Static::Int(b)),
        Ty::Bytes(l) => Some(Static::Bytes(l)),
        Ty::Array(..) | Ty::Tuple(_) => None,
    }
}

pub fn decode_word(ty: &str, w: &[u8; 32]) -> Option<galeed::json::Value> {
    use galeed::json::Value;
    let zero = |r: &[u8]| r.iter().all(|b| *b == 0);
    match static_of(ty)? {
        Static::Bool => zero(&w[..31]).then_some(()).and_then(|()| match w[31] {
            0 => Some(Value::Bool(false)),
            1 => Some(Value::Bool(true)),
            _ => None,
        }),
        Static::Address => zero(&w[..12]).then(|| Value::Str(galeed::hexform::encode(&w[12..]))),
        Static::Uint(bits) => zero(&w[..32 - bits / 8]).then(|| Value::Str(decimal(w))),
        Static::Int(bits) => {
            let cut = 32 - bits / 8;
            let negative = w[cut] & 0x80 != 0;
            let fill = if negative { 0xff } else { 0x00 };
            if !w[..cut].iter().all(|b| *b == fill) {
                return None;
            }
            if !negative {
                return Some(Value::Str(decimal(w)));
            }
            let mut m = *w;
            for b in m.iter_mut() {
                *b = !*b;
            }
            for b in m.iter_mut().rev() {
                let (v, c) = b.overflowing_add(1);
                *b = v;
                if !c {
                    break;
                }
            }
            Some(Value::Str(format!("-{}", decimal(&m))))
        }
        Static::Bytes(len) => zero(&w[len..]).then(|| Value::Str(galeed::hexform::encode(&w[..len]))),
    }
}

pub fn encode_word(ty: &str, text: &str) -> Option<[u8; 32]> {
    let mut w = [0u8; 32];
    match static_of(ty)? {
        Static::Bool => {
            w[31] = match text.trim() {
                "true" | "1" => 1,
                "false" | "0" => 0,
                _ => return None,
            };
            Some(w)
        }
        Static::Address => {
            let b = hex_of(text.trim(), 20)?;
            w[12..].copy_from_slice(&b);
            Some(w)
        }
        Static::Bytes(len) => {
            let b = hex_of(text.trim(), len)?;
            w[..len].copy_from_slice(&b);
            Some(w)
        }
        Static::Uint(bits) => {
            let b = from_decimal(text.trim())?;
            b[..32 - bits / 8].iter().all(|x| *x == 0).then_some(b)
        }
        Static::Int(bits) => {
            let t = text.trim();
            let (negative, digits) = match t.strip_prefix('-') {
                Some(d) => (true, d),
                None => (false, t),
            };
            let m = from_decimal(digits)?;
            let cut = 32 - bits / 8;
            let mut limit = [0u8; 32];
            limit[cut] = 0x80;
            let fits = if negative { m <= limit } else { m < limit };
            if !fits {
                return None;
            }
            if !negative || m == [0u8; 32] {
                return Some(m);
            }
            let mut v = m;
            for b in v.iter_mut() {
                *b = !*b;
            }
            for b in v.iter_mut().rev() {
                let (x, c) = b.overflowing_add(1);
                *b = x;
                if !c {
                    break;
                }
            }
            Some(v)
        }
    }
}

pub fn encode_tuple(fields: &[(String, String)], cells: &[String]) -> Option<Vec<u8>> {
    if fields.len() != cells.len() {
        return None;
    }
    let mut out = Vec::with_capacity(fields.len() * 32);
    for ((ty, _), cell) in fields.iter().zip(cells) {
        out.extend_from_slice(&encode_word(ty, cell)?);
    }
    Some(out)
}

pub fn zero_cell(ty: &str) -> Option<String> {
    match static_of(ty)? {
        Static::Bool => Some("false".to_string()),
        Static::Address => Some(galeed::hexform::encode(&[0u8; 20])),
        Static::Bytes(len) => Some(galeed::hexform::encode(&vec![0u8; len])),
        Static::Uint(_) | Static::Int(_) => Some("0".to_string()),
    }
}

fn hex_of(text: &str, len: usize) -> Option<Vec<u8>> {
    let digits = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")).unwrap_or(text);
    let b = galeed::hexform::decode_digits(digits.as_bytes())?;
    (b.len() == len).then_some(b)
}

fn from_decimal(text: &str) -> Option<[u8; 32]> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut w = [0u8; 32];
    for d in text.bytes() {
        let mut carry = u32::from(d - b'0');
        for x in w.iter_mut().rev() {
            let v = u32::from(*x) * 10 + carry;
            *x = (v & 0xff) as u8;
            carry = v >> 8;
        }
        if carry != 0 {
            return None;
        }
    }
    Some(w)
}

fn decimal(w: &[u8; 32]) -> String {
    let mut digits: Vec<u8> = vec![0];
    for byte in w {
        let mut carry = u32::from(*byte);
        for d in digits.iter_mut() {
            carry += u32::from(*d) * 256;
            *d = (carry % 10) as u8;
            carry /= 10;
        }
        while carry > 0 {
            digits.push((carry % 10) as u8);
            carry /= 10;
        }
    }
    while digits.len() > 1 && digits.last() == Some(&0) {
        digits.pop();
    }
    digits.iter().rev().map(|d| char::from(b'0' + d)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_log_reads_back_through_the_carried_reader() {
        let entry = br#"{"body":{}}"#.to_vec();
        let hash = galeed::cryptox::sha256(&entry);
        let (topics, data) = event_log(ANCHORED, &[word(&[7u8; 20]), hash], &[Datum::Dynamic(&entry)]);
        assert_eq!(topics, vec![topic0(ANCHORED), word(&[7u8; 20]), hash]);
        assert_eq!(carried_bytes(&data, &hash), Some(entry), "携带形的 data 经 K1 那一具读回原字节");
        let (_, empty) = event_log(ANCHORED, &[word(&[7u8; 20]), hash], &[Datum::Dynamic(&[])]);
        assert_eq!(empty.len(), 64, "空 bytes:偏移字加长度字,零体");
        let (_, pub_data) = event_log("SomethingPublished(address,bytes,bytes32)", &[word(&[1u8; 20])], &[Datum::Dynamic(b"data:x"), Datum::Word([9u8; 32])]);
        assert_eq!(&pub_data[..32], &word_u64(64), "串的偏移指到两字头之后");
        assert_eq!(&pub_data[32..64], &[9u8; 32]);
        assert_eq!(&pub_data[64..96], &word_u64(6));
    }

    #[test]
    fn type_width_is_digits_only() {
        assert!(static_of("uint8").is_some() && static_of("bytes32").is_some());
        assert!(static_of("uint+8").is_none() && static_of("bytes+32").is_none() && static_of("uint08").is_none() && static_of("uint").is_none());
    }

    #[test]
    fn twenty_members_and_their_selectors_are_distinct() {
        let mut all: Vec<&str> = FUNCTIONS.iter().chain(EVENTS.iter()).copied().collect();
        assert_eq!(all.len(), 20, "二十成员");
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), 20);
        let mut sels: Vec<[u8; 4]> = FUNCTIONS.iter().map(|f| selector(f)).collect();
        sels.sort_unstable();
        sels.dedup();
        assert_eq!(sels.len(), 17, "十七个选择子两两不同");
        let hex = |f: &str| galeed::hexform::encode(&selector(f));
        assert_eq!(hex(SEAT_OF), "0x091dc3e2", "seatOf 签名不变,答形变");
        assert_eq!(hex(SET_PAYOUT), "0xc2fb1ceb");
        assert_eq!(hex(WITHDRAW), "0xff7885e8");
        assert_eq!(hex(ENGAGE), "0xd0dc0551");
        assert_eq!(hex(PARTY_ROLES), "0xc85735e7");
        assert_eq!(hex(OUTCOME_OF), "0xa7257fd6");
        assert_eq!(hex(ADVANCE_OF), "0x17008275");
        assert_eq!(hex(SUCCESSION_BOOK), "0xb14342d6");
        assert_eq!(hex(ROUTE_GAS), "0xf57c3db5");
        assert_eq!(hex(BOOK_CURRENT), "0xdc9d067b");
        assert_eq!(hex(BOOK_ROOT), "0x6e5ac882");
        assert_eq!(hex(ROUTE), "0xc9ec8d49");
    }

    #[test]
    fn the_anchor_topic_is_k1s_and_the_two_dynamic_calls_are_word_shaped() {
        assert_eq!(ANCHORED, galeed::kit::ANCHORED_CARRIED_SIGNATURE, "场所发的是携带形");
        let r = call_rule(&[1u8; 32], 0, &[2u8; 32], 1, &[], &[]);
        assert_eq!(r.len(), 4 + 6 * 32 + 32 + 32, "两段空 bytes 各一个长度字");
        assert_eq!(&r[4 + 4 * 32..4 + 5 * 32], &word_u64(6 * 32), "entry 的偏移");
        assert_eq!(&r[4 + 5 * 32..4 + 6 * 32], &word_u64(7 * 32), "extra 的偏移在 entry 那一段之后");
        let r = call_rule(&[1u8; 32], 0, &[2u8; 32], 1, &[9u8; 33], &[7u8; 1]);
        assert_eq!(r.len(), 4 + 6 * 32 + (32 + 64) + (32 + 32), "33 字节补到两个字,1 字节补到一个字");
        assert_eq!(&r[4 + 5 * 32..4 + 6 * 32], &word_u64((6 * 32 + 32 + 64) as u64));
        assert_eq!(r[4 + 6 * 32 + 32 + 33..4 + 6 * 32 + 32 + 64], [0u8; 31], "补位是零");
        let g = call_resign(&[1u8; 32], 0, &[2u8; 32], &[]);
        assert_eq!(g.len(), 4 + 4 * 32 + 32);
        assert_eq!(&g[4 + 3 * 32..4 + 4 * 32], &word_u64(4 * 32), "entry 的偏移");
        let g = call_resign(&[1u8; 32], 0, &[2u8; 32], &[5u8; 32]);
        assert_eq!(g.len(), 4 + 4 * 32 + 32 + 32);
        let e = call_engage(&[3u8; 32], &[[4u8; 20]], &[[5u8; 32]], &[6u8; 32], 9, &[7u8; 20]);
        assert_eq!(e.len(), 4 + 6 * 32 + 32 + 32 + 32 + 32);
        assert_eq!(&e[4 + 32..4 + 64], &word_u64(6 * 32), "members 的偏移在六字头之后");
        assert_eq!(&e[4 + 5 * 32..4 + 6 * 32], &word(&[7u8; 20]), "router 在末位");
        let o = call_outcome_of(&[1u8; 32], 0, 2, &[]);
        assert_eq!(o.len(), 4 + 4 * 32 + 32);
    }

    #[test]
    fn the_carried_data_decoder_is_k1s() {
        let bytes = b"ruling-bytes".to_vec();
        let hash = galeed::cryptox::sha256(&bytes);
        let mut data = word_u64(32).to_vec();
        data.extend_from_slice(&word_u64(bytes.len() as u64));
        data.extend_from_slice(&bytes);
        data.resize(32 * 3, 0);
        assert_eq!(carried_bytes(&data, &hash), Some(bytes.clone()));
        assert_eq!(carried_bytes(&data, &[0u8; 32]), None, "sha256 不等");
        assert_eq!(carried_bytes(&data[..64], &hash), None, "框不合");
    }

    #[test]
    fn tuple_type_strings_and_static_words() {
        let cells = |v: &[(&str, &str)]| Some(v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>());
        assert_eq!(tuple_types("(uint256 fee,address seller)"), cells(&[("uint256", "fee"), ("address", "seller")]));
        assert_eq!(tuple_types("()"), cells(&[]));
        assert_eq!(tuple_types("uint256 fee"), None);
        let mut w = [0u8; 32];
        w[31] = 1;
        assert_eq!(decode_word("bool", &w), Some(galeed::json::Value::Bool(true)));
        assert_eq!(decode_word("uint8", &w), Some(galeed::json::Value::Str("1".into())));
        w[0] = 1;
        assert_eq!(decode_word("uint8", &w), None, "超出八位");
        assert_eq!(decode_word("uint256", &[0xff; 32]), Some(galeed::json::Value::Str("115792089237316195423570985008687907853269984665640564039457584007913129639935".into())));
        assert_eq!(decode_word("uint256", &[0u8; 32]), Some(galeed::json::Value::Str("0".into())));
        assert_eq!(decode_word("string", &[0u8; 32]), None, "闭集外");
        assert_eq!(decode_word("uint07", &[0u8; 32]), None);
    }

    #[test]
    fn the_static_grammar_reads_int_arrays_and_nested_tuples_and_refuses_the_rest() {
        let got = shape("(int256 share,uint8[2] marks,(bool ok,bytes32 ref) note)").unwrap();
        let tys: Vec<&str> = got.iter().map(|(t, _)| t.as_str()).collect();
        assert_eq!(tys, ["int256", "uint8", "uint8", "bool", "bytes32"]);
        assert_eq!(got[1].1, "marks[0]");
        assert_eq!(got[4].1, "note.1");
        assert_eq!(static_len("(int256 share,uint8[2] marks,(bool ok,bytes32 ref) note)"), Some(5 * 32));
        assert_eq!(shape("((uint8,uint8)[2] pairs)").map(|c| c.len()), Ok(4), "元组的定长数组");
        assert_eq!(shape("(bytes data)"), Err(ShapeFault::Dynamic("bytes".into())));
        assert_eq!(shape("(uint8[] xs)"), Err(ShapeFault::Dynamic("uint8[]".into())));
        assert_eq!(shape("((string s) t)"), Err(ShapeFault::Dynamic("string".into())));
        assert_eq!(shape("(fixed128x18 r)"), Err(ShapeFault::Unknown("fixed128x18".into())), "定点型不做");
        assert_eq!(shape("(function f)"), Err(ShapeFault::Unknown("function".into())), "函数型不做");
        assert_eq!(shape("(()[18446744073709551615] x)"), Err(ShapeFault::Unknown("()".into())), "空元组无叶,拒");
        assert_eq!(shape("(() x)"), Err(ShapeFault::Unknown("()".into())));
        assert_eq!(shape("()"), Ok(Vec::new()), "整串空元组仍是「不收」");
        assert_eq!(shape("   "), Err(ShapeFault::Blank), "纯空白串单列");
        assert_eq!(shape(""), Err(ShapeFault::NotTuple), "空串不是元组(场所不收 extra 由读者另判)");
        assert_eq!(shape("(uint8[100000000] xs)"), Err(ShapeFault::TooLarge));
        let minus_one = encode_word("int8", "-1").unwrap();
        assert_eq!(minus_one, [0xff; 32]);
        assert_eq!(decode_word("int8", &minus_one), Some(galeed::json::Value::Str("-1".into())));
        assert_eq!(decode_word("int256", &encode_word("int256", "-128").unwrap()), Some(galeed::json::Value::Str("-128".into())));
        assert!(encode_word("int8", "-128").is_some() && encode_word("int8", "127").is_some());
        assert_eq!(encode_word("int8", "128"), None);
        assert_eq!(encode_word("int8", "-129"), None);
        assert_eq!(encode_word("int8", "-0"), Some([0u8; 32]));
        let mut bent = [0u8; 32];
        bent[31] = 0x80;
        assert_eq!(decode_word("int8", &bent), None, "符号位没有向上延伸即读不成");
        assert_eq!(decode_word("int16", &bent), Some(galeed::json::Value::Str("128".into())));
        let f = shape("(int16 a,bool[2] b)").unwrap();
        let bytes = encode_tuple(&f, &["-2".into(), "true".into(), "false".into()]).unwrap();
        assert_eq!(bytes.len(), static_len("(int16 a,bool[2] b)").unwrap());
    }
}
