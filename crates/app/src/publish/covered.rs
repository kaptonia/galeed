use super::payout::{self, Facts, GuildAsked, Judged, Sources, Target};
use super::referral::{may_be_covered, registry_here, registry_net};
use super::{Wire, CHAIN_UNREAD};
use galeed::hexform;
use galeed::json::Value;
use galeed_cli::cmd;
use galeed_cli::names as n;
use galeed_cli::v4::payout as pr;
use galeed_payout::reads::Cases as _;
use galeed_payout::doc::{m, Share};
use galeed_payout::law::{Cover, Destination};
use galeed_roster as ro;
use std::path::Path;

fn fact_key(chain: u64, contract: &str, case: &str, seat: u64) -> String {
    format!("payout-seat/{chain}/{}/{}/{seat}", contract.to_ascii_lowercase(), case.to_ascii_lowercase())
}

fn text_in(f: &Value, k: &str) -> Option<String> {
    f.get(k).and_then(Value::as_str).map(str::to_string)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RowCover {
    pub undetermined: Option<String>,
    pub payout: String,
    pub shares: Vec<Share>,
    pub rest: String,
    pub declaration: String,
    pub broker: String,
    pub bps: u64,
    pub segment: Option<u64>,
    pub client: String,
    pub dues: bool,
    pub issuer: String,
    pub off: bool,
}

const K_DECLARED_THERE: &str = "asDeclared";

impl RowCover {
    fn undetermined(why: &str) -> RowCover {
        RowCover { undetermined: Some(why.to_string()), ..RowCover::default() }
    }

    pub fn covered(&self) -> bool {
        self.undetermined.is_none()
    }

    pub fn split(&self) -> bool {
        !self.shares.is_empty()
    }

    fn goes(&mut self, to: &Destination, wallet: &str) {
        match to {
            Destination::Address(a) => self.payout = a.clone(),
            Destination::Table(rows) => {
                self.shares = rows.clone();
                match payout::terms_with(rows, wallet) {
                    Some(t) => (self.payout, self.rest) = (hexform::encode(&t.instance()), hexform::encode(&t.rest())),
                    None => self.undetermined = Some(n::R_NO_PAYOUT.to_string()),
                }
            }
        }
    }


    pub fn of_target(t: &Target, wallet: &str) -> Option<RowCover> {
        let g = match t {
            Target::Own => return None,
            Target::Undetermined(w) => return Some(RowCover::undetermined(w)),
            Target::Mixed(a, b) => return Some(RowCover::undetermined(&payout::mixed_said(a, b))),
            Target::Declared(g) => g,
        };
        let mut out = RowCover::of_cover(&g.issuer, &g.cover);
        out.goes(&g.to, wallet);
        Some(out)
    }

    pub fn of_cover(issuer: &str, cover: &Cover) -> RowCover {
        let mut out = RowCover { bps: cover.bps(), issuer: issuer.to_string(), ..RowCover::default() };
        match cover {
            Cover::Referral { note, in_force, segment, .. } => (out.declaration, out.broker, out.client, out.segment) = (in_force.id.clone(), in_force.doc.broker.clone(), note.doc.client.clone(), Some(*segment as u64)),
            Cover::Dues { declaration, .. } => (out.declaration, out.dues) = (declaration.id.clone(), true),
        }
        out
    }

    fn fact(&self) -> Value {
        cmd::obj(vec![
            (m::BPS, Value::Int(self.bps)),
            (m::BROKER, cmd::s(&self.broker)),
            (m::CLIENT, cmd::s(&self.client)),
            (K_DECLARED_THERE, Value::Bool(!self.off)),
            (m::DECLARATION, cmd::s(&self.declaration)),
            (n::K_DUES, Value::Bool(self.dues)),
            (n::K_ISSUER, cmd::s(&self.issuer)),
            (n::K_SEGMENT, self.segment.map_or(Value::Null, Value::Int)),
        ])
    }

    fn of_fact(f: &Value) -> Option<RowCover> {
        f.get(K_DECLARED_THERE).filter(|d| **d == Value::Bool(true))?;
        Some(RowCover {
            declaration: text_in(f, m::DECLARATION)?,
            broker: text_in(f, m::BROKER)?,
            bps: f.get(m::BPS)?.as_int()?,
            client: text_in(f, m::CLIENT)?,
            dues: f.get(n::K_DUES) == Some(&Value::Bool(true)),
            issuer: text_in(f, n::K_ISSUER)?,
            segment: f.get(n::K_SEGMENT)?.as_int(),
            ..RowCover::default()
        })
    }
}

pub struct RowAsk {
    pub contract: String,
    pub holder: String,
    pub payout: String,
    pub taken: Vec<(String, u64)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SeatCover {
    pub case: String,
    pub seat: u64,
    pub cover: Option<RowCover>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RowCovers {
    pub goes: Option<RowCover>,
    pub seats: Vec<SeatCover>,
}

pub fn wallet_of(data: &Path, addr: &str) -> String {
    galeed_store::settings::read(data, addr).ok().and_then(|x| x.payout).unwrap_or_default()
}

pub fn covers_on(data: &Path, addr: &str, w: &Wire, rows: &[RowAsk]) -> Vec<RowCovers> {
    let failed = |why: &str| RowCovers { goes: Some(RowCover::undetermined(why)), seats: Vec::new() };
    match may_be_covered(data, addr) {
        Ok(false) => return rows.iter().map(|_| RowCovers::default()).collect(),
        Err(why) => return rows.iter().map(|_| failed(&why)).collect(),
        Ok(true) => {}
    }
    let record = crate::checked::Checked::open(data, addr);
    let wallet = wallet_of(data, addr);
    let registered = |r: &RowAsk| galeed_cli::v3::already_registered(&r.payout);
    let kept = |r: &RowAsk| -> Option<RowCovers> {
        let one = |(case, seat): &(String, u64)| galeed_scan::kept::Record::fact(&record, &fact_key(w.chain_id, &r.contract, case, *seat)).and_then(|f| RowCover::of_fact(&f)).map(|c| SeatCover { case: case.clone(), seat: *seat, cover: Some(c) });
        let seats: Vec<SeatCover> = r.taken.iter().map(one).collect::<Option<_>>()?;
        (registered(r) && !seats.is_empty()).then(|| RowCovers { goes: None, seats })
    };
    let mut out: Vec<Option<RowCovers>> = rows.iter().map(kept).collect();
    if out.iter().all(Option::is_some) {
        return out.into_iter().flatten().collect();
    }
    let opened = registry_net(w);
    let sources = opened.as_ref().map_err(String::clone).and_then(|(net, eps)| Sources::open(data, addr, net, eps, w.chain_id, &w.registry));
    for (r, slot) in rows.iter().zip(out.iter_mut()).filter(|(_, s)| s.is_none()) {
        *slot = Some(match &sources {
            Err(why) => failed(why),
            Ok(src) => {
                let got = src.weigh(&r.contract, &r.holder, false);
                let done = registered(r);
                let terms = std::cell::OnceCell::new();
                let there = |c: &Cover| -> Result<bool, String> {
                    let (net, eps) = opened.as_ref().map_err(String::clone)?;
                    let table = |rows: &[Share]| terms.get_or_init(|| super::settling::split_there(net, eps, w.chain_id, &r.payout)).clone().map(|t| t.is_some_and(|t| payout::same_rows(&t, rows)));
                    c.destinations().iter().try_fold(false, |ok, d| match d {
                        _ if ok => Ok(true),
                        Destination::Address(a) => Ok(a.eq_ignore_ascii_case(&r.payout)),
                        Destination::Table(rows) => table(rows),
                    })
                };
                let of = |i: &String, c: &Cover| match done.then(|| there(c)).transpose() {
                    Ok(as_declared) => RowCover { off: as_declared == Some(false), ..RowCover::of_cover(i, c) },
                    Err(why) => RowCover::undetermined(&why),
                };
                let seats: Vec<SeatCover> = got.seats.iter().map(|s| SeatCover { case: s.case.clone(), seat: s.seat, cover: s.cover.as_ref().map_or_else(|why| Some(RowCover::undetermined(why)), |c| c.as_ref().map(|(i, c)| of(i, c))) }).collect();
                for s in seats.iter().filter(|s| done && r.taken.iter().any(|(c, n)| *n == s.seat && c.eq_ignore_ascii_case(&s.case))) {
                    if let Some(c) = s.cover.as_ref().filter(|c| c.covered() && !c.off) {
                        record.put(&fact_key(w.chain_id, &r.contract, &s.case, s.seat), c.fact());
                    }
                }
                RowCovers { goes: if done { None } else { RowCover::of_target(&got.target, &wallet) }, seats }
            }
        });
    }
    record.save_said();
    out.into_iter().flatten().collect()
}

pub type OnChain = (u64, String, crate::watch::Seat);

pub fn seats_on(seats: &[crate::watch::Seat], items: &[crate::watch::Item]) -> Vec<OnChain> {
    seats.iter().zip(items).map(|(x, i)| (i.chain_id, i.code_hash.clone(), x.clone())).collect()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cases {
    pub rows: Vec<Value>,
    pub unread: Vec<(u64, String)>,
    pub judges: Option<Vec<(String, String)>>,
}

pub const K_UNREAD_JUDGES: &str = "unreadJudges";

impl Cases {
    pub fn face(&self) -> Vec<(&'static str, Value)> {
        let mut out = vec![(n::K_SEATS, Value::Arr(self.rows.clone())), (n::K_UNREAD_ON, unread_face(&self.unread))];
        if let Some(judges) = &self.judges {
            out.push((K_UNREAD_JUDGES, Value::Arr(judges.iter().map(|(j, why)| cmd::obj(vec![(n::K_JUDGE, cmd::s(j)), (n::K_WHY, cmd::s(why))])).collect())));
        }
        out
    }
}

pub fn unread_face(unread: &[(u64, String)]) -> Value {
    Value::Arr(unread.iter().map(|(c, why)| cmd::obj(vec![(n::K_CHAIN, Value::Int(*c)), (n::K_WHY, cmd::s(why))])).collect())
}

pub fn unread_with(mut found: Vec<(u64, String)>, more: Vec<(u64, String)>) -> Vec<(u64, String)> {
    for (c, why) in more {
        if !found.iter().any(|(x, _)| *x == c) {
            found.push((c, why));
        }
    }
    found.sort_by_key(|(c, _)| *c);
    found
}

pub fn cases_of(sh: &mut crate::state::Shell, w: &Wire) -> Result<Cases, String> {
    registry_here(w)?;
    let set = sh.account().and_then(|a| crate::endpoints::home_chains(&sh.data, &a)).unwrap_or_default();
    let was = sh.desk.reading_only;
    sh.desk.reading_only = true;
    if set.len() > 1 && set.contains(&w.chain_id) {
        crate::deskcore::cases::read_chain(sh);
    } else {
        crate::deskcore::cases::read_chain_over(sh, w.clone());
    }
    sh.desk.reading_only = was;
    let unqueried = sh.cases_unqueried.saturating_sub(sh.cases_unqueried_off);
    if unqueried > 0 {
        return Err(crate::lang::with_detail(crate::desk_fault::Name::ChainUnreadable.as_str(), unqueried));
    }
    if let Some(why) = sh.chain_says.clone().filter(|w| sh.seats.is_empty() && !crate::deskcore::cases::is_state(w)) {
        return Err(why);
    }
    let Some(addr) = sh.account() else { return Err(crate::ledger::REFUSED_KEY.to_string()) };
    let mut got = judge_cases_on(&sh.data, &addr, w, &seats_on(&sh.seats, &sh.seat_items))?;
    got.unread = unread_with(sh.chains_unread.iter().map(|(c, _, why)| (*c, why.clone())).collect(), got.unread);
    Ok(got)
}

pub fn judge_cases_on(data: &Path, addr: &str, w: &Wire, seats: &[OnChain]) -> Result<Cases, String> {
    let set = crate::endpoints::home_chains(data, addr).unwrap_or_default();
    let of = |c: Option<u64>| -> Vec<(String, crate::watch::Seat)> { seats.iter().filter(|(on, _, _)| c.is_none_or(|c| *on == c)).map(|(_, h, x)| (h.clone(), x.clone())).collect() };
    if !(set.len() > 1 && set.contains(&w.chain_id)) {
        return judge_cases(data, addr, w, &of(None)).map(|rows| Cases { rows, ..Cases::default() });
    }
    let mut out = Cases::default();
    for c in &set {
        let these = of(Some(*c));
        if these.is_empty() {
            continue;
        }
        let line = if *c == w.chain_id { Some(w.clone()) } else { crate::endpoints::chain_line(data, addr, *c) };
        match line.ok_or_else(|| crate::align::R_NO_NODE.to_string()).and_then(|l| judge_cases(data, addr, &l, &these)) {
            Ok(rows) => out.rows.extend(rows),
            Err(why) => out.unread.push((*c, why)),
        }
    }
    Ok(out)
}

fn unread_row(contract: &str, s: &crate::watch::Seat, why: &str) -> Value {
    let (item, said) = payout::unread_of(why).unwrap_or(("", why));
    cmd::obj(vec![
        (n::K_CONTRACT, cmd::s(&contract.to_ascii_lowercase())),
        (n::K_CASE, cmd::s(&s.case_id)),
        (n::O_SEAT, Value::Int(s.seat)),
        (n::K_JUDGE, cmd::s(&s.judge)),
        (n::K_BLOCK, s.block.map_or(Value::Null, Value::Int)),
        (n::K_TOKEN, cmd::s(&s.token)),
        (n::K_VERDICT, Value::Null),
        (n::K_UNREAD, cmd::obj(vec![(n::K_ITEM, cmd::s(item)), (n::K_WHY, cmd::s(said))])),
    ])
}

pub fn judge_cases(data: &Path, addr: &str, w: &Wire, seats: &[(String, crate::watch::Seat)]) -> Result<Vec<Value>, String> {
    if seats.is_empty() {
        return Ok(Vec::new());
    }
    let (net, eps) = registry_net(w)?;
    let chain = w.chain_id;
    let src = Sources::open(data, addr, &net, &eps, chain, &w.registry)?;
    let blocks: Vec<u64> = seats.iter().filter_map(|(_, seat)| seat.block).collect();
    let known = crate::blocktime::settle(data, addr, &net.wire, &eps, chain, &blocks);
    let mut rows = Vec::new();
    for (code, s) in seats {
        let others: Option<Vec<u64>> = seats.iter().filter(|(_, o)| o.at.eq_ignore_ascii_case(&s.at) && o.judge.eq_ignore_ascii_case(&s.judge) && !(o.case_id == s.case_id && o.seat == s.seat)).map(|(_, o)| o.block).collect();
        let at = s.block.and_then(|b| known.of(chain, b)).map(|m| m.secs);
        let judged = payout::facts_of_watched(code, s, at, others).and_then(|mut f| {
            let covers = src.covers(&f.seat)?;
            if covers.is_empty() {
                return Ok(None);
            }
            payout::registered_here(&net, &eps, &src.place, &mut f);
            face_of(&src, &net, &eps, &f, &covers).map(Some)
        });
        match judged {
            Ok(row) => rows.extend(row),
            Err(why) => rows.push(unread_row(&s.at, s, &why)),
        }
    }
    Ok(on_chain(rows, chain))
}

pub fn on_chain(rows: Vec<Value>, chain: u64) -> Vec<Value> {
    rows.into_iter().map(|r| cmd::with(r, n::K_CHAIN, Value::Int(chain))).collect()
}

fn face_of(src: &Sources, net: &galeed_cli::net::Net, eps: &galeed_chain::endpoints::Endpoints, f: &Facts, covers: &[(String, Cover)]) -> Result<Value, String> {
    let mut worst: Option<Judged> = None;
    for (issuer, _) in covers {
        let j = if issuer == payout::NAMED {
            let Some(own) = src.own()? else { continue };
            payout::judged_named(net, eps, &src.place, &own, f.clone())?
        } else {
            let record = pr::Line::of(net, eps, &src.place).record_of(&f.seat.judge).map_err(|u| payout::said(&u))?;
            payout::judged_guild(net, eps, &src.place, &*src.guild(issuer)?, f.clone(), &record)?
        };
        if worst.as_ref().is_none_or(|w| j.answer.verdict < w.answer.verdict) {
            worst = Some(j);
        }
    }
    worst.map(|j| payout::row_face(&j)).ok_or_else(|| CHAIN_UNREAD.to_string())
}

pub fn guild_cases(data: &Path, guild: &str, w: &Wire) -> Result<Cases, String> {
    guild_cases_read(data, guild, w).map(|(cases, _)| cases)
}

pub fn guild_cases_read(data: &Path, guild: &str, w: &Wire) -> Result<(Cases, Vec<Vec<String>>), String> {
    let set = crate::endpoints::home_chains(data, guild).filter(|s| s.len() > 1 && s.contains(&w.chain_id)).unwrap_or_else(|| vec![w.chain_id]);
    let mut out: Option<(Cases, Vec<Vec<String>>)> = None;
    let mut unread: Vec<(u64, String)> = Vec::new();
    for c in set {
        let line = if c == w.chain_id { Some(w.clone()) } else { crate::endpoints::chain_line(data, guild, c) };
        match line.ok_or_else(|| crate::align::R_NO_NODE.to_string()).and_then(|l| guild_cases_there(data, guild, &l)) {
            Err(why) => unread.push((c, why)),
            Ok((got, parties)) => {
                let (all, ps) = out.get_or_insert_with(|| (Cases { judges: Some(Vec::new()), ..Cases::default() }, Vec::new()));
                all.rows.extend(got.rows);
                ps.extend(parties);
                let judges = all.judges.get_or_insert_with(Vec::new);
                for (j, why) in got.judges.into_iter().flatten() {
                    if !judges.iter().any(|(x, _)| *x == j) {
                        judges.push((j, why));
                    }
                }
            }
        }
    }
    match (out, unread) {
        (Some((all, ps)), unread) => Ok((Cases { unread, ..all }, ps)),
        (None, unread) => Err(unread.into_iter().next().map_or_else(|| CHAIN_UNREAD.to_string(), |(_, why)| why)),
    }
}

fn guild_cases_there(data: &Path, guild: &str, w: &Wire) -> Result<(Cases, Vec<Vec<String>>), String> {
    let (net, eps) = registry_net(w)?;
    let chain = w.chain_id;
    let at = crate::roster::written_address(&crate::roster::on_chain(data, guild, None)?);
    let pointer = format!("{}{}:{}", ro::POINTER_PREFIX, chain, at);
    let reading = crate::gstats::guild_now(data, guild, w, &pointer, &at, &[]);
    let (facts, _) = match reading.got.clone() {
        Err(why) if why == ro::Refusal::NoDocument.name() => return Ok((Cases { judges: Some(Vec::new()), ..Cases::default() }, Vec::new())),
        got => got?,
    };
    let judges = reading.profiles.iter().filter(|p| !p.whole()).map(|p| (p.listed.to_ascii_lowercase(), p.says.clone().unwrap_or_else(|| CHAIN_UNREAD.to_string()))).collect();
    let pinned = pr::pinned(&net, &eps, chain, &w.registry).map_err(|u| payout::said(&u))?;
    let asked: GuildAsked = payout::ask_guild(Some((data, guild)), &net, &eps, &pinned.place, &at).map_err(|u| payout::said(&u))?;
    let mut rows = Vec::new();
    for f in &facts {
        let Some((p, item, seat)) = member_seat(&reading.profiles, f) else { continue };
        let seat = crate::watch::Seat { at: f.venue.to_ascii_lowercase(), ..seat.clone() };
        let time = seat.block.and_then(|b| reading.known.of(chain, b)).map(|m| m.secs);
        match payout::facts_of_watched(&item.code_hash, &seat, time, others_seated(&reading.profiles, f)) {
            Ok(mut one) if asked.read.guild.covers(&one.seat).is_empty() => {
                one.seat.payout = None;
            }
            Ok(mut one) => {
                payout::registered_here(&net, &eps, &pinned.place, &mut one);
                rows.push(payout::judged_guild(&net, &eps, &pinned.place, &asked, one, &p.keys()).map_or_else(|why| unread_row(&f.venue, &seat, &why), |j| payout::row_face(&j)));
            }
            Err(why) => rows.push(unread_row(&f.venue, &seat, &why)),
        }
    }
    Ok((Cases { rows: on_chain(rows, chain), judges: Some(judges), ..Cases::default() }, facts.iter().map(|f| f.parties.clone()).collect()))
}

fn member_seat<'a>(profiles: &'a [crate::quality::Profile], f: &crate::gstats::Fact) -> Option<(&'a crate::quality::Profile, &'a crate::watch::Item, &'a crate::watch::Seat)> {
    profiles.iter().filter(|p| p.listed.eq_ignore_ascii_case(&f.member)).find_map(|p| {
        p.seats.iter().find(|(item, s)| s.case_id.eq_ignore_ascii_case(&f.case_id) && s.seat == f.seat && s.venue_at(item).eq_ignore_ascii_case(&f.venue)).map(|(item, s)| (p, item, s))
    })
}

fn others_seated(profiles: &[crate::quality::Profile], f: &crate::gstats::Fact) -> Option<Vec<u64>> {
    profiles
        .iter()
        .filter(|p| p.listed.eq_ignore_ascii_case(&f.member))
        .flat_map(|p| p.seats.iter())
        .filter(|(item, s)| s.venue_at(item).eq_ignore_ascii_case(&f.venue) && (s.judge.trim().is_empty() || s.judge.eq_ignore_ascii_case(&f.member)) && !(s.case_id.eq_ignore_ascii_case(&f.case_id) && s.seat == f.seat))
        .map(|(_, s)| s.block)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_seats_cover_reads_back_and_one_kept_by_an_earlier_desk_is_never_asked_for() {
        let c = RowCover { declaration: "0x04".into(), broker: "0x05".into(), bps: 9, segment: Some(2), client: "0x06".into(), issuer: payout::NAMED.into(), ..RowCover::default() };
        assert_eq!(RowCover::of_fact(&c.fact()), Some(c));
        assert_eq!(RowCover::of_fact(&cmd::obj(vec![("level", Value::Int(3)), (m::PAYOUT, cmd::s("0x01"))])), None);
        assert!(fact_key(10, "0xAB", "0xCD", 1).starts_with("payout-seat/10/0xab/0xcd/1"), "victim: a judge upgraded from an earlier desk whose deployment registers to an address the old rules kept");
    }

    #[test]
    fn a_split_declaration_with_no_payout_wallet_set_goes_nowhere_and_says_why() {
        let table = Destination::Table(vec![Share { payee: format!("0x{}", "b1".repeat(20)), bps: 1_000 }]);
        let mut c = RowCover::default();
        c.goes(&table, "");
        assert_eq!((c.undetermined.as_deref(), c.payout.as_str()), (Some(n::R_NO_PAYOUT), ""));
        let mut c = RowCover::default();
        c.goes(&table, &format!("0x{}", "e1".repeat(20)));
        assert!(c.covered() && hexform::is_hex20(&c.payout) && c.split());
        assert_ne!(c.payout, format!("0x{}", "e1".repeat(20)), "the instance, never the wallet itself");
    }

    #[test]
    fn chains_found_unread_and_chains_failed_on_the_cases_are_named_once_each() {
        let got = unread_with(vec![(10, "a".into())], vec![(1, "b".into()), (10, "c".into())]);
        assert_eq!(got, vec![(1, "b".to_string()), (10, "a".to_string())]);
        let face = cmd::obj(Cases { unread: got, ..Cases::default() }.face());
        assert_eq!(galeed::json::canonical_text(&face), r#"{"seats":[],"unreadOn":[{"chain":1,"why":"b"},{"chain":10,"why":"a"}]}"#);
    }
}
