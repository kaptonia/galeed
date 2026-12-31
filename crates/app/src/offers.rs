use crate::amanah;
use crate::stage::Stage;
use crate::watch::Seat;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    ByHand,
    SendNow,
    CapReached { open: u64, cap: u64 },
    VenueSide,
    QuoteApart,
    QuoteUnproven,
    NoQuote { token: String },
    GuildCopy,
    Unread,
    Past,
    LandsLate,
    NotAnOffer,
}

impl Decision {
    pub fn button_on(&self) -> bool {
        self.action() == ACTION_BY_HAND
    }
    pub const fn action(&self) -> &'static str {
        match self {
            Decision::ByHand | Decision::VenueSide | Decision::QuoteUnproven | Decision::CapReached { .. } => ACTION_BY_HAND,
            Decision::SendNow => ACTION_SEND_NOW,
            _ => ACTION_NONE,
        }
    }
    pub fn says(&self) -> &'static str {
        match self {
            Decision::ByHand => SAYS_BY_HAND,
            Decision::SendNow => SAYS_SEND_NOW,
            Decision::CapReached { .. } => SAYS_CAP,
            Decision::VenueSide => SAYS_VENUE_SIDE,
            Decision::QuoteApart => SAYS_QUOTE_APART,
            Decision::QuoteUnproven => SAYS_QUOTE_UNPROVEN,
            Decision::NoQuote { .. } => SAYS_NO_QUOTE,
            Decision::GuildCopy => crate::resolve::SAYS_GUILD_COPY,
            Decision::Unread => SAYS_UNREAD,
            Decision::Past => galeed_cli::names::D_PAST_WINDOW,
            Decision::LandsLate => galeed_cli::names::D_LANDS_LATE,
            Decision::NotAnOffer => SAYS_NOT_OFFER,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    pub now: crate::chaintime::ChainNow,
    pub block_secs: Option<u64>,
}

pub const ACTION_NONE: &str = "none";
pub const ACTION_BY_HAND: &str = "by-hand";
pub const ACTION_SEND_NOW: &str = "send-now";

pub const SAYS_BY_HAND: &str = "offers.by-hand";
pub const SAYS_SEND_NOW: &str = "offers.send-now";
pub const SAYS_CAP: &str = "offers.cap";
pub const SAYS_VENUE_SIDE: &str = "offers.venue-side";
pub const SAYS_QUOTE_APART: &str = "offers.quote-apart";
pub const SAYS_QUOTE_UNPROVEN: &str = "offers.quote-unproven";
pub fn not_own(locked: galeed_cli::v3::Locked, form: Option<&str>) -> Option<&'static str> {
    if locked.taken(form) {
        return None;
    }
    Some(if locked == galeed_cli::v3::Locked::Apart { SAYS_QUOTE_APART } else { SAYS_QUOTE_UNPROVEN })
}

pub const SAYS_NO_QUOTE: &str = "offers.no-quote";
pub const SAYS_UNREAD: &str = "offers.covenant-unread";
pub const SAYS_NOT_OFFER: &str = "offers.not-offer";

pub fn decide(seat: &Seat, clock: Clock, mode: &str, open: u64, cap: Option<u64>, quotes: &[amanah::Quote], chain_id: u64, contract: &str, code_hash: &str, quote_keys: &str, not_own: Option<&str>) -> Decision {
    match Stage::of(seat, clock.now) {
        Stage::Offer => {}
        Stage::OfferPast => return Decision::Past,
        Stage::InHand | Stage::InHandPast | Stage::Disputed | Stage::DisputedPast | Stage::Ended => return Decision::NotAnOffer,
    }
    if clock.now.secs() != 0 && seat.window_end != 0 && clock.block_secs.is_some_and(|b| galeed_cli::v3::lands_late(seat.window_end, clock.now.secs(), b)) {
        return Decision::LandsLate;
    }
    if !quoted(quotes, chain_id, contract, code_hash, &seat.token, quote_keys) {
        return Decision::NoQuote { token: seat.token.clone() };
    }
    if not_own == Some(SAYS_QUOTE_APART) {
        return Decision::QuoteApart;
    }
    if mode == galeed_cli::names::MODE_VENUE {
        return Decision::VenueSide;
    }
    if mode == galeed_cli::names::MODE_DESK {
        return match (not_own, cap) {
            (Some(_), _) => Decision::QuoteUnproven,
            (None, Some(c)) if galeed_cli::v3::cap_reached(open, cap) => Decision::CapReached { open, cap: c },
            (None, _) => Decision::SendNow,
        };
    }
    Decision::ByHand
}

pub fn frozen_material(versions: &[amanah::Version], word: &str, terms: &crate::resolve::Terms, covenant: &dyn Fn(&str) -> Result<Option<galeed::json::Value>, String>) -> Result<Option<(galeed::json::Value, galeed::json::Value)>, String> {
    use galeed::json::Value;
    let index = crate::resolve::index(versions, &Default::default(), &|_: &str| None);
    let rested = crate::resolve::rested(&index, word, terms);
    let Some(hit) = rested.hit() else {
        return match rested.on {
            crate::resolve::Frozen::GuildCopy => Err(crate::resolve::SAYS_GUILD_COPY.to_string()),
            _ => Ok(None),
        };
    };
    let body = versions.iter().find(|v| v.entry_id.eq_ignore_ascii_case(&hit.entry_id)).map_or(Value::Null, |v| v.body.clone());
    let quotes = match (rested.own.clone(), rested.pool()) {
        (Some(own), _) => own,
        (None, Some(track)) => covenant(track)?.unwrap_or(Value::Null),
        (None, None) => body.get(amanah::member::QUOTES).cloned().unwrap_or(Value::Null),
    };
    Ok(Some((body, quotes)))
}

pub fn keys_of(quotes: &galeed::json::Value) -> Vec<amanah::Quote> {
    quotes.as_obj().unwrap_or_default().iter().map(|(k, _)| amanah::Quote { key: k.clone(), ..Default::default() }).collect()
}

pub fn frozen_quotes_token(body: &galeed::json::Value, quotes: &galeed::json::Value, chain_id: u64, contract: &str, code_hash: &str, standard: bool, token: &str) -> bool {
    let keys = keys_of(quotes);
    quoted(&keys, chain_id, contract, code_hash, token, &crate::resolve::quote_keys_of(body, chain_id, code_hash, standard))
}

fn quoted(quotes: &[amanah::Quote], chain_id: u64, contract: &str, code_hash: &str, token: &str, quote_keys: &str) -> bool {
    amanah::pick(quotes, chain_id, contract, code_hash, token, quote_keys).is_some()
}



#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fees {
    pub standby: Option<crate::money::Raw>,
    pub litigation: Option<crate::money::Raw>,
    pub litigation_says: &'static str,
    pub token: String,
    pub cap_in_token: Option<crate::money::Raw>,
}

pub const LITIGATION_READ: &str = "offers.litigation.read";
pub const LITIGATION_UNREAD: &str = "offers.litigation.unread";

pub fn fees(seat: &Seat, cap_in_token: Option<String>) -> Fees {
    let read = |r: &crate::money::Raw| r.word().map(|_| r.clone());
    let litigation = read(&seat.ruling_credited);
    let says = if litigation.is_some() { LITIGATION_READ } else { LITIGATION_UNREAD };
    Fees { standby: read(&seat.standby_credited), litigation, litigation_says: says, token: seat.token.clone(), cap_in_token: cap_in_token.as_deref().map(crate::money::Raw::of) }
}


pub fn countdown(window_end: u64, chain_now: crate::chaintime::ChainNow) -> Option<u64> {
    if window_end == 0 {
        return None;
    }
    Some(window_end.saturating_sub(chain_now.secs()))
}


fn is_open(s: &Seat) -> bool {
    Stage::of(s, crate::chaintime::ChainNow::default()).shelf() == crate::stage::Shelf::InHand
}

pub fn open_on_item(seats: &[Seat], items: &[crate::watch::Item], unread: &[(crate::watch::Item, String, String)], item: &crate::watch::Item, this: &Seat) -> u64 {
    let same = |x: &crate::watch::Item| x.chain_id == item.chain_id && x.standard == item.standard && if item.standard { x.code_hash.eq_ignore_ascii_case(&item.code_hash) } else { x.contract.eq_ignore_ascii_case(&item.contract) };
    let held = seats.iter().zip(items).filter(|(s, x)| same(x) && is_open(s)).map(|(s, x)| (s.venue_at(x).to_string(), s.case_id.clone()));
    let held = held.chain(unread.iter().filter(|(x, ..)| same(x)).map(|(_, at, case)| (at.clone(), case.clone())));
    galeed_cli::v3::open_beside(held, (this.venue_at(item), &this.case_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_amounts_are_the_seats_two_credited_fields() {
        let full = format!("0x{}", "f".repeat(64));
        let seat = Seat { standby_credited: crate::money::Raw::of(&full), ruling_credited: crate::money::Raw::of("0x0"), ..offer("0xtok") };
        let f = fees(&seat, Some("50000".into()));
        assert_eq!(f.standby, Some(crate::money::Raw::of(&full)), "满字照读");
        assert_eq!(f.litigation, Some(crate::money::Raw::of("0x0")));
        assert_eq!(f.litigation_says, LITIGATION_READ);
        assert_eq!(f.cap_in_token, Some("50000".into()));
        let bare = fees(&offer("0xtok"), None);
        assert_eq!((bare.standby, bare.litigation, bare.litigation_says), (None, None, LITIGATION_UNREAD), "脸上没有即未读");
    }

    fn quote(bps: &str) -> amanah::Quote {
        let mut q = amanah::Quote::blank(&amanah::quote_key(1, "0xaa", Some("0xtok")), "(address token,uint16 premiumBps)");
        q.cells = vec!["0x1111111111111111111111111111111111111111".into(), bps.into()];
        q
    }

    fn offer(token: &str) -> Seat {
        Seat { case_id: "0xc".into(), seat: 0, at: String::new(), amanah_hash: String::new(), accepted: 0, rungs: 0, rung_min: 0, rung_max: 0, state: 0, state_name: galeed_venue::seat::STATES[0].into(), window_end: 0, window_start: None, amount: "10000".into(), standby_credited: Default::default(), ruling_credited: Default::default(), token: token.into(), parties: Vec::new(), block: None, judge: String::new(), sourcing: None, read: Default::default(), code: String::new() }
    }

    #[test]
    fn a_seat_named_under_a_member_s_guild_copy_is_refused_by_name_at_the_take() {
        use galeed::json::Value;
        let pointer = "galeed:guild:31337:0x00000000000000000000000000000000000000b2";
        let body = Value::Obj(vec![("text_md".into(), Value::Str("行会约法".into())), ("track".into(), Value::Obj(vec![("kind".into(), Value::Str("guild".into())), ("pointer".into(), Value::Str(pointer.into()))])), ("version".into(), Value::Int(1))]);
        let copy = amanah::Version { entry_id: "0xe2".into(), seq: 1, version: 1, text_sha256: String::new(), track: pointer.into(), body };
        let none = |_: &str| -> Result<Option<Value>, String> { Ok(None) };
        let terms = crate::resolve::Terms { quote_hash: "", token: "0xtok", chain: 31337, contract: "0xaa", code_hash: "0xcc" };
        assert_eq!(frozen_material(std::slice::from_ref(&copy), "0xe2", &terms, &none), Err(galeed_cli::names::R_GUILD_COPY.to_string()), "行会轨抄本不是个人报价:接单具名拒");
        assert_eq!(frozen_material(std::slice::from_ref(&copy), "0xe9", &terms, &none), Ok(None), "账里没有的词照旧 no-quote");
    }

    #[test]
    fn the_accept_key_judges_the_frozen_keys_as_the_send_does() {
        let key = amanah::quote_key(1, "0xaa", Some("0xtok"));
        let raw = galeed::json::Value::Obj(vec![(key, galeed::json::Value::Str("0x01".into()))]);
        let typed: Vec<amanah::Quote> = Vec::new();
        assert_eq!(decide(&offer("0xtok"), Clock::default(), galeed_cli::names::MODE_MANUAL, 0, None, &typed, 1, "0xaa", "0xcc", "", None), Decision::NoQuote { token: "0xtok".into() }, "the typed reading is empty while the type did not read");
        let by_keys = decide(&offer("0xtok"), Clock::default(), galeed_cli::names::MODE_MANUAL, 0, None, &keys_of(&raw), 1, "0xaa", "0xcc", "", None);
        assert_eq!(by_keys, Decision::ByHand, "the keys quote the token");
        assert!(frozen_quotes_token(&galeed::json::Value::Null, &raw, 1, "0xaa", "0xcc", false, "0xtok"), "and the send judges it so");
        assert_eq!(Decision::Unread.says(), SAYS_UNREAD);
        assert!(!Decision::Unread.button_on());
    }

    #[test]
    fn a_token_with_no_quote_is_refused_before_anything_else() {
        let qs = vec![quote("150")];
        let got = decide(&offer("0xOTHER"), Clock::default(), galeed_cli::names::MODE_DESK, 0, None, &qs, 1, "0xaa", "0xcc", "", None);
        assert_eq!(got, Decision::NoQuote { token: "0xOTHER".into() });
        assert!(!got.button_on());
    }

    #[test]
    fn a_desk_left_to_accept_sends_only_for_the_quote_its_judge_published() {
        let qs = vec![quote("150")];
        let s = offer("0xtok");
        let at = |mode: &str, not_own: Option<&str>, open: u64| decide(&s, Clock::default(), mode, open, Some(2), &qs, 1, "0xaa", "0xcc", "", not_own);
        let desk = galeed_cli::names::MODE_DESK;
        assert_eq!(at(desk, None, 0), Decision::SendNow);
        use galeed_cli::v3::Locked;
        let form = Some("(bool autoAccept)");
        assert_eq!([Locked::Own, Locked::Apart, Locked::NoQuote, Locked::Unproven].map(|l| not_own(l, form)), [None, Some(SAYS_QUOTE_APART), Some(SAYS_QUOTE_UNPROVEN), Some(SAYS_QUOTE_UNPROVEN)]);
        assert_eq!((not_own(Locked::NoQuote, Some("")), not_own(Locked::NoQuote, None)), (None, Some(SAYS_QUOTE_UNPROVEN)), "a venue read to have no quote form, and one not read");
        let (manual, venue) = (galeed_cli::names::MODE_MANUAL, galeed_cli::names::MODE_VENUE);
        for open in [0, 2] {
            for mode in [desk, manual, venue] {
                let got = at(mode, Some(SAYS_QUOTE_APART), open);
                assert_eq!((got.clone(), got.says()), (Decision::QuoteApart, SAYS_QUOTE_APART), "{mode}: victim: a judge bound to terms he never offered");
                assert!(!got.button_on() && got.action() == ACTION_NONE, "{mode}: victim: a judge who takes a seat no road lets him rule on, and is counted as failing it");
            }
            let got = at(desk, Some(SAYS_QUOTE_UNPROVEN), open);
            assert_eq!((got.clone(), got.says()), (Decision::QuoteUnproven, SAYS_QUOTE_UNPROVEN));
            assert!(got.button_on() && got.action() == ACTION_BY_HAND, "not compared is not found to differ: taken by hand as before");
        }
        assert_eq!((at(manual, Some(SAYS_QUOTE_UNPROVEN), 0), at(venue, Some(SAYS_QUOTE_UNPROVEN), 0)), (Decision::ByHand, Decision::VenueSide));
    }

    #[test]
    fn a_quote_found_to_differ_closes_the_taking_and_the_ruling_alike_and_one_not_compared_closes_no_more_than_before() {
        use crate::resolve::{Accept, Hit, Key as Found, Quote, Resolved, SAYS_NO_SHARE, SAYS_QUOTE};
        let qs = vec![quote("150")];
        let s = offer("0xtok");
        for track in [galeed_cli::names::TRACK_PERSONAL, "galeed:guild:1:0x00000000000000000000000000000000000000b2"] {
            let hit = Some(Hit { key: Found::Text, entry_id: "0xe1".into(), version: 1, track: track.into() });
            for (form, hit, quote, stops) in [
                ("the quote he published", hit.clone(), Quote::Agrees, None),
                ("another quote", hit.clone(), Quote::Differs { want: "0x1".into(), got: "0x2".into() }, Some(SAYS_QUOTE)),
                ("no quote for the token", hit.clone(), Quote::NoShare, Some(SAYS_NO_SHARE)),
                ("no quote frozen", hit.clone(), Quote::NotFrozen, None),
                ("a version not in hand", None, Quote::NoShare, None),
                ("a covenant not read", hit, Quote::Unproven, None),
            ] {
                let r = Resolved { case_id: "0xc".into(), seat: 0, hit, guild_copy: false, not_offered: false, covenant: None, quote_type: None, extra_type: None, chain: Some(1), quote, accept: Accept::Agrees };
                assert_eq!((r.apart(), r.not_ready().filter(|w| [SAYS_QUOTE, SAYS_NO_SHARE].contains(w))), (stops.is_some(), stops), "{track} · {form}");
                for mode in [galeed_cli::names::MODE_MANUAL, galeed_cli::names::MODE_VENUE, galeed_cli::names::MODE_DESK] {
                    let ask = |quotes: &[amanah::Quote]| decide(&s, Clock::default(), mode, 0, None, quotes, 1, "0xaa", "0xcc", "", not_own(r.locked(), None));
                    let got = ask(&qs);
                    assert_eq!((got.action() == ACTION_NONE, got == Decision::QuoteApart), (r.apart(), r.apart()), "{track} · {form} · {mode}: {got:?}; victim: a judge who takes a seat he can then only leave, or who loses one that was only not compared");
                    assert_eq!(ask(&[]), Decision::NoQuote { token: "0xtok".into() }, "{track} · {form} · {mode}");
                }
            }
        }
    }

    #[test]
    fn the_three_modes_each_answer_their_own_way() {
        let qs = vec![quote("150")];
        let s = offer("0xtok");
        assert_eq!(decide(&s, Clock::default(), galeed_cli::names::MODE_MANUAL, 0, None, &qs, 1, "0xaa", "0xcc", "", None), Decision::ByHand);
        assert_eq!(decide(&s, Clock::default(), galeed_cli::names::MODE_VENUE, 0, None, &qs, 1, "0xaa", "0xcc", "", None), Decision::VenueSide);
        assert_eq!(decide(&s, Clock::default(), galeed_cli::names::MODE_DESK, 0, Some(2), &qs, 1, "0xaa", "0xcc", "", None), Decision::SendNow);
        assert_eq!(decide(&s, Clock::default(), galeed_cli::names::MODE_DESK, 2, Some(2), &qs, 1, "0xaa", "0xcc", "", None), Decision::CapReached { open: 2, cap: 2 });
        assert!(Decision::CapReached { open: 2, cap: 2 }.button_on());
        assert!(Decision::VenueSide.button_on() && Decision::VenueSide.action() == ACTION_BY_HAND, "victim: a judge whose covenant says the venue accepts, whose offer the venue left standing, and who found the key grey until it lapsed");
        assert_eq!(Decision::CapReached { open: 2, cap: 2 }.action(), ACTION_BY_HAND);
        assert_eq!(decide(&s, Clock::default(), galeed_cli::names::MODE_DESK, 99, None, &qs, 1, "0xaa", "0xcc", "", None), Decision::SendNow);
        let seated = Seat { accepted: 1, ..s };
        assert_eq!(decide(&seated, Clock::default(), galeed_cli::names::MODE_DESK, 0, None, &qs, 1, "0xaa", "0xcc", "", None), Decision::NotAnOffer);
    }

    #[test]
    fn an_offer_whose_time_is_past_or_would_be_on_landing_is_neither_sent_nor_offered_a_key() {
        let qs = vec![quote("150")];
        let s = Seat { window_end: 1_000, ..offer("0xtok") };
        let ask = |now: u64, block_secs: Option<u64>| decide(&s, Clock { now: crate::chaintime::ChainNow::at(now), block_secs }, galeed_cli::names::MODE_DESK, 0, None, &qs, 1, "0xaa", "0xcc", "", None);
        assert_eq!(ask(900, Some(12)), Decision::SendNow);
        assert_eq!(ask(1_001, Some(12)), Decision::Past, "victim: a judge told on unlocking that an offer they never touched is past its time");
        assert_eq!((ask(995, Some(12)), ask(995, None)), (Decision::LandsLate, Decision::SendNow));
        assert_eq!(ask(0, Some(12)), Decision::SendNow, "a clock not read is not past");
        for d in [Decision::Past, Decision::LandsLate] {
            assert!(!d.button_on() && d.action() == ACTION_NONE && crate::lang::Key::of_refusal(d.says()).is_some(), "{d:?}");
        }
    }

    #[test]
    fn a_window_of_zero_has_no_clock() {
        assert_eq!(countdown(0, crate::chaintime::ChainNow::at(100)), None, "场所不端出窗口的种类,窗口为零即无钟可数");
        assert_eq!(countdown(500, crate::chaintime::ChainNow::at(100)), Some(400));
        assert_eq!(countdown(100, crate::chaintime::ChainNow::at(500)), Some(0), "已过即零,不是一个负数");
    }

    #[test]
    fn an_items_cap_counts_its_own_cases_each_once_and_no_cap_is_never_reached() {
        let item = |contract: &str| crate::watch::Item { chain_id: 1, contract: contract.into(), ..Default::default() };
        let seat = |at: &str, case: &str, accepted: u64, state: usize| Seat { accepted, state_name: galeed_venue::seat::STATES[state].into(), at: at.into(), case_id: case.into(), ..Seat::default() };
        let seats = vec![seat("0xa", "0x1", 1, 0), seat("0xa", "0x1", 1, 1), seat("0xa", "0x2", 1, 1), seat("0xa", "0x3", 0, 0), seat("0xa", "0x4", 1, 2), seat("0xb", "0x1", 1, 0)];
        let items: Vec<_> = seats.iter().map(|s| item(&s.at)).collect();
        let new = |at: &str, case: &str| seat(at, case, 0, 0);
        assert_eq!(open_on_item(&seats, &items, &[], &item("0xA"), &new("0xa", "0x9")), 2, "taken and going on, two cases of three seats; victim: a judge with room left whose desk stops taking cases");
        assert_eq!(open_on_item(&seats, &items, &[], &item("0xa"), &new("0xa", "0x1")), 1, "a further claim of a case in hand asks for no place of its own");
        assert_eq!(open_on_item(&seats, &items, &[], &item("0xb"), &new("0xb", "0x9")), 1, "只数本项的");
        let unread = [(item("0xa"), "0xa".to_string(), "0x7".to_string()), (item("0xa"), "0xa".to_string(), "0x1".to_string()), (item("0xb"), "0xb".to_string(), "0x8".to_string())];
        assert_eq!(open_on_item(&seats, &items, &unread, &item("0xA"), &new("0xa", "0x9")), 3, "victim: a judge with all places taken, one of whose seats no node answered for, and whose desk takes a further case by itself");
        let qs = vec![quote("150")];
        let s = offer("0xtok");
        assert_eq!(decide(&s, Clock::default(), galeed_cli::names::MODE_DESK, 2, Some(2), &qs, 1, "0xaa", "0xcc", "", None), Decision::CapReached { open: 2, cap: 2 });
        assert_eq!(decide(&s, Clock::default(), galeed_cli::names::MODE_DESK, 1, Some(2), &qs, 1, "0xaa", "0xcc", "", None), Decision::SendNow, "B 未满照接");
        assert_eq!(decide(&s, Clock::default(), galeed_cli::names::MODE_DESK, 0, Some(0), &qs, 1, "0xaa", "0xcc", "", None), Decision::CapReached { open: 0, cap: 0 }, "写零即一件不接");
        assert_eq!(galeed_cli::v3::max_open(&galeed::json::Value::Obj(vec![])), None, "不写即无上限");
        let written = |v: galeed::json::Value| galeed::json::Value::Obj(vec![(galeed_cli::names::S_MAX_OPEN.to_string(), v)]);
        for odd in [galeed::json::Value::Str("3".into()), galeed::json::Value::Null, galeed::json::Value::Bool(true)] {
            assert_eq!(galeed_cli::v3::max_open(&written(odd.clone())), Some(0), "{odd:?} 读不出,不接");
            assert!(galeed_cli::v3::cap_unreadable(&written(odd)));
            assert!(galeed_cli::v3::cap_reached(0, Some(0)));
        }
        assert!(!galeed_cli::v3::cap_unreadable(&written(galeed::json::Value::Int(3))));
        assert_eq!(galeed_cli::v3::max_open(&written(galeed::json::Value::Int(3))), Some(3));
        assert!(!galeed_cli::v3::cap_reached(99, None));
    }
}
