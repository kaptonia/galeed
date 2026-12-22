use crate::amanah;
use crate::resolve;
use galeed::json::Value;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Item {
    pub chain_id: u64,
    pub contract: String,
    pub code_hash: String,
    pub standard: bool,
    pub from_block: u64,
    pub track: String,
}

pub fn subscribed(rows: &[crate::ledger::Row]) -> Vec<Item> {
    subscriptions(&amanah::following(&amanah::versions(rows), rows))
}

pub const R_NO_REGISTRY: &str = "cases.rebuild.no-registry";
pub const R_NO_JUDGE_DOC: &str = "cases.rebuild.no-judge-doc";
pub const R_UNREAD: &str = "cases.rebuild.unread";

#[derive(Clone, Debug)]
pub struct Rebuilt {
    pub versions: Vec<amanah::Version>,
    pub docs: Vec<(String, Vec<u8>)>,
    pub keys: Vec<String>,
}


pub fn from_registry(data: &std::path::Path, who: &crate::account::Signer, over: Option<&crate::publish::Wire>) -> Result<Rebuilt, String> {
    use galeed_cli::names as n;
    let addr = who.account();
    let (chain, registry) = crate::endpoints::registry(data, addr).ok_or(R_NO_REGISTRY)?;
    let w = match over {
        Some(w) => w.clone(),
        None => crate::endpoints::wire(data, addr, Some(chain)).ok_or(crate::endpoints::NO_SECTION)?,
    };
    let net = crate::publish::net_for(&w).map_err(|_| crate::endpoints::BAD_SHAPE.to_string())?;
    let table = net.endpoints(&[chain]).map_err(|_| crate::endpoints::BAD_SHAPE.to_string())?;
    let unread = |said: String| match said.split_once(crate::lang::DETAIL_JOIN) {
        Some((_, detail)) => crate::lang::with_detail(R_UNREAD, detail),
        None => crate::lang::with_detail(R_UNREAD, said),
    };
    let (logs, lineage) = crate::admission::resolve_on(&net, &table, chain, &registry, addr).map_err(unread)?;
    let keys = crate::admission::lineage_keys(&lineage, &[who.key().to_string()]);
    let docs = galeed_cli::exit::judge_docs(&logs, &keys);
    if docs.is_empty() {
        return Err(R_NO_JUDGE_DOC.to_string());
    }
    let listed = addr.to_ascii_lowercase();
    let id = galeed_roster::resolve_identity(&logs, &listed);
    let ledger = match galeed_cli::v4::member_ledger(&net, &logs, chain, &registry.to_ascii_lowercase(), &listed, &id, galeed_cli::v4::Whole::Own) {
        Ok(Ok(m)) => m,
        Ok(Err(face)) => return Err(crate::lang::with_detail(R_UNREAD, crate::roster::reason_of(&face))),
        Err(m) => return Err(crate::lang::with_detail(R_UNREAD, m.text())),
    };
    let entries: Vec<(String, Vec<u8>)> = ledger.entries.iter().filter_map(|b| galeed::entry::check(b).ok().map(|e| (galeed::hexform::encode(&e.id), b.clone()))).collect();
    let versions = amanah::versions_in(entries.iter().map(|(id, b)| (id.as_str(), b.as_slice())));
    let mut kept = Vec::new();
    for doc in &docs {
        let Some(entry_id) = doc.get(n::J_AMANAH).and_then(|a| a.get(n::J_ENTRY_ID)).and_then(Value::as_str).map(str::to_ascii_lowercase) else { continue };
        let Ok(bytes) = galeed::json::canonical(doc) else { continue };
        let _ = amanah::keep_doc(data, addr, &entry_id, &bytes);
        kept.push((entry_id, bytes));
    }
    crate::desk_trace::mark(galeed::marks::Feature::J5);
    Ok(Rebuilt { versions, docs: kept, keys })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VenueRow {
    pub chain_id: u64,
    pub standard: bool,
    pub key: String,
    pub personal: bool,
    pub guilds: usize,
    pub left: bool,
}

pub fn by_venue(items: &[Item], left: &[Item]) -> Vec<VenueRow> {
    let key_of = |it: &Item| (if it.standard { &it.code_hash } else { &it.contract }).to_ascii_lowercase();
    let mut rows: Vec<(VenueRow, Vec<String>)> = Vec::new();
    for (it, gone) in items.iter().map(|i| (i, false)).chain(left.iter().map(|i| (i, true))) {
        let k = key_of(it);
        let at = match rows.iter().position(|(r, _)| r.chain_id == it.chain_id && r.standard == it.standard && r.key == k) {
            Some(i) => i,
            None => {
                rows.push((VenueRow { chain_id: it.chain_id, standard: it.standard, key: k, personal: false, guilds: 0, left: false }, Vec::new()));
                rows.len() - 1
            }
        };
        let (row, guilds) = &mut rows[at];
        if gone {
            row.left = true;
        } else if it.track == galeed_cli::names::TRACK_PERSONAL {
            row.personal = true;
        } else if !guilds.contains(&it.track) {
            guilds.push(it.track.clone());
            row.guilds = guilds.len();
        }
    }
    rows.into_iter().map(|(r, _)| r).collect()
}

pub fn subscriptions(versions: &[amanah::Version]) -> Vec<Item> {
    let mut out = Vec::new();
    for v in versions {
        if v.track == galeed_cli::names::TRACK_PERSONAL {
            out.extend(declared(&v.body, &v.track));
        } else {
            out.extend(from_quote_keys(&v.body, &v.track));
        }
    }
    out.sort_by(|a, b| (a.chain_id, &a.contract, &a.code_hash, &a.track).cmp(&(b.chain_id, &b.contract, &b.code_hash, &b.track)));
    out.dedup();
    out
}


pub fn declared(body: &Value, track: &str) -> Vec<Item> {
    let mut out = Vec::new();
    for (key, standard) in [(amanah::member::VENUES, false), (amanah::member::STANDARDS, true)] {
        let Some(Value::Arr(items)) = body.get(key) else { continue };
        for it in items {
            let chain = match it.get(amanah::member::CHAIN_ID) {
                Some(Value::Int(n)) => *n,
                _ => continue,
            };
            out.push(Item {
                chain_id: chain,
                contract: it.get(amanah::member::CONTRACT).and_then(Value::as_str).unwrap_or_default().to_string(),
                code_hash: it.get(amanah::member::CODE_HASH).and_then(Value::as_str).unwrap_or_default().to_string(),
                standard,
                from_block: match (standard, it.get(amanah::member::FROM_BLOCK)) {
                    (true, Some(Value::Int(n))) => *n,
                    _ => 0,
                },
                track: track.to_string(),
            });
        }
    }
    out
}

fn key_of(key: &str) -> Option<galeed_roster::QuoteKey> {
    galeed_roster::quote_key(key).ok()
}


pub fn from_quote_keys(body: &Value, track: &str) -> Vec<Item> {
    let pinned: Vec<Item> = declared(body, track).into_iter().filter(|it| !it.standard).collect();
    let mut out = pinned.clone();
    let Some(Value::Obj(quotes)) = body.get(amanah::member::QUOTES) else { return out };
    for (key, _) in quotes {
        let Some(k) = key_of(key) else { continue };
        let (standard, who) = match &k.item {
            galeed_roster::QuoteItem::Address(a) => (false, a.clone()),
            galeed_roster::QuoteItem::Standard(h) => (true, h.clone()),
        };
        if !standard && pinned.iter().any(|p| p.chain_id == k.chain && p.contract.eq_ignore_ascii_case(&who)) {
            continue;
        }
        out.push(Item {
            chain_id: k.chain,
            contract: if standard { String::new() } else { who.clone() },
            code_hash: if standard { who } else { String::new() },
            standard,
            from_block: 0,
            track: track.to_string(),
        });
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deployment {
    pub address: String,
    pub code_hash: String,
    pub item: Item,
}

impl Deployment {
    pub fn obliged(&self) -> bool {
        !self.code_hash.is_empty() && self.code_hash.eq_ignore_ascii_case(&self.item.code_hash)
    }

}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Offers,
    ToRule,
    Unanchored,
    Disagreements,
}

impl Group {
    pub const ALL: [Group; 4] = [Group::Offers, Group::ToRule, Group::Unanchored, Group::Disagreements];
    pub fn key(self) -> &'static str {
        match self {
            Group::Offers => "watch.group.offers",
            Group::ToRule => "watch.group.to-rule",
            Group::Unanchored => "watch.group.unanchored",
            Group::Disagreements => "watch.group.disagreements",
        }
    }

    pub fn sentence(self) -> crate::lang::Key {
        match self {
            Group::Offers => crate::lang::Key::WatchGroupOffers,
            Group::ToRule => crate::lang::Key::WatchGroupToRule,
            Group::Unanchored => crate::lang::Key::WatchGroupUnanchored,
            Group::Disagreements => crate::lang::Key::WatchGroupDisagreements,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub group: Group,
    pub about: String,
    pub says: String,
    pub item: Option<Item>,
    pub case: Option<(String, u64)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seat {
    pub case_id: String,
    pub seat: u64,
    pub at: String,
    pub amanah_hash: String,
    pub accepted: u64,
    pub state: u64,
    pub state_name: String,
    pub rungs: u64,
    pub rung_min: u64,
    pub rung_max: u64,
    pub window_end: u64,
    pub window_start: Option<u64>,
    pub amount: crate::money::Raw,
    pub standby_credited: crate::money::Raw,
    pub ruling_credited: crate::money::Raw,
    pub token: String,
    pub parties: Vec<String>,
    pub block: Option<u64>,
    pub judge: String,
    pub sourcing: Option<&'static str>,
    pub read: galeed_venue::seat::Seat,
    pub quote: Option<String>,
}

impl Seat {
    pub fn venue_at<'a>(&'a self, item: &'a Item) -> &'a str {
        if self.at.is_empty() { &item.contract } else { &self.at }
    }

    pub fn of(read: &galeed_venue::seat::Seat, case_id: &str) -> Seat {
        Seat {
            case_id: case_id.to_string(),
            seat: 0,
            at: String::new(),
            amanah_hash: read.amanah_hash.clone(),
            accepted: read.accepted,
            state: read.state,
            state_name: read.state_name().unwrap_or_default().to_string(),
            rungs: read.rungs,
            rung_min: read.rung_min,
            rung_max: read.rung_max,
            window_end: read.window_end,
            window_start: Some(read.window_start),
            amount: crate::money::Raw::of(&read.amount),
            standby_credited: crate::money::Raw::of(&read.standby_credited),
            ruling_credited: crate::money::Raw::of(&read.ruling_credited),
            token: read.token.clone(),
            parties: read.parties.iter().map(|p| p.to_ascii_lowercase()).collect(),
            block: None,
            judge: read.judge.to_ascii_lowercase(),
            sourcing: None,
            read: read.clone(),
            quote: None,
        }
    }

    pub fn terms_hash(&self) -> &str {
        &self.read.terms_hash
    }

    pub fn disputed(&self) -> bool {
        self.state_name == galeed_venue::seat::STATES[1]
    }
}

pub fn group_of(seat: &Seat, resolved: &resolve::Resolved) -> Group {
    if resolved.says().is_some() {
        return Group::Disagreements;
    }
    if still_offer(seat) {
        return Group::Offers;
    }
    if seat.disputed() { Group::ToRule } else { Group::Offers }
}

fn still_offer(seat: &Seat) -> bool {
    seat.accepted == 0
}



pub fn over_cap(amount: &crate::money::Raw, cap: Option<&str>) -> bool {
    let (Some(a), Some(c)) = (amount.word(), cap.and_then(galeed_cli::v7::amount_word)) else { return false };
    c != [0u8; 32] && a > c
}

pub fn in_flight_for(seats: &[Seat]) -> usize {
    seats.iter().filter(|s| s.state_name == galeed_venue::seat::STATES[0] || s.disputed()).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cell_the_venue_reads_reaches_the_window_whole() {
        let venue = galeed_venue::seat::Seat {
            judge: "0xAB".into(), amanah_hash: "0x01".into(), terms_hash: "0x02".into(), quote_hash: "0x03".into(), window_start: 4, window_end: 5, accepted: 1, state: 1,
            rungs: 3, rung_min: 1, rung_max: 2, token: "0xtok".into(), amount: "1000".into(),
            standby_credited: "6".into(), ruling_credited: "7".into(), parties: vec!["0xAA".into()],
        };
        let seat = Seat::of(&venue, "c");
        assert_eq!(seat.read, venue, "victim: a judge who cannot see the terms the seat was opened on; the window holds the venue's read whole");
        assert_eq!(seat.terms_hash(), "0x02");
    }

    #[test]
    fn a_seats_window_start_comes_with_the_seat() {
        let venue = galeed_venue::seat::Seat {
            judge: "0xAB".into(), amanah_hash: String::new(), terms_hash: String::new(), quote_hash: String::new(), window_start: 1_700_000_123, window_end: 1_700_086_523, accepted: 1, state: 0,
            rungs: 0, rung_min: 0, rung_max: 0, token: "0xtok".into(), amount: "1000".into(),
            standby_credited: "0".into(), ruling_credited: "0".into(), parties: Vec::new(),
        };
        assert_eq!(Seat::of(&venue, "0xc").window_start, Some(1_700_000_123));
        assert_eq!(Seat::default().window_start, None, "没有这一格即未读");
    }

    #[test]
    fn a_seat_carries_its_two_credited_cells_from_the_venue_face() {
        let venue = galeed_venue::seat::Seat {
            judge: "0xAB".into(), amanah_hash: String::new(), terms_hash: String::new(), quote_hash: String::new(), window_start: 0, window_end: 0, accepted: 1, state: 0,
            rungs: 0, rung_min: 0, rung_max: 0, token: "0xtok".into(), amount: "1000".into(),
            standby_credited: format!("0x{:064x}", 7u8), ruling_credited: "9".into(), parties: Vec::new(),
        };
        let seat = Seat::of(&venue, "c");
        assert_eq!((seat.amount.value(), seat.standby_credited.value(), seat.ruling_credited.value()), (Some(1000), Some(7), Some(9)));
        let none = Seat::default();
        assert!(none.standby_credited.is_empty() && none.ruling_credited.is_empty(), "a face without the cells reads none, never zero");
    }

    #[test]
    fn only_a_well_formed_quote_key_subscribes() {
        let a = "0xabababababababababababababababababababab";
        let q = |k: &str| (k.to_string(), Value::Str("0x".into()));
        let body = Value::Obj(vec![(amanah::member::QUOTES.to_string(), Value::Obj(vec![
            q(&format!("31337:{a}")),
            q(&format!("031337:{a}")),
            q(&format!("31337:{}", a.to_ascii_uppercase().replace("0X", "0x"))),
            q(&format!("31337:{a}:{a}:{a}")),
        ]))]);
        let got = from_quote_keys(&body, "t");
        assert_eq!(got.len(), 1, "只有那一枚成形的键");
        assert_eq!((got[0].chain_id, got[0].contract.as_str()), (31337, a));
    }

    #[test]
    fn a_guild_tracks_covenant_venues_subscribe_and_a_bare_chain_key_lists_none() {
        let (a, b, h) = ("0xabababababababababababababababababababab", "0xcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd", format!("0x{}", "ef".repeat(32)));
        let body = Value::Obj(vec![
            (amanah::member::QUOTES.to_string(), Value::Obj(vec![("31337".to_string(), Value::Str("0x".into())), (format!("31337:{a}"), Value::Str("0x".into()))])),
            (
                amanah::member::VENUES.to_string(),
                Value::Arr(vec![Value::Obj(vec![
                    (amanah::member::CHAIN_ID.to_string(), Value::Int(31337)),
                    (amanah::member::CODE_HASH.to_string(), Value::Str(h.clone())),
                    (amanah::member::CONTRACT.to_string(), Value::Str(b.into())),
                ])]),
            ),
        ]);
        let got: Vec<(u64, String, String)> = from_quote_keys(&body, "t").into_iter().map(|i| (i.chain_id, i.contract, i.code_hash)).collect();
        assert_eq!(got, vec![(31337, b.to_string(), h), (31337, a.to_string(), String::new())]);
    }

    #[test]
    fn an_address_key_takes_the_code_its_covenant_pins_for_that_address() {
        let (b, h) = ("0xcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd", format!("0x{}", "ef".repeat(32)));
        let body = Value::Obj(vec![
            (amanah::member::QUOTES.to_string(), Value::Obj(vec![(format!("31337:{b}"), Value::Str("0x".into()))])),
            (
                amanah::member::VENUES.to_string(),
                Value::Arr(vec![Value::Obj(vec![
                    (amanah::member::CHAIN_ID.to_string(), Value::Int(31337)),
                    (amanah::member::CODE_HASH.to_string(), Value::Str(h.clone())),
                    (amanah::member::CONTRACT.to_string(), Value::Str(b.into())),
                ])]),
            ),
        ]);
        let got = subscriptions(&[amanah::Version { entry_id: String::new(), seq: 0, version: 1, text_sha256: String::new(), track: "t".into(), body: body.clone() }]);
        assert_eq!(got.iter().map(|i| (i.contract.as_str(), i.code_hash.as_str())).collect::<Vec<_>>(), vec![(b, h.as_str())], "同址两源只出一项,带钉码");
        let other = format!("0x{}", "aa".repeat(32));
        assert!(!Deployment { address: b.into(), code_hash: other, item: got[0].clone() }.obliged(), "码不合即无义务");
    }

    fn body_with(venues: Vec<(u64, &str, &str)>, standards: Vec<(u64, &str)>) -> Value {
        let mut m = Vec::new();
        if !venues.is_empty() {
            m.push((
                amanah::member::VENUES.to_string(),
                Value::Arr(
                    venues
                        .into_iter()
                        .map(|(c, a, h)| {
                            Value::Obj(vec![
                                (amanah::member::CHAIN_ID.to_string(), Value::Int(c)),
                                (amanah::member::CONTRACT.to_string(), Value::Str(a.into())),
                                (amanah::member::CODE_HASH.to_string(), Value::Str(h.into())),
                            ])
                        })
                        .collect(),
                ),
            ));
        }
        if !standards.is_empty() {
            m.push((
                amanah::member::STANDARDS.to_string(),
                Value::Arr(standards.into_iter().map(|(c, h)| Value::Obj(vec![(amanah::member::CHAIN_ID.to_string(), Value::Int(c)), (amanah::member::CODE_HASH.to_string(), Value::Str(h.into()))])).collect()),
            ));
        }
        Value::Obj(m)
    }

    fn version(track: &str, body: Value) -> amanah::Version {
        amanah::Version { entry_id: "0xe".into(), seq: 0, version: 1, text_sha256: "0xt".into(), track: track.into(), body }
    }

    #[test]
    fn the_subscription_list_takes_both_tracks() {
        let personal = version("personal", body_with(vec![(1, "0xaa", "0xcc")], vec![(1, "0xdd")]));
        let guild_body = Value::Obj(vec![(
            amanah::member::QUOTES.to_string(),
            Value::Obj(vec![(format!("2:{}", "0x".to_owned() + &"e".repeat(64)), Value::Str("0x00".into())), (format!("2:0x{}", "b".repeat(40)), Value::Str("0x00".into()))]),
        )]);
        let guild = version("galeed:guild:1:0xg", guild_body);
        let all = subscriptions(&[personal, guild]);
        assert_eq!(all.len(), 4);
        assert_eq!(all.iter().filter(|i| i.standard).count(), 2);
        assert_eq!(all.iter().filter(|i| i.track == "personal").count(), 2);
    }

    #[test]
    fn a_deployment_whose_code_does_not_match_carries_no_obligation() {
        let item = Item { chain_id: 1, contract: "0xaa".into(), code_hash: "0xCC".into(), track: "personal".into(), ..Item::default() };
        assert!(Deployment { address: "0xaa".into(), code_hash: "0xcc".into(), item: item.clone() }.obliged(), "大小写不算不符");
        assert!(!Deployment { address: "0xaa".into(), code_hash: "0xdd".into(), item: item.clone() }.obliged());
        assert!(!Deployment { address: "0xaa".into(), code_hash: String::new(), item }.obliged());
    }

    #[test]
    fn an_offer_seat_never_lands_in_the_ruling_group() {
        let ok = resolve::Resolved {
            case_id: "0xc".into(),
            seat: 0,
            not_offered: false, guild_copy: false, covenant: None, quote_type: None, extra_type: None, hit: Some(resolve::Hit { key: resolve::Key::Text, entry_id: "0xe".into(), version: 1, track: "personal".into() }),
            chain: Some(1),
            quote: resolve::Quote::Agrees,
            accept: resolve::Accept::Agrees,
        };
        let offer = Seat { accepted: 0, state_name: galeed_venue::seat::STATES[0].into(), ..Seat::default() };
        assert_eq!(group_of(&offer, &ok), Group::Offers);
        let seated = Seat { accepted: 1, state_name: galeed_venue::seat::STATES[0].into(), ..Seat::default() };
        assert_eq!(group_of(&seated, &ok), Group::Offers, "接了而没起争议,还不到待裁");
        let disputed = Seat { accepted: 1, state_name: galeed_venue::seat::STATES[1].into(), ..Seat::default() };
        assert_eq!(group_of(&disputed, &ok), Group::ToRule);
        let bad = resolve::Resolved { quote: resolve::Quote::NoShare, ..ok };
        assert_eq!(group_of(&disputed, &bad), Group::Disagreements);
    }

    #[test]
    fn the_amount_cap_is_only_flagged_when_both_numbers_read() {
        assert!(over_cap(&crate::money::Raw::of("200"), Some("100")));
        assert!(!over_cap(&crate::money::Raw::of("100"), Some("100")));
        assert!(!over_cap(&crate::money::Raw::of("200"), Some("0")), "零即不设上限");
        assert!(!over_cap(&crate::money::Raw::of("200"), None), "读不出上限即不标(**不猜一个上限**)");
        assert!(!over_cap(&crate::money::Raw::of("不是数"), Some("100")));
        assert!(over_cap(&crate::money::Raw::of("0x00000000000000000000000000000000000000000000000000000000000003e8"), Some("100")), "seatOf 那一格是十六进制");
        assert!(!over_cap(&crate::money::Raw::of("0x0000000000000000000000000000000000000000000000000000000000000032"), Some("100")));
        assert!(over_cap(&crate::money::Raw::of("0x0000000000000000000000000000000100000000000000000000000000000000"), Some("1")), "标的 2^128、上限 1:超");
        assert!(over_cap(&crate::money::Raw::of(&format!("0x{}", "f".repeat(64))), Some("340282366920938463463374607431768211455")), "标的 2^256 − 1、上限 2^128 − 1:超");
        assert!(!over_cap(&crate::money::Raw::of("0x0000000000000000000000000000000100000000000000000000000000000000"), Some("340282366920938463463374607431768211456")), "两侧 2^128:等即不超");
        assert!(over_cap(&crate::money::Raw::of("0x0000000000000000000000000000000100000000000000000000000000000001"), Some("340282366920938463463374607431768211456")), "上限 2^128、标的再大一:超");
    }

    #[test]
    fn in_flight_counts_seated_and_disputed_only() {
        let s = |name: &str| Seat { state_name: name.into(), ..Seat::default() };
        let all: Vec<Seat> = galeed_venue::seat::STATES.iter().map(|n| s(n)).collect();
        assert_eq!(in_flight_for(&all), 2, "六态里只有 seated 与 disputed 在飞");
    }

    #[test]
    fn the_subscriptions_are_a_row_a_venue() {
        let hash = format!("0x{}", "9f".repeat(32));
        let std_item = |track: &str| Item { chain_id: 1, standard: true, code_hash: hash.clone(), track: track.to_string(), ..Item::default() };
        let mut items: Vec<Item> = (0..6).map(|g| std_item(&format!("0x{:040x}", 0x6000 + g))).collect();
        items.push(std_item(galeed_cli::names::TRACK_PERSONAL));
        let addr = Item { chain_id: 1, contract: format!("0x{}", "44".repeat(20)), track: galeed_cli::names::TRACK_PERSONAL.to_string(), ..Item::default() };
        items.push(addr.clone());
        let rows = by_venue(&items, &[]);
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].standard, rows[0].personal, rows[0].guilds, rows[0].left), (true, true, 6, false));
        assert_eq!((rows[1].standard, rows[1].personal, rows[1].guilds), (false, true, 0));
        let left = vec![std_item(&format!("0x{:040x}", 0x7000))];
        assert!(by_venue(&items, &left)[0].left, "退出的行会照旧另说");
    }
}
