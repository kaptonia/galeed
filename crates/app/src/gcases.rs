use crate::quality::Profile;
use crate::watch::{Item, Seat};
use galeed::json::Value;
use galeed_cli::names as n;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Track {
    Guild,
    OtherGuild,
    Personal,
    Unknown,
}

#[derive(Clone, Debug, Default)]
pub struct Desk {
    pub tab: Option<usize>,
    pub member: Option<String>,
    pub committed: Option<Committed>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Offers,
    InFlight,
    Disputed,
    Ended,
}

pub const TABS: [Tab; 4] = [Tab::Offers, Tab::InFlight, Tab::Disputed, Tab::Ended];

pub fn first_tab(counts: &[usize; 4]) -> usize {
    let [offers, in_flight, disputed, _] = *counts;
    usize::from(in_flight + disputed > 0 || offers == 0)
}

pub fn tab_at(stage: crate::stage::Stage) -> Tab {
    match stage.shelf() {
        crate::stage::Shelf::Offers => Tab::Offers,
        crate::stage::Shelf::Ended => Tab::Ended,
        crate::stage::Shelf::InHand if stage.disputed() => Tab::Disputed,
        crate::stage::Shelf::InHand => Tab::InFlight,
    }
}

pub fn tab_of(state_name: &str) -> Tab {
    let s = galeed_venue::seat::STATES;
    if state_name == s[0] {
        Tab::InFlight
    } else if state_name == s[1] {
        Tab::Disputed
    } else {
        Tab::Ended
    }
}

#[derive(Clone, Debug)]
pub struct Row {
    pub member: String,
    pub item: Item,
    pub seat: Seat,
    pub start: Option<u64>,
    pub track: Track,
}

impl Row {
    pub fn venue(&self) -> String {
        self.seat.venue_at(&self.item).to_ascii_lowercase()
    }
    pub fn key(&self) -> String {
        on_chain(&key(&self.venue(), &self.seat.case_id, self.seat.seat), self.item.chain_id)
    }
    pub fn is(&self, asked: &str) -> bool {
        self.key() == asked || key(&self.venue(), &self.seat.case_id, self.seat.seat) == asked
    }
}

pub fn key(venue: &str, case_id: &str, seat: u64) -> String {
    format!("{}~{}~{seat}", venue.to_ascii_lowercase(), case_id.to_ascii_lowercase())
}

pub fn on_chain(key: &str, chain: u64) -> String {
    format!("{key}~{chain}")
}

pub fn track_of(word: &str, versions: &[galeed_cli::v3::Version], held: Option<&[String]>) -> Track {
    match galeed_cli::v3::resolve(word, versions, &std::collections::BTreeSet::new()).track() {
        Some(t) if t == n::TRACK_PERSONAL => Track::Personal,
        Some(t) => match held {
            Some(h) if h.iter().any(|x| x.eq_ignore_ascii_case(&t)) => Track::Guild,
            Some(_) => Track::OtherGuild,
            None => Track::Unknown,
        },
        None => Track::Unknown,
    }
}

pub fn rows(profiles: &[Profile]) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    for p in profiles {
        let versions = p.case.ledger.as_ref().map(|(entries, _)| galeed_cli::v7::versions_of(entries)).unwrap_or_default();
        for (i, (item, seat)) in p.seats.iter().enumerate() {
            out.push(Row { member: p.listed.to_ascii_lowercase(), item: item.clone(), seat: seat.clone(), start: p.starts.get(i).copied().flatten(), track: track_of(&seat.amanah_hash, &versions, p.held.as_deref()) });
        }
    }
    out.sort_by_key(|r| std::cmp::Reverse(r.seat.block.unwrap_or(0)));
    out
}

pub fn complaints_on<'a>(book: &'a [crate::complaints::Complaint], case_id: &str) -> Vec<&'a crate::complaints::Complaint> {
    book.iter().filter(|c| !c.case.is_empty() && c.case.eq_ignore_ascii_case(case_id)).collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Judgment {
    pub entry_id: String,
    pub seq: u64,
    pub case_id: String,
    pub seat: Option<u64>,
    pub contract: String,
    pub rung: Option<u64>,
    pub verdict_md: String,
}

fn str_at<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn int_at(v: &Value, k: &str) -> Option<u64> {
    match v.get(k) {
        Some(Value::Int(x)) => Some(*x),
        _ => None,
    }
}

pub fn judgments_of(entries: &[(String, Value)]) -> Vec<Judgment> {
    let mut out: Vec<Judgment> = entries
        .iter()
        .filter(|(_, v)| str_at(v, galeed::envelope::KEY_ENTRY_TYPE) == Some(galeed::body::JUDGMENT))
        .map(|(id, v)| {
            let body = v.get(galeed::envelope::KEYS[5]).cloned().unwrap_or(Value::Null);
            let subject = body.get(n::B_SUBJECT_REF).cloned().unwrap_or(Value::Null);
            Judgment {
                entry_id: id.clone(),
                seq: int_at(v, galeed::envelope::KEY_SEQ).unwrap_or(0),
                case_id: str_at(&subject, n::B_ID).unwrap_or_default().to_ascii_lowercase(),
                seat: int_at(&subject, n::B_SEAT),
                contract: str_at(&subject, n::B_CONTRACT).unwrap_or_default().to_ascii_lowercase(),
                rung: body.get(n::B_DECISION).and_then(|d| int_at(d, n::B_RUNG)),
                verdict_md: str_at(&body, n::B_VERDICT_MD).unwrap_or_default().to_string(),
            }
        })
        .collect();
    out.sort_by_key(|j| std::cmp::Reverse(j.seq));
    out
}

pub fn judgment_for<'a>(judgments: &'a [Judgment], case_id: &str, seat: u64) -> Option<&'a Judgment> {
    judgments.iter().find(|j| j.case_id.eq_ignore_ascii_case(case_id) && j.seat == Some(seat)).or_else(|| judgments.iter().find(|j| j.case_id.eq_ignore_ascii_case(case_id) && j.seat.is_none()))
}

pub fn versions_of_ledger(bytes: &[Vec<u8>]) -> Vec<crate::amanah::Version> {
    let ids: Vec<(String, &[u8])> = bytes.iter().filter_map(|b| galeed::envelope::accept(b).ok().map(|e| (galeed::hexform::encode(&e.entry_id), b.as_slice()))).collect();
    let mut out = crate::amanah::versions_in(ids.iter().map(|(id, b)| (id.as_str(), *b)));
    out.sort_by_key(|v| v.seq);
    out
}

pub fn entries_of(bytes: &[Vec<u8>]) -> Vec<(String, Value)> {
    let mut out: Vec<(String, Value)> = bytes.iter().filter_map(|b| galeed::envelope::accept(b).ok()).map(|e| (galeed::hexform::encode(&e.entry_id), e.value.clone())).collect();
    out.sort_by_key(|(_, v)| int_at(v, galeed::envelope::KEY_SEQ).unwrap_or(u64::MAX));
    out
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Committed {
    pub key: String,
    pub by: Option<Vec<(String, usize)>>,
    pub says: Option<String>,
}

pub fn committed_on(net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, chain: u64, venue: &str, case_id: &str) -> Result<Vec<(String, usize)>, String> {
    let case = case_id.to_ascii_lowercase();
    let q = galeed_venue::read::LogQuery { contract: venue, signature: galeed_venue::abi::COMMITTED, first: Some(&case), from_block: 0, to_block: None, ..galeed_venue::read::LogQuery::default() };
    let logs = galeed_venue::read::events(&net.wire, eps, chain, &q).map_err(|e| crate::publish::says_of(&e.face()))?;
    if logs.value.not_ours > 0 {
        return Err(crate::quality::UNREAD.to_string());
    }
    let mut by: Vec<(String, usize)> = Vec::new();
    for (_, who, _, _) in logs.value.ours.iter().filter_map(galeed_venue::read::committed_row) {
        match by.iter_mut().find(|(w, _)| *w == who) {
            Some(x) => x.1 += 1,
            None => by.push((who, 1)),
        }
    }
    Ok(by)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pool_copy_is_this_guilds_when_the_pool_holds_its_pointer() {
        let word = "0x".to_string() + &"ab".repeat(32);
        let copy = |track: &str| galeed_cli::v3::Version { entry_id: "0x01".into(), text_sha256: word.clone(), version: galeed::json::Value::Int(1), track: track.into(), quotes: galeed::json::Value::Null, standards: Vec::new() };
        let before = "galeed:guild:1:0x00000000000000000000000000000000000000a1";
        let versions = vec![copy(before)];
        assert_eq!(track_of(&word, &versions, Some(&[before.to_string()])), Track::Guild, "交接前那一份,池持有即本会");
        assert_eq!(track_of(&word, &versions, Some(&[])), Track::OtherGuild);
        assert_eq!(track_of(&word, &versions, None), Track::Unknown, "池没读成不猜");
        assert_eq!((track_of("0x01", &versions, Some(&[before.to_string()])), track_of("0x01", &versions, Some(&[])), track_of("0x02", &versions, Some(&[]))), (Track::Guild, Track::OtherGuild, Track::Unknown), "a seat named by the copy's own entry id is that guild's too");
    }

    #[test]
    fn each_state_lands_in_one_tab() {
        let s = galeed_venue::seat::STATES;
        assert_eq!(tab_of(s[0]), Tab::InFlight);
        assert_eq!(tab_of(s[1]), Tab::Disputed);
        for x in &s[2..] {
            assert_eq!(tab_of(x), Tab::Ended, "{x}");
        }
        assert_eq!(tab_of("unknown-state"), Tab::Ended, "集外状态名不当进行中");
    }

    #[test]
    fn a_seat_nobody_took_is_an_offer_and_the_page_opens_on_what_there_is() {
        use crate::stage::Stage;
        let of = |s: Stage| tab_at(s);
        assert_eq!([Stage::Offer, Stage::InHand, Stage::InHandPast, Stage::Disputed, Stage::DisputedPast, Stage::OfferPast, Stage::Ended].map(of), [Tab::Offers, Tab::InFlight, Tab::InFlight, Tab::Disputed, Tab::Disputed, Tab::Ended, Tab::Ended], "victim: a guild told two cases are in progress when no member took either");
        assert_eq!(TABS[first_tab(&[2, 0, 0, 5])], Tab::Offers, "only offers: they are what is shown");
        assert_eq!(TABS[first_tab(&[2, 1, 0, 0])], Tab::InFlight);
        assert_eq!(TABS[first_tab(&[2, 0, 1, 0])], Tab::InFlight);
        assert_eq!(TABS[first_tab(&[0, 0, 0, 0])], Tab::InFlight);
    }

    #[test]
    fn a_judgment_is_matched_by_case_and_seat() {
        let j = |seat: Option<u64>, rung: u64, seq: u64| Judgment { entry_id: format!("0x{seq}"), seq, case_id: "0xc".into(), seat, contract: String::new(), rung: Some(rung), verdict_md: String::new() };
        let all = vec![j(Some(2), 1, 3), j(None, 4, 2), j(Some(1), 0, 1)];
        assert_eq!(judgment_for(&all, "0xC", 1).and_then(|x| x.rung), Some(0));
        assert_eq!(judgment_for(&all, "0xc", 2).and_then(|x| x.rung), Some(1));
        assert_eq!(judgment_for(&all, "0xc", 9).and_then(|x| x.rung), Some(4), "不点名席位的那一份只在没有点名的时候用");
        assert!(judgment_for(&all, "0xd", 1).is_none());
    }
}
