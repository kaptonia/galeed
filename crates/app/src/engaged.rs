use crate::align::Thing;
use crate::lang::{fill1, fill2, t, Key};
use crate::panel::{self, Target};
use crate::state::Shell;
use galeed::json::Value;
use galeed_cli::names as n;
use galeed_cli::v4;
use galeed_roster as ro;
use galeed_venue::read::PanelRecord;
use std::path::Path;

const DAY: u64 = 86_400;
pub const SOON: u64 = 30 * DAY;
pub const SHORT: u64 = 60 * DAY;
pub const PREFIX: &str = "engaged:";
const AGAIN_AFTER: u64 = crate::duty::REFRESH_EVERY;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Off {
    Covenant,
    Roster { added: Vec<String>, gone: Vec<String> },
    Key(Vec<String>),
    Differs,
    Over,
    Soon,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub target: String,
    pub chain: u64,
    pub expires: u64,
    pub off: Vec<Off>,
    pub unread: Option<String>,
    word: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    moves: String,
    docs: String,
    at: u64,
    pub seen: Vec<Seen>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Current {
    pub word: [u8; 32],
    pub listed: Vec<Vec<String>>,
    pub ready: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Newest {
    pub arrays: Option<(Vec<String>, Vec<[u8; 32]>)>,
    pub hash: Option<[u8; 32]>,
    pub expires: u64,
    pub began: Option<u64>,
}

pub fn compare(l: &Newest, now: &Current, at: u64) -> Vec<Off> {
    if l.expires <= at {
        return vec![Off::Over];
    }
    let mut off = Vec::new();
    match &l.arrays {
        Some((members, words)) => {
            if words.iter().any(|w| *w != now.word) {
                off.push(Off::Covenant);
            }
            let holds = |keys: &[String], a: &str| keys.iter().any(|k| k.eq_ignore_ascii_case(a));
            let finals = |a: &str| now.listed.iter().any(|keys| keys.first().is_some_and(|k| k.eq_ignore_ascii_case(a)));
            let moved: Vec<String> = members.iter().filter(|m| !finals(m) && now.listed.iter().any(|keys| holds(keys, m))).cloned().collect();
            let gone: Vec<String> = members.iter().filter(|m| !now.listed.iter().any(|keys| holds(keys, m))).cloned().collect();
            let added: Vec<String> = now.ready.iter().flatten().filter(|r| !now.listed.iter().filter(|keys| holds(keys, r)).any(|keys| members.iter().any(|m| holds(keys, m)))).cloned().collect();
            if !(added.is_empty() && gone.is_empty()) {
                off.push(Off::Roster { added, gone });
            }
            if !moved.is_empty() {
                off.push(Off::Key(moved));
            }
        }
        None => {
            let bytes = |a: &String| galeed::hexform::decode(&a.to_ascii_lowercase()).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok());
            if let (Some(ready), Some(hash)) = (now.ready.as_ref().and_then(|r| r.iter().map(bytes).collect::<Option<Vec<_>>>()).filter(|r| !r.is_empty()), l.hash) {
                if galeed_venue::abi::panel_hash(&ready, &vec![now.word; ready.len()]) != hash {
                    off.push(Off::Differs);
                }
            }
        }
    }
    if near(l.expires, l.began, at) {
        off.push(Off::Soon);
    }
    off
}

fn near(expires: u64, began: Option<u64>, at: u64) -> bool {
    let whole = began.map_or(SHORT, |b| expires.saturating_sub(b));
    expires.saturating_sub(at) <= if whole < SHORT { whole / 2 } else { SOON }
}

impl Off {
    fn mark(&self, word: &str, expires: u64) -> String {
        let all = |v: &[String]| v.iter().map(|a| a.to_ascii_lowercase()).collect::<Vec<_>>().join("+");
        match self {
            Off::Covenant => format!("covenant.{word}"),
            Off::Roster { added, gone } => format!("roster.{}.{}", all(added), all(gone)),
            Off::Key(who) => format!("key.{}", all(who)),
            Off::Differs => format!("differs.{word}"),
            Off::Over => format!("over.{expires}"),
            Off::Soon => format!("soon.{expires}"),
        }
    }
}

impl Seen {
    pub fn key(&self) -> String {
        let marks = self.off.iter().map(|o| o.mark(&self.word, self.expires)).collect::<Vec<_>>().join("|");
        let short: String = galeed::hexform::encode(&galeed::cryptox::sha256(marks.as_bytes())).chars().skip(2).take(16).collect();
        format!("{PREFIX}{}:{short}:{}", self.chain, self.target)
    }

    pub fn dated(&self) -> bool {
        self.off.iter().any(|o| matches!(o, Off::Over | Off::Soon))
    }

    pub fn place(&self, s: &Shell, me: &str) -> String {
        let labels = crate::roster::labels(&s.data, me).unwrap_or_default();
        let (at, standard) = self.target.split_once(crate::amanah::KEY_SEP).map_or((self.target.as_str(), None), |(at, h)| (at, Some(h)));
        let named = standard.and_then(|h| crate::venues::named(&labels, self.chain, h)).unwrap_or_else(|| crate::venues::name_of(&labels, self.chain, at));
        format!("{named} \u{b7} {}", crate::own::chain_word(&s.data, me, self.chain))
    }

    pub fn said(&self, s: &Shell) -> Vec<String> {
        let labels = s.account().and_then(|a| crate::roster::labels(&s.data, &a).ok()).unwrap_or_default();
        let names = |v: &[String]| v.iter().map(|a| labels.iter().find(|(k, _)| k.eq_ignore_ascii_case(a)).map_or_else(|| crate::deskcore::rail::short(a), |(_, l)| l.clone())).collect::<Vec<_>>().join(t(Key::ListJoin));
        let owed = s.account().map(|a| crate::owed::Held::now(&mut s.owed.borrow_mut(), &s.data, &a, crate::deskcore::now())).unwrap_or_default();
        let absent = |thing: Thing| owed.iter().any(|r| r.chain == self.chain && r.thing == thing.word()).then(|| fill1(Key::EngagedNotThere, t(thing.label())));
        self.off
            .iter()
            .map(|o| (o, match o {
                Off::Covenant => absent(Thing::Covenant),
                Off::Roster { .. } => absent(Thing::Roster),
                _ => None,
            }))
            .map(|(o, first)| first.unwrap_or_else(|| match o {
                Off::Covenant => t(Key::EngagedOldCovenant).to_string(),
                Off::Roster { added, gone } if gone.is_empty() => fill1(Key::EngagedAdded, &names(added)),
                Off::Roster { added, gone } if added.is_empty() => fill1(Key::EngagedGone, &names(gone)),
                Off::Roster { added, gone } => fill2(Key::EngagedAddedGone, &names(added), &names(gone)),
                Off::Key(who) => fill1(Key::EngagedKeyMoved, &names(who)),
                Off::Differs => t(Key::EngagedDiffers).to_string(),
                Off::Over => t(Key::EngagedOver).to_string(),
                Off::Soon => fill1(Key::EngagedSoon, &s.time_text(self.expires)),
            }))
            .collect()
    }
}

impl Kept {
    pub fn again(&mut self) {
        self.moves.clear();
    }
}

pub fn target_in(key: &str) -> Option<&str> {
    key.strip_prefix(PREFIX)?.splitn(3, ':').nth(2)
}

pub fn of_target<'a>(kept: &'a Kept, target: &str) -> Vec<&'a Seen> {
    kept.seen.iter().filter(|x| x.target.eq_ignore_ascii_case(target)).collect()
}

struct Asked {
    guild: String,
    first: u64,
    rows: Vec<Value>,
    record: Vec<Value>,
    targets: Vec<Target>,
    now: Current,
    at: u64,
}

fn listed_of(rows: &[ro::Row]) -> Vec<Vec<String>> {
    rows.iter().map(|r| std::iter::once(&r.walk.final_addr).chain(&r.walk.trail).chain(&r.keys).chain([&r.listed]).map(|a| a.to_ascii_lowercase()).collect()).collect()
}

fn look(data: &Path, acct: &str, chain: u64, w: &crate::publish::Wire, a: &Asked) -> Result<Vec<Seen>, String> {
    let said = |face: Value| galeed_cli::codes::said_by(&face).unwrap_or_else(|| n::R_READ.to_string());
    let (net, eps) = crate::publish::Line::Wire(w).open(chain)?;
    let mut out = Vec::new();
    let mut root: Option<String> = None;
    for target in &a.targets {
        let local = || a.rows.iter().chain(&a.record).filter_map(panel::row_arrays);
        let newest = match target.standard.as_deref() {
            Some(h) => {
                let Some(terms) = panel::hex32(h) else { continue };
                if !v4::code_at(&net, &eps, chain, &target.at).map_err(said)? {
                    continue;
                }
                let root = match &root {
                    Some(r) => r.clone(),
                    None => root.insert(v4::chain_record_keys(&net, &eps, chain, &a.guild).map_err(said)?.into_iter().next().unwrap_or_else(|| a.guild.clone())).clone(),
                };
                let Some(rec) = v4::newest_on_book(&net, &eps, chain, &target.at, &root, &terms, a.at).map_err(said)? else { continue };
                let hexes = |m: &[[u8; 20]]| m.iter().map(|x| galeed::hexform::encode(x)).collect::<Vec<_>>();
                let (arrays, hash) = match &rec {
                    PanelRecord::Members { members, word, .. } => (Some((hexes(members), vec![*word])), None),
                    PanelRecord::Hash { panel_hash, .. } => (local().find(|(m, w)| galeed_venue::abi::panel_hash(m, w) == *panel_hash).map(|(m, w)| (hexes(&m), w)), Some(*panel_hash)),
                };
                let began = (rec.expires().saturating_sub(a.at) <= SOON).then(|| crate::blocktime::settle_wire(data, acct, w, &[rec.recorded()]).of(chain, rec.recorded()).map(|m| m.secs)).flatten();
                Newest { arrays, hash, expires: rec.expires(), began }
            }
            None => {
                let row = panel::engage_rows(&a.rows).filter(|r| Target::of_row(r) == *target && v4::row_chain(r, a.first) == chain && v4::landed_row(r)).last();
                let Some(row) = row else { continue };
                let Some(expires) = row.get(n::R_EXPIRES).and_then(Value::as_int) else { continue };
                let began = panel::row_block(row).filter(|_| expires.saturating_sub(a.at) <= SOON).and_then(|b| crate::blocktime::settle_wire(data, acct, w, &[b]).of(chain, b).map(|m| m.secs));
                Newest { arrays: panel::row_arrays(row).map(|(m, w)| (m.iter().map(|x| galeed::hexform::encode(x)).collect(), w)), hash: None, expires, began }
            }
        };
        out.push(Seen { target: target.key(), chain, expires: newest.expires, off: compare(&newest, &a.now, a.at), unread: None, word: galeed::hexform::encode(&a.now.word) });
    }
    Ok(out)
}

pub fn check(data: &Path, guild: &str, w: &crate::publish::Wire, logs: &ro::Logs, at: u64) -> Result<Vec<Seen>, String> {
    let rows = panel::engagements(data, guild)?;
    let targets: Vec<Target> = panel::engaged_targets(&rows).into_iter().map(|(t, _)| t).collect();
    if targets.is_empty() {
        return Ok(Vec::new());
    }
    let on = crate::roster::on_chain(data, guild, None)?;
    let g = ro::guild_of(logs, w.chain_id, &on).map_err(|e| crate::lang::with_detail(n::R_ROSTER_UNREAD, e.name()))?;
    let word = g.current_covenant().and_then(|c| panel::hex32(&c.sha256)).ok_or_else(|| n::R_NO_COVENANT.to_string())?;
    let ready = panel::pool_judged(data, guild, &crate::publish::Line::Wire(w), w.chain_id, &w.registry, logs).ok().filter(|s| !s.rows.iter().any(|r| r.why == Some(n::EXCLUDE_UNDECIDED))).map(|s| s.members.iter().map(|m| galeed::hexform::encode(m)).collect());
    let asked = Asked { guild: on.clone(), first: panel::first_of(data, guild, w.chain_id), record: panel::record_rows(data, logs, &on), rows, targets, now: Current { word, listed: listed_of(&g.judges), ready }, at };
    let lines = panel::guild_chains(data, guild, w.chain_id).into_iter().map(|c| (c, if c == w.chain_id { Some(w.clone()) } else { crate::endpoints::chain_line(data, guild, c) })).collect();
    let (d, acct, names) = (data.to_path_buf(), guild.to_string(), asked.targets.iter().map(Target::key).collect::<Vec<_>>());
    let got = crate::endpoints::together(lines, move |chain, line: Option<crate::publish::Wire>| look(&d, &acct, chain, &line.ok_or_else(|| crate::align::R_NO_NODE.to_string())?, &asked));
    let mut out = Vec::new();
    for (chain, one) in got {
        match one {
            crate::endpoints::Got::Read(v) => out.extend(v),
            other => {
                let why = crate::endpoints::said_of(&other).unwrap_or_default();
                out.extend(names.iter().map(|k| Seen { target: k.clone(), chain, expires: 0, off: Vec::new(), unread: Some(why.clone()), word: String::new() }));
            }
        }
    }
    Ok(out)
}

fn hashed(of: &str) -> String {
    galeed::hexform::encode(&galeed::cryptox::sha256(of.as_bytes()))
}

fn documents(data: &Path, guild: &str, first: u64, logs: &ro::Logs) -> Result<String, String> {
    let on = crate::roster::on_chain(data, guild, None)?;
    let g = ro::guild_of(logs, first, &on).map_err(|e| crate::lang::with_detail(n::R_ROSTER_UNREAD, e.name()))?;
    Ok(hashed(&format!("{on}|{}|{:?}", g.current_covenant().map(|c| c.sha256.clone()).unwrap_or_default(), listed_of(&g.judges))))
}

fn moves(s: &Shell, guild: &str, logs: &ro::Logs, at: u64) -> Option<String> {
    let rows = panel::engagements(&s.data, guild).ok().filter(|r| !r.is_empty())?;
    let who: Vec<ro::Identity> = s.roster.draft.iter().flat_map(|d| &d.judges).map(|j| ro::resolve_identity(logs, &crate::roster::written_address(&j.addr))).collect();
    let chains = panel::guild_chains(&s.data, guild, s.first_chain());
    Some(hashed(&format!("{who:?}|{chains:?}|{}|{}", at / DAY, galeed::json::canonical_text(&Value::Arr(rows)))))
}

pub fn ask(s: &mut Shell, logs: &ro::Logs, whole: bool) {
    let at = Some(s.duty_extra.last).filter(|x| *x != 0).unwrap_or_else(crate::deskcore::now);
    if s.seat != crate::state::SEATS[1] || s.reading_now(READ) {
        return;
    }
    let (Some(guild), Some(draft)) = (s.account(), s.roster.draft.clone()) else { return };
    let Some(moves) = moves(s, &guild, logs, at) else {
        s.engaged = Kept::default();
        return;
    };
    let docs = whole.then(|| documents(&s.data, &guild, s.first_chain(), logs).ok()).flatten();
    let same = s.engaged.moves == moves && docs.as_ref().is_none_or(|d| *d == s.engaged.docs);
    let read = s.engaged.seen.iter().all(|x| x.unread.is_none());
    if same && (read || at.saturating_sub(s.engaged.at) < AGAIN_AFTER) {
        return;
    }
    let (data, w, held) = (s.data.clone(), s.line_first(), docs.is_some().then(|| logs.clone()));
    crate::desk_action::read(s, None, false, READ, move || {
        let got = match held {
            Some(logs) => Ok(logs),
            None => panel::pool_logs(&data, &guild, None, &crate::publish::Line::Wire(&w), w.chain_id, &w.registry, &draft.judges),
        }
        .and_then(|logs| Ok((documents(&data, &guild, w.chain_id, &logs)?, check(&data, &guild, &w, &logs, at)?)));
        Box::new(move |s: &mut Shell| {
            if s.account().as_deref() != Some(guild.as_str()) {
                return;
            }
            match got {
                Ok((docs, seen)) => {
                    s.engaged = Kept { moves, docs, at, seen };
                    s.duty_landed();
                }
                Err(why) => s.duty_extra.says.push(crate::duty::join(&[READ.as_str(), &why])),
            }
        })
    });
}

pub const READ: crate::desk_task::Read = crate::desk_task::Read::EngagedCheck;

#[cfg(test)]
mod tests {
    use super::*;

    const AT: u64 = 1_900_000_000;
    const W: [u8; 32] = [7u8; 32];

    fn a(i: u8) -> String {
        galeed::hexform::encode(&[i; 20])
    }

    fn now(ready: &[u8]) -> Current {
        Current { word: W, listed: vec![vec![a(1)], vec![a(2), a(12)]], ready: Some(ready.iter().map(|i| a(*i)).collect()) }
    }

    fn newest(members: &[u8], word: [u8; 32], left: u64) -> Newest {
        Newest { arrays: Some((members.iter().map(|i| a(*i)).collect(), vec![word; members.len()])), hash: None, expires: AT + left, began: Some(AT + left - 365 * DAY) }
    }

    #[test]
    fn an_engagement_is_out_of_date_in_four_ways_and_says_nothing_when_it_is_not() {
        let year = 200 * DAY;
        assert!(compare(&newest(&[1, 2], W, year), &now(&[1, 2]), AT).is_empty(), "the same covenant, members and a far date");
        assert_eq!(compare(&newest(&[1, 2], [8u8; 32], year), &now(&[1, 2]), AT), vec![Off::Covenant], "victim: a party whose seat is ruled under the covenant the guild has replaced");
        assert_eq!(compare(&newest(&[1, 9], W, year), &now(&[1, 2]), AT), vec![Off::Roster { added: vec![a(2)], gone: vec![a(9)] }], "victim: a party whose judge has left the guild");
        assert_eq!(compare(&newest(&[1, 12], W, year), &now(&[1, 2]), AT), vec![Off::Key(vec![a(12)])], "a member's earlier key is that member, not one gone and one new");
        assert_eq!(compare(&newest(&[1], W, year), &now(&[1]), AT), Vec::new(), "a listed member whose copy is not on chain yet is not missing from the engagement");
        assert_eq!(compare(&newest(&[1, 2], W, 0), &now(&[1, 2]), AT), vec![Off::Over], "victim: a guild no new case can draw from");
    }

    #[test]
    fn an_engagement_under_the_old_covenant_where_the_new_one_never_arrived_is_told_to_send_that_first() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x71; 16], "guild");
        let mut s = Shell::new(d.clone());
        s.seat = crate::state::SEATS[1];
        s.seat_key = Some(me.clone());
        let of = |chain: u64| Seen { target: a(1), chain, expires: AT, off: vec![Off::Covenant], unread: None, word: String::new() };
        assert_eq!(of(10).said(&s), [t(Key::EngagedOldCovenant)]);
        crate::owed::settle(&d, &me, Thing::Covenant.word(), "", &[(10, Some("nodes.none".into()))]).expect("kept");
        s.owed.take();
        assert_eq!(of(10).said(&s), [fill1(Key::EngagedNotThere, t(Thing::Covenant.label()))], "victim: a guild that engages again, is told it is done, and finds the same reminder there");
        assert_eq!(of(1).said(&s), [t(Key::EngagedOldCovenant)], "a network that has it");
    }

    #[test]
    fn a_members_key_change_on_the_book_is_told_as_that_member() {
        let logs = ro::Logs {
            declarations: vec![ro::Declaration { emitter: a(12), block_number: 3, log_index: 0, to: a(2) }],
            accessions: vec![ro::Accession { emitter: a(2), block_number: 4, log_index: 0, holder: a(12), root: a(12) }],
            ..ro::Logs::default()
        };
        let row = |listed: String| ro::Row { walk: ro::resolve_identity(&logs, &listed), keys: ro::record_keys(&logs, &listed), listed, named: None };
        let current = Current { listed: listed_of(&[row(a(1)), row(a(12))]), ..now(&[1, 2]) };
        assert_eq!(compare(&newest(&[1, 12], W, 200 * DAY), &current, AT), vec![Off::Key(vec![a(12)])], "victim: a guild whose member's new key is not the one drawn");
        assert!(compare(&newest(&[1, 2], W, 200 * DAY), &current, AT).is_empty(), "engaged again with the new key");
    }

    #[test]
    fn the_date_is_told_thirty_days_ahead_or_past_the_half_of_a_short_one() {
        assert!(!near(AT + SOON + 1, Some(AT - 300 * DAY), AT));
        assert!(near(AT + SOON, Some(AT - 300 * DAY), AT));
        assert!(!near(AT + 11 * DAY, Some(AT - 9 * DAY), AT), "twenty days: not before its tenth");
        assert!(near(AT + 10 * DAY, Some(AT - 10 * DAY), AT));
        assert!(near(AT + 29 * DAY, None, AT), "its beginning not read: the thirty days");
    }

    #[test]
    fn a_hashed_record_none_of_this_computers_rows_holds_is_only_told_as_different() {
        let bytes = |i: u8| [i; 20];
        let of = |m: &[u8]| Newest { arrays: None, hash: Some(galeed_venue::abi::panel_hash(&m.iter().map(|i| bytes(*i)).collect::<Vec<_>>(), &vec![W; m.len()])), expires: AT + 200 * DAY, began: None };
        assert!(compare(&of(&[1, 2]), &now(&[1, 2]), AT).is_empty());
        assert_eq!(compare(&of(&[1]), &now(&[1, 2]), AT), vec![Off::Differs]);
        assert!(compare(&of(&[1]), &Current { ready: None, ..now(&[]) }, AT).is_empty(), "members not read: nothing is claimed");
    }

    #[test]
    fn one_difference_is_one_notice_and_another_is_a_new_one() {
        let seen = |off: Vec<Off>, word: &str| Seen { target: "0xaa:0xbb".into(), chain: 10, expires: 5, off, unread: None, word: word.into() };
        let first = seen(vec![Off::Covenant], "0x1").key();
        assert_eq!(first, seen(vec![Off::Covenant], "0x1").key());
        assert_ne!(first, seen(vec![Off::Covenant], "0x2").key(), "a covenant after that one");
        assert_ne!(first, seen(vec![Off::Over], "0x1").key());
        assert_eq!(target_in(&first), Some("0xaa:0xbb"));
    }
}
