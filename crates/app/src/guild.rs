use crate::lang::Key;
use galeed::json::Value;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Membership {
    pub pointer: String,
    pub my_version: u64,
    pub my_sha256: String,
    pub entry_id: String,
}

pub fn copy_body(pointer: &str, version: u64, text_md: String, venues: Vec<Value>, quotes: Option<Value>, chain: u64, head: u64) -> Value {
    use crate::amanah::member;
    let standards = crate::roster::standards_of(quotes.as_ref().unwrap_or(&Value::Null), &[]);
    let views = |it: &crate::amanah::Item| Value::Arr(it.views.iter().map(crate::amanah::view_value).collect());
    let declared: Vec<Value> = standards.iter().filter(|it| !it.views.is_empty()).map(|it| galeed_cli::cmd::obj(vec![(member::CHAIN_ID, Value::Int(it.chain_id)), (member::CODE_HASH, Value::Str(it.code_hash.to_ascii_lowercase())), (member::VIEWS, views(it))])).collect();
    let body = galeed_cli::v3::guild_track_body(pointer, version, text_md, venues, quotes, chain, head);
    if declared.is_empty() { body } else { galeed_cli::cmd::with(body, member::STANDARDS, Value::Arr(declared)) }
}

pub mod track {
    pub const KIND: &str = galeed_cli::names::T_KIND;
    pub const POINTER: &str = galeed_cli::names::T_POINTER;
}

pub fn memberships(following: &[crate::amanah::Version]) -> Vec<Membership> {
    let mut out: Vec<(u64, Membership)> = Vec::new();
    for v in following.iter().filter(|v| v.track != galeed_cli::names::TRACK_PERSONAL) {
        let row = Membership {
            pointer: v.track.clone(),
            my_version: v.version,
            my_sha256: v.text_sha256.clone(),
            entry_id: v.entry_id.clone(),
        };
        match out.iter_mut().find(|(_, m)| m.pointer == row.pointer) {
            Some((seq, m)) if *seq < v.seq => {
                *seq = v.seq;
                *m = row;
            }
            Some(_) => {}
            None => out.push((v.seq, row)),
        }
    }
    out.into_iter().map(|(_, m)| m).collect()
}


pub fn listed(judges: &[String], me: &str) -> bool {
    let want = me.trim().to_ascii_lowercase();
    judges.iter().any(|j| j.trim().to_ascii_lowercase() == want)
}


pub fn follow_due(mine: Option<&Membership>, roster_version: u64, roster_sha256: &str) -> bool {
    match mine {
        None => true,
        Some(m) => m.my_version != roster_version || !m.my_sha256.eq_ignore_ascii_case(roster_sha256),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FollowState {
    Unread(Option<String>),
    NotListed,
    Behind,
    Current,
    Minted,
}

impl FollowState {
    pub fn word(&self) -> &'static str {
        match self {
            FollowState::Unread(_) => FOLLOW_UNREAD,
            FollowState::NotListed => FOLLOW_NOT_LISTED,
            FollowState::Behind => FOLLOW_BEHIND,
            FollowState::Current => FOLLOW_CURRENT,
            FollowState::Minted => FOLLOW_MINTED,
        }
    }
}

pub const FOLLOW_UNREAD: &str = "unread";
pub const FOLLOW_NOT_LISTED: &str = "not-listed";
pub const FOLLOW_BEHIND: &str = "behind";
pub const FOLLOW_CURRENT: &str = "current";
pub const FOLLOW_MINTED: &str = "minted";

pub fn follow_state(read: Option<&Result<galeed_cli::v4::GuildRead, String>>, mine: Option<&Membership>, me: &str, proven: impl Fn(&str) -> bool) -> FollowState {
    match read {
        None => FollowState::Unread(None),
        Some(Err(why)) => FollowState::Unread(Some(why.clone())),
        Some(Ok(g)) if !listed(&g.judges, me) => FollowState::NotListed,
        Some(Ok(g)) if follow_due(mine, g.version, &g.sha256) => FollowState::Behind,
        Some(Ok(_)) if mine.is_some_and(|m| !proven(&m.entry_id)) => FollowState::Minted,
        Some(Ok(_)) => FollowState::Current,
    }
}


#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Income {
    pub pointer: String,
    pub tally: crate::gstats::Tally,
}

impl Income {
    pub fn cases(&self) -> usize {
        self.tally.cases.all
    }
    pub fn settled(&self) -> usize {
        self.tally.cases.ruled + self.tally.cases.ended
    }
    pub fn in_flight(&self) -> usize {
        self.tally.cases.in_flight + self.tally.cases.disputed
    }
}

pub fn income(facts: &[crate::gstats::Fact]) -> Vec<Income> {
    group(facts.iter().filter(|f| f.pointer != galeed_cli::names::TRACK_PERSONAL && !f.pointer.is_empty()))
}


fn group<'a>(facts: impl Iterator<Item = &'a crate::gstats::Fact>) -> Vec<Income> {
    let mut pointers: Vec<String> = Vec::new();
    let facts: Vec<&crate::gstats::Fact> = facts.collect();
    for f in &facts {
        if !pointers.contains(&f.pointer) {
            pointers.push(f.pointer.clone());
        }
    }
    pointers.into_iter().map(|p| Income { tally: crate::gstats::tally(facts.iter().copied().filter(|f| f.pointer == p)), pointer: p }).collect()
}


pub const TABS: [Key; 4] = [Key::GuildTabTerms, Key::GuildTabFees, Key::GuildTabIncome, Key::IdSeatVerifier];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_copy_of_a_guilds_covenant_says_what_the_app_ships_of_each_venue_and_changes_nothing_else_that_is_read_of_it() {
        use crate::amanah::{self, member};
        let (eravon, miknah, other) = ("0x231091139f91a9d0914d6e477cb7b93aaac3dc3bbffd0cf452fe6f1fd0cf5519", "0xda5d2dea137975e82a70010ac0f469e3ab7d075e7f9e06d6c8ed26c9e8b59281", format!("0x{}", "ab".repeat(32)));
        let (token, pinned) = ("0x00000000000000000000000000000000000000e1", "0x00000000000000000000000000000000000000c1");
        let quotes = Value::Obj([amanah::quote_key(1, eravon, Some(token)), amanah::quote_key(1, eravon, None), amanah::quote_key(1, miknah, Some(token)), amanah::quote_key(10, eravon, Some(token)), amanah::quote_key(1, &other, None), amanah::quote_key(1, pinned, None)].into_iter().map(|k| (k, Value::Str("0x01".into()))).collect());
        let (pointer, text) = ("galeed:guild:1:0x00000000000000000000000000000000000000aa", "行会判法。\n  第二行 \n");
        let made = |quotes: Option<Value>| (copy_body(pointer, 3, text.into(), Vec::new(), quotes.clone(), 1, 9), galeed_cli::v3::guild_track_body(pointer, 3, text.into(), Vec::new(), quotes, 1, 9));
        let (new, old) = made(Some(quotes));
        assert_eq!(new.get(member::TEXT_MD).and_then(Value::as_str), Some(text), "victim: a member whose copy no longer matches the guild's text");
        let Value::Obj(mut rest) = new.clone() else { panic!("an object") };
        rest.retain(|(k, _)| k != member::STANDARDS);
        assert_eq!(Value::Obj(rest), old, "one member more, and the rest as it was");
        let of = |chain: u64, code: &str| crate::resolve::views_of(&new, chain, "", code, true).into_iter().map(|v| (v.function, v.decl.is_some())).collect::<Vec<_>>();
        let shipped = |code: &str| amanah::kinds::by_code(code).expect("shipped").views().into_iter().map(|v| (v.function, true)).collect::<Vec<_>>();
        assert_eq!((of(1, eravon), of(10, eravon), of(1, miknah)), (shipped(eravon), shipped(eravon), shipped(miknah)), "victim: a judge a guild drew, who reads none of what the venue answers");
        assert_eq!(new.get(member::STANDARDS).and_then(Value::as_arr).map(Vec::len), Some(3), "one item for each venue on each chain, and none for a contract the app knows nothing of: {new:?}");
        let track = [pointer];
        for t in track {
            assert_eq!(galeed_cli::v3::declared_by([(&new, t)]), galeed_cli::v3::declared_by([(&old, t)]), "victim: a judge whose desk takes cases at a venue the guild did not quote");
            assert_eq!(crate::watch::from_quote_keys(&new, t), crate::watch::from_quote_keys(&old, t));
        }
        let window = |b: &Value| [1u64, 10].map(|c| {
            let mut m = galeed_cli::basisgen::SeatMaterial::default();
            m.declare(b);
            m.window(c, None, 5)
        });
        assert_eq!(window(&new), window(&old), "the same contracts are read for the seat");
        for code in [eravon, miknah, other.as_str()] {
            let read = |b: &Value| (crate::resolve::mode_of(b, 1, "", code, true), crate::resolve::cap_of(b, 1, "", code, true), crate::resolve::quote_keys_of(b, 1, code, true), amanah::declared_submitters(b, 1, "", code, true));
            assert_eq!(read(&new), read(&old), "how a seat is taken and which quote it rests on are the guild's quote's to say");
        }
        for quotes in [None, Some(Value::Obj(Vec::new()))] {
            let (new, old) = made(quotes);
            assert_eq!(new, old, "a guild that quotes no venue: the copy as it was");
        }
    }

    fn version(track: &str, version: u64, sha: &str, seq: u64) -> crate::amanah::Version {
        let body = Value::Obj(vec![(
            crate::amanah::member::TRACK.to_string(),
            Value::Obj(vec![(track::KIND.to_string(), Value::Str(galeed_cli::names::TRACK_GUILD.into())), (track::POINTER.to_string(), Value::Str(track.into()))]),
        )]);
        crate::amanah::Version { entry_id: format!("0xe{seq}"), seq, version, text_sha256: sha.to_string(), track: track.to_string(), body }
    }

    #[test]
    fn my_guilds_are_the_guild_tracks_and_never_the_personal_one() {
        let personal = crate::amanah::Version { track: galeed_cli::names::TRACK_PERSONAL.into(), ..crate::amanah::Version { entry_id: "0x1".into(), seq: 0, version: 1, text_sha256: "0xt".into(), track: String::new(), body: Value::Null } };
        let all = vec![personal, version("galeed:guild:1:0xaa", 3, "0xs", 2)];
        let rows = memberships(&all);
        assert_eq!(rows.len(), 1, "**个人轨永不当成一个会**");
        assert_eq!(rows[0].pointer, "galeed:guild:1:0xaa");
        assert_eq!(rows[0].my_version, 3);
    }

    #[test]
    fn a_judge_who_is_not_on_the_roster_cannot_join() {
        let judges = vec!["0x00000000000000000000000000000000000000AA".to_string()];
        assert!(listed(&judges, "0x00000000000000000000000000000000000000aa"), "大小写不计");
        assert!(!listed(&judges, "0x00000000000000000000000000000000000000bb"), "**不在名录即拒**");
        assert!(!listed(&[], "0x00000000000000000000000000000000000000aa"));
    }

    #[test]
    fn the_follow_round_runs_when_either_the_version_or_the_text_moved() {
        let mine = Membership { pointer: "galeed:guild:1:0xaa".into(), my_version: 3, my_sha256: "0xs".into(), entry_id: "0xe".into() };
        assert!(!follow_due(Some(&mine), 3, "0xS"), "同版同文即零动作(摘要大小写不计)");
        assert!(follow_due(Some(&mine), 4, "0xs"), "版本动了即跑");
        assert!(follow_due(Some(&mine), 3, "0xother"), "版本没动而正文摘要动了,照样跑");
        assert!(follow_due(None, 1, "0xs"), "还没入会那一形即跑");
    }

    #[test]
    fn the_income_rows_count_only_the_cases_that_came_through_that_guild() {
        let fees = |s, l| Some(crate::gstats::Fees { standby: Some(s), litigation: Some(l), unread: false, sourcing: None });
        let fact = |state: &str, pointer: &str, f| crate::gstats::Fact { case_id: state.into(), state_name: state.into(), token: "0xtok".into(), pointer: pointer.into(), amount: crate::money::Raw::units(5_000), fees: f, ..crate::gstats::Fact::default() };
        let g = "galeed:guild:1:0xaa";
        let facts = vec![fact(galeed_venue::seat::STATES[0], g, None), fact(galeed_venue::seat::STATES[2], g, fees(100, 900)), fact(galeed_venue::seat::STATES[0], galeed_cli::names::TRACK_PERSONAL, None)];
        let rows = income(&facts);
        assert_eq!(rows.len(), 1, "**个人轨那一案不进行会那一行**");
        assert_eq!((rows[0].cases(), rows[0].settled(), rows[0].in_flight()), (2, 1, 1));
        assert_eq!(rows[0].tally.money, vec![(0, "0xtok".to_string(), 100, 900)], "钱只算已裁决那一席的两费,标的一分不算");
    }
}
