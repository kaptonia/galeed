use crate::money::Raw;
use crate::watch::{Item, Seat};

#[derive(Clone, Debug, Default)]
pub struct Desk {
    pub of: String,
    pub facts: Option<Vec<Fact>>,
    pub says: Option<String>,
    pub period: usize,
    pub unread: Vec<String>,
}

impl Desk {
    pub fn short(&self) -> bool {
        self.says.is_some() || !self.unread.is_empty()
    }

    pub fn short_of(&self, member: &str) -> bool {
        self.says.is_some() || self.unread.iter().any(|x| x.eq_ignore_ascii_case(member))
    }

    pub fn of(&self, account: &str) -> Option<&[Fact]> {
        self.facts.as_deref().filter(|_| self.of.eq_ignore_ascii_case(account))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fact {
    pub chain: u64,
    pub member: String,
    pub case_id: String,
    pub venue: String,
    pub seat: u64,
    pub state_name: String,
    pub accepted: u64,
    pub window_end: u64,
    pub offered: bool,
    pub lapsed: bool,
    pub amount: Raw,
    pub token: String,
    pub block: Option<u64>,
    pub pointer: String,
    pub parties: Vec<String>,
    pub fees: Option<Fees>,
    pub code: String,
    pub rungs: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fees {
    pub standby: Option<u128>,
    pub litigation: Option<u128>,
    pub unread: bool,
    pub sourcing: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Offered,
    InFlight,
    Disputed,
    Ruled,
    Ended,
}

impl Fact {
    pub fn class(&self) -> Class {
        match (self.offered, self.lapsed) {
            (true, true) => Class::Ended,
            (true, false) => Class::Offered,
            (false, _) => class_of(&self.state_name),
        }
    }
}

pub fn class_of(state_name: &str) -> Class {
    let s = galeed_venue::seat::STATES;
    if state_name == s[0] {
        Class::InFlight
    } else if state_name == s[1] {
        Class::Disputed
    } else if state_name == s[2] {
        Class::Ruled
    } else {
        Class::Ended
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub seated: usize,
    pub offered: usize,
    pub in_flight: usize,
    pub disputed: usize,
    pub ruled: usize,
    pub ended: usize,
    pub cases: Cases,
    pub money: Vec<(u64, String, u128, u128)>,
    pub fees_unread: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cases {
    pub all: usize,
    pub offered: usize,
    pub in_flight: usize,
    pub disputed: usize,
    pub ruled: usize,
    pub ended: usize,
}

impl Cases {
    fn of(seats: std::collections::HashMap<crate::case_seats::Case, Vec<(u64, Class)>>) -> Cases {
        let mut c = Cases { all: seats.len(), ..Cases::default() };
        for (_, mut of_case) in seats {
            of_case.sort_by_key(|(seat, _)| *seat);
            match crate::case_seats::whole(of_case.into_iter().map(|(_, class)| class)) {
                Class::Offered => c.offered += 1,
                Class::InFlight => c.in_flight += 1,
                Class::Disputed => c.disputed += 1,
                Class::Ruled => c.ruled += 1,
                Class::Ended => c.ended += 1,
            }
        }
        c
    }
}

impl Tally {
    pub fn standby(&self) -> Vec<(u64, String, Raw)> {
        self.money.iter().map(|(c, t, s, _)| (*c, t.clone(), Raw::units(*s))).collect()
    }
    pub fn litigation(&self) -> Vec<(u64, String, Raw)> {
        self.money.iter().map(|(c, t, _, l)| (*c, t.clone(), Raw::units(*l))).collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    Month,
    Quarter,
    Year,
    All,
}

impl Period {
    pub const ALL: [Period; 4] = [Period::Month, Period::Quarter, Period::Year, Period::All];

    pub fn start(self, zone: crate::clock::Zone, now: u64) -> Option<u64> {
        let rules = crate::clock::Rules::of(zone);
        let (y, m, _) = rules.day(now as i64);
        let first = match self {
            Period::Month => m,
            Period::Quarter => (m - 1) / 3 * 3 + 1,
            Period::Year => 1,
            Period::All => return None,
        };
        rules.day_start(y, first, 1).map(|s| s.max(0) as u64)
    }
}

pub fn tally<'a>(facts: impl IntoIterator<Item = &'a Fact>) -> Tally {
    let mut t = Tally::default();
    let mut seats: std::collections::HashMap<crate::case_seats::Case, Vec<(u64, Class)>> = std::collections::HashMap::new();
    for f in facts {
        t.seated += 1;
        seats.entry(crate::case_seats::case(f.chain, &f.venue, &f.case_id)).or_default().push((f.seat, f.class()));
        t.offered += usize::from(f.offered);
        match class_of(&f.state_name) {
            Class::InFlight | Class::Offered => t.in_flight += 1,
            Class::Disputed => t.disputed += 1,
            Class::Ended => t.ended += 1,
            Class::Ruled => t.ruled += 1,
        }
        let fees = f.fees.unwrap_or(Fees { unread: true, ..Fees::default() });
        if fees.unread || fees.standby.is_none() || fees.litigation.is_none() {
            t.fees_unread += 1;
        }
        let row = match t.money.iter_mut().position(|(c, tok, _, _)| *c == f.chain && tok.eq_ignore_ascii_case(&f.token)) {
            Some(i) => i,
            None => {
                t.money.push((f.chain, f.token.to_ascii_lowercase(), 0, 0));
                t.money.len() - 1
            }
        };
        let cell = &mut t.money[row];
        cell.2 = cell.2.saturating_add(fees.standby.unwrap_or(0));
        cell.3 = cell.3.saturating_add(fees.litigation.unwrap_or(0));
    }
    t.cases = Cases::of(seats);
    t
}

pub fn in_period(moment: Option<u64>, start: Option<u64>) -> bool {
    match (start, moment) {
        (None, _) => true,
        (Some(s), Some(m)) => m >= s,
        (Some(_), None) => false,
    }
}

pub fn credited(seat: &Seat) -> Fees {
    let (standby, litigation) = (seat.standby_credited.value(), seat.ruling_credited.value());
    let sourcing = (standby.is_some() || litigation.is_some()).then_some(seat.sourcing).flatten();
    Fees { standby, litigation, unread: standby.is_none() || litigation.is_none(), sourcing }
}

pub fn guild_seats<'a>(seats: &'a [(Item, Seat)], versions: &[galeed_cli::v3::Version], pool: &galeed_cli::v7::Pool, chains: &[u64]) -> Vec<(&'a Item, &'a Seat, String)> {
    seats
        .iter()
        .filter_map(|(item, seat)| galeed_cli::v7::pool_version(&seat.amanah_hash, versions, pool, chains).map(|v| (item, seat, v.track.clone())))
        .collect()
}

pub fn facts_on(chains: &[u64], pool: &galeed_cli::v7::Pool, member: &str, entries: &[Vec<u8>], seats: &[(Item, Seat)], now: Option<u64>) -> Vec<Fact> {
    let versions = galeed_cli::v7::versions_of(entries);
    guild_seats(seats, &versions, pool, chains)
        .into_iter()
        .map(|(item, seat, pointer)| {
            let venue = seat.venue_at(item).to_ascii_lowercase();
            let fees = Some(credited(seat));
            let stage = crate::stage::Stage::of(seat, crate::chaintime::ChainNow::at(now.unwrap_or(0)));
            Fact {
                member: member.to_ascii_lowercase(),
                chain: item.chain_id,
                case_id: seat.case_id.clone(),
                venue,
                seat: seat.seat,
                state_name: seat.state_name.clone(),
                accepted: seat.accepted,
                window_end: seat.window_end,
                offered: stage.offered(),
                lapsed: now.is_some() && stage.past(),
                amount: seat.amount.clone(),
                token: seat.token.to_ascii_lowercase(),
                block: seat.block,
                pointer,
                parties: seat.parties.clone(),
                fees,
                code: seat.code.clone(),
                rungs: seat.rungs,
            }
        })
        .collect()
}

pub fn read_guild(s: &mut crate::state::Shell, ctx: Option<&dyn crate::work::Window>, pressed: bool) {
    let Some((acct, wire, pointer, guild)) = guild_inputs(s) else { return };
    let data = s.data.clone();
    crate::desk_action::read(s, ctx, pressed, crate::desk_task::Read::GuildFigures, move || {
        let others = crate::quality::other_lines(&data, &acct, wire.chain_id);
        let got = guild_now(&data, &acct, &wire, &pointer, &guild, &others).counted(&data, &acct);
        Box::new(move |s: &mut crate::state::Shell| land_guild(s, acct, got))
    });
}

pub fn guild_inputs(s: &crate::state::Shell) -> Option<(String, crate::publish::Wire, String, String)> {
    let acct = s.account()?;
    let wire = crate::endpoints::given(&s.data, &acct, &s.wire).with_kits(crate::guildaudit::kits(&s.data, &acct));
    let on_chain = crate::roster::written_address(&crate::roster::on_chain(&s.data, &acct, None).ok()?);
    let pointer = crate::quality::pool_pointer(&s.data, &acct, wire.chain_id).ok()?;
    Some((acct, wire, pointer, on_chain))
}

pub struct GuildReading {
    pub who: Vec<String>,
    pub profiles: Vec<crate::quality::Profile>,
    pub got: Result<(Vec<Fact>, Vec<String>), String>,
    pub known: crate::blocktime::Known,
}

impl GuildReading {
    pub fn counted(mut self, data: &std::path::Path, acct: &str) -> (GuildReading, crate::quality::Counted) {
        let read = std::mem::take(&mut self.profiles);
        (self, crate::quality::counted(data, acct, read))
    }
}

pub fn guild_now(data: &std::path::Path, acct: &str, wire: &crate::publish::Wire, pointer: &str, guild: &str, others: &[crate::publish::Wire]) -> GuildReading {
    let members = crate::publish::net_with_wire(wire).and_then(|(net, eps)| {
        let logs = galeed_cli::v4::roster_logs(&net, &eps, wire.chain_id, &wire.registry.trim().to_lowercase(), guild, eps.start(wire.chain_id)).map_err(|f| crate::publish::says_of(&f))?;
        galeed_cli::v4::member_set(&logs, wire.chain_id, guild)
    });
    match members {
        Ok((who, _)) => guild_now_of(data, acct, wire, pointer, &who, others),
        Err(why) => GuildReading { who: Vec::new(), profiles: Vec::new(), got: Err(why), known: Default::default() },
    }
}

pub fn guild_now_of(data: &std::path::Path, acct: &str, wire: &crate::publish::Wire, pointer: &str, who: &[String], others: &[crate::publish::Wire]) -> GuildReading {
    let chain = wire.chain_id;
    let chains = crate::panel::guild_chains(data, acct, chain);
    let (profiles, pool) = crate::quality::profiles_held(wire, pointer, who, &chains, others);
    let got = pool.map(|pool| {
        let mut facts = Vec::new();
        let mut unread = Vec::new();
        let mut finals: Vec<String> = Vec::new();
        for p in &profiles {
            let fin = p.final_addr();
            if finals.contains(&fin) {
                continue;
            }
            finals.push(fin);
            if !p.whole() {
                unread.push(p.listed.clone());
            }
            match &p.case.ledger {
                Some((entries, _)) => facts.extend(facts_on(&chains, &pool, &p.listed, entries, &p.seats, p.now)),
                None => {}
            }
        }
        (facts, unread)
    });
    let blocks = |c: u64| -> Vec<u64> { got.as_ref().map(|(f, _)| f.iter().filter(|x| x.chain == c).filter_map(|x| x.block).collect()).unwrap_or_default() };
    let mut known = crate::blocktime::settle_wire(data, acct, wire, &blocks(chain));
    for w in others {
        let there = blocks(w.chain_id);
        if !there.is_empty() {
            known.merge(crate::blocktime::settle_wire(data, acct, w, &there));
        }
    }
    GuildReading { who: who.to_vec(), profiles, got, known }
}

pub fn land_guild(s: &mut crate::state::Shell, acct: String, (r, profiles): (GuildReading, crate::quality::Counted)) {
    s.moments.merge(r.known);
    if r.got.is_ok() {
        s.quality.profiles = crate::quality::landed(&s.quality.profiles, profiles);
    }
    match r.got {
        Ok((facts, unread)) => {
            s.read_outcome = Some(true);
            s.figures = Desk { of: acct, facts: Some(facts), says: None, period: s.figures.period, unread };
        }
        Err(e) => {
            s.read_outcome = Some(false);
            if s.figures.of != acct {
                s.figures.facts = None;
                s.figures.unread.clear();
            }
            s.figures.says = Some(e);
            s.figures.of = acct;
        }
    }
}

pub fn read_judge(s: &mut crate::state::Shell, ctx: Option<&dyn crate::work::Window>, pressed: bool) {
    let Ok(Some((acct, me, wire, entries, pointers, seats))) = judge_inputs(s) else { return };
    let unread = short_of(s, &me);
    let data = s.data.clone();
    crate::desk_action::read(s, ctx, pressed, crate::desk_task::Read::GuildFigures, move || {
        let (got, known) = judge_now(&data, &acct, &me, &wire, &entries, &pointers, &seats);
        Box::new(move |s: &mut crate::state::Shell| land_judge(s, acct, got, unread, known))
    });
}

type JudgeInputs = (String, String, crate::publish::Wire, Vec<Vec<u8>>, Vec<String>, Vec<(Item, Seat)>);

pub fn judge_inputs(s: &crate::state::Shell) -> Result<Option<JudgeInputs>, String> {
    let Some(me) = s.key().map(str::to_string) else { return Ok(None) };
    let acct = s.account().unwrap_or_else(|| me.clone());
    let Some(Ok(rows)) = s.ledger.as_ref().map(crate::ledger::Read::rows) else { return Ok(None) };
    if !s.cases_read {
        return Err(s.chain_says.clone().unwrap_or_else(|| crate::publish::CHAIN_UNREAD.to_string()));
    }
    let entries: Vec<Vec<u8>> = rows.iter().map(|r| r.bytes.clone()).collect();
    let versions = crate::amanah::versions(rows);
    let pointers: Vec<String> = crate::guild::memberships(&crate::amanah::following(&versions, rows)).into_iter().map(|m| m.pointer).collect();
    let (seats, items) = crate::deskcore::cases::seats_read(s);
    let seats: Vec<(Item, Seat)> = items.into_iter().zip(seats).collect();
    let wire = crate::endpoints::given(&s.data, &acct, &s.wire);
    Ok(Some((acct, me, wire, entries, pointers, seats)))
}

pub fn short_of(s: &crate::state::Shell, me: &str) -> Vec<String> {
    if crate::deskcore::cases::whole(s) { Vec::new() } else { vec![me.to_string()] }
}

pub fn drop_short(s: &mut crate::state::Shell) {
    if s.seat == crate::state::SEATS[0] && !s.figures.unread.is_empty() {
        s.figures.facts = None;
        s.figures.unread.clear();
    }
}

pub fn judge_now(data: &std::path::Path, acct: &str, me: &str, wire: &crate::publish::Wire, entries: &[Vec<u8>], pointers: &[String], seats: &[(Item, Seat)]) -> (Result<Vec<Fact>, String>, crate::blocktime::Known) {
    let set = crate::panel::guild_chains(data, acct, wire.chain_id);
    let copies = crate::quality::copies_of(entries);
    let of = |pointer: &String| -> Result<Vec<Fact>, String> {
        let w = crate::publish::guild_wire(data, acct, pointer, wire);
        let (net, eps) = crate::publish::Line::Wire(&w).open(w.chain_id)?;
        let pool = galeed_cli::v7::Pool::read_held(&net, &eps, w.chain_id, &w.registry, pointer, &copies).map_err(|face| crate::publish::says_of(&face))?;
        let now = crate::chaintime::ChainNow::reach(&net.wire, &eps, w.chain_id).0.map(crate::chaintime::ChainNow::secs);
        Ok(facts_on(&set, &pool, me, entries, seats, now).into_iter().filter(|f| f.pointer == *pointer).collect())
    };
    let got: Result<Vec<Vec<Fact>>, String> = pointers.iter().map(of).collect();
    let got = got.map(|all| all.into_iter().flatten().collect::<Vec<Fact>>());
    let mut known = crate::blocktime::known(data, acct);
    for c in &set {
        let blocks: Vec<u64> = got.as_ref().map(|f| f.iter().filter(|x| x.chain == *c).filter_map(|x| x.block).collect()).unwrap_or_default();
        if !blocks.is_empty() {
            let w = if *c == wire.chain_id { wire.clone() } else { crate::endpoints::read_line(data, acct, *c) };
            known.merge(crate::blocktime::settle_wire(data, acct, &w, &blocks));
        }
    }
    (got, known)
}

pub fn land_judge(s: &mut crate::state::Shell, acct: String, got: Result<Vec<Fact>, String>, unread: Vec<String>, known: crate::blocktime::Known) {
    s.moments.merge(known);
    match got {
        Ok(facts) => s.figures = Desk { of: acct, facts: Some(facts), says: None, period: s.figures.period, unread },
        Err(e) => {
            if s.figures.of != acct {
                s.figures.facts = None;
                s.figures.unread.clear();
            }
            s.figures.says = Some(e);
            s.figures.of = acct;
        }
    }
}

pub fn moment(s: &crate::state::Shell, chain: u64, f: &Fact) -> Option<u64> {
    f.block.and_then(|b| s.moments.of(chain, b)).map(|m| m.secs)
}

pub fn of_period<'a>(s: &crate::state::Shell, facts: &'a [Fact], period: usize) -> Vec<&'a Fact> {
    let now = crate::deskcore::now();
    let start = Period::ALL.get(period).copied().unwrap_or(Period::All).start(s.zone(), now);
    facts.iter().filter(|f| in_period(moment(s, f.chain, f), start)).collect()
}

pub fn tally_members(t: &Tally) -> Vec<(&'static str, galeed::json::Value)> {
    use galeed::json::Value;
    use galeed_cli::names as n;
    let count = |x: usize| Value::Int(x as u64);
    let mut by_token: Vec<(String, u128, u128)> = Vec::new();
    for (_, token, standby, litigation) in &t.money {
        match by_token.iter_mut().find(|(x, _, _)| x == token) {
            Some(x) => (x.1, x.2) = (x.1.saturating_add(*standby), x.2.saturating_add(*litigation)),
            None => by_token.push((token.clone(), *standby, *litigation)),
        }
    }
    let money = by_token
        .iter()
        .map(|(token, standby, litigation)| Value::Obj(vec![(n::K_LITIGATION.to_string(), Value::Str(litigation.to_string())), (n::K_STANDBY.to_string(), Value::Str(standby.to_string())), (n::K_TOKEN.to_string(), Value::Str(token.clone()))]))
        .collect();
    vec![
        (n::K_DISPUTED, count(t.disputed)),
        (n::K_ENDED, count(t.ended)),
        (n::K_FEES_UNREAD, count(t.fees_unread)),
        (n::K_IN_FLIGHT, count(t.in_flight)),
        (n::K_OFFERED, count(t.offered)),
        (n::K_MONEY, Value::Arr(money)),
        (n::K_RULED, count(t.ruled)),
        (n::K_SEATED, count(t.seated)),
    ]
}

pub fn fact_face(f: &Fact) -> galeed::json::Value {
    use galeed::json::Value;
    use galeed_cli::names as n;
    let fee = |x: Option<u128>| x.map_or(Value::Null, |v| Value::Str(v.to_string()));
    let mut m = vec![
        (n::K_AMOUNT.to_string(), f.amount.value().map_or(Value::Null, |a| Value::Str(a.to_string()))),
        (n::K_CASE_ID.to_string(), Value::Str(f.case_id.clone())),
        (n::K_CONTRACT.to_string(), Value::Str(f.venue.clone())),
        (n::K_SEAT.to_string(), Value::Int(f.seat)),
        (n::K_STATE_NAME.to_string(), Value::Str(f.state_name.clone())),
        (n::K_TOKEN.to_string(), Value::Str(f.token.clone())),
    ];
    if let Some(fees) = f.fees {
        m.push((n::K_LITIGATION.to_string(), if fees.unread { Value::Null } else { fee(fees.litigation) }));
        m.push((n::K_STANDBY.to_string(), if fees.unread { Value::Null } else { fee(fees.standby) }));
    }
    m.sort_by(|a, b| a.0.cmp(&b.0));
    Value::Obj(m)
}

pub fn in_span(moment: Option<u64>, from: Option<u64>, to: Option<u64>) -> bool {
    match (from, to, moment) {
        (None, None, _) => true,
        (_, _, None) => false,
        (f, t, Some(m)) => f.is_none_or(|f| m >= f) && t.is_none_or(|t| m <= t),
    }
}

pub fn of_member<'a, 'b>(facts: &'b [&'a Fact], member: &'b str) -> impl Iterator<Item = &'a Fact> + 'b {
    facts.iter().copied().filter(move |f| f.member.eq_ignore_ascii_case(member))
}

pub fn member_face(member: &str, facts: &[&Fact]) -> galeed::json::Value {
    use galeed::json::Value;
    use galeed_cli::names as n;
    let mine: Vec<&Fact> = of_member(facts, member).collect();
    let mut m: Vec<(String, Value)> = tally_members(&tally(mine.iter().copied())).into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    m.push((n::K_JUDGE.to_string(), Value::Str(member.to_ascii_lowercase())));
    m.push((n::K_ROWS.to_string(), Value::Arr(mine.iter().map(|f| fact_face(f)).collect())));
    m.sort_by(|a, b| a.0.cmp(&b.0));
    Value::Obj(m)
}

#[allow(clippy::too_many_arguments)]
pub fn command_line(data: &std::path::Path, acct: &str, wire: &crate::publish::Wire, pointer: &str, who: &[String], from: Option<u64>, to: Option<u64>) -> Result<Vec<(&'static str, galeed::json::Value)>, String> {
    use galeed::json::Value;
    use galeed_cli::names as n;
    let r = guild_now_of(data, acct, wire, pointer, who, &[]);
    let (facts, unread) = r.got?;
    let chain = wire.chain_id;
    let moment = |f: &Fact| f.block.and_then(|b| r.known.of(chain, b)).map(|m| m.secs);
    let kept: Vec<&Fact> = facts.iter().filter(|f| in_span(moment(f), from, to)).collect();
    let bounded = from.is_some() || to.is_some();
    let moment_unread = if bounded { facts.iter().filter(|f| moment(f).is_none()).count() } else { 0 };
    let one_node = wire.endpoint.split(crate::endpoints::SEP).filter(|e| !e.trim().is_empty()).count() <= 1;
    let start = if one_node { galeed_chain::consensus::SOURCING_SINGLE } else { galeed_chain::consensus::SOURCING_AGREED };
    let reads: Vec<&'static str> = kept.iter().filter_map(|f| f.fees.and_then(|x| x.sourcing)).collect();
    let sourcing = (!reads.is_empty()).then(|| reads.into_iter().fold(start, galeed_venue::read::weaker));
    let total: Vec<(String, Value)> = tally_members(&tally(kept.iter().copied())).into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    let mut out = vec![
        (n::K_GUILD, Value::Str(pointer.to_string())),
        (n::K_MEMBERS, Value::Arr(who.iter().map(|m| member_face(m, &kept)).collect())),
        (n::K_MOMENT_UNREAD, Value::Int(moment_unread as u64)),
        (n::K_TOTAL, Value::Obj(total)),
        (n::K_UNREAD_MEMBERS, Value::Arr(unread.into_iter().map(Value::Str).collect())),
    ];
    if let Some(x) = sourcing {
        out.push((n::K_SOURCING, Value::Str(x.to_string())));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_judges_income_waits_for_the_cases_it_is_read_over() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0u8; 16], "judge");
        let mut s = crate::state::Shell::new(d);
        s.opened();
        s.set_current(&me).unwrap();
        s.read_ledger();
        assert_eq!(s.ledger.as_ref().map(|r| r.rows().is_ok()), Some(true), "场:本席账本读得成");
        s.cases_read = false;
        s.chain_says = Some("chain-read".into());
        assert_eq!(judge_inputs(&s).err().as_deref(), Some("chain-read"), "案件没读成,说那一读的拒名");
        s.chain_says = None;
        assert_eq!(judge_inputs(&s).err().as_deref(), Some(crate::publish::CHAIN_UNREAD), "没读成而没说,照案件读不出");
        s.cases_read = true;
        assert!(judge_inputs(&s).is_ok_and(|i| i.is_some()), "读成了才算收入");
    }

    fn fact(state: &str, token: &str, fees: Option<Fees>) -> Fact {
        Fact { state_name: state.into(), token: token.into(), fees, ..Fact::default() }
    }

    #[test]
    fn a_case_drawn_again_is_one_case_and_stands_where_its_last_seat_does() {
        let read = |s, l| Some(Fees { standby: Some(s), litigation: Some(l), unread: false, sourcing: None });
        let seat = |case: &str, venue: &str, seat: u64, state: &str, fees| Fact { case_id: case.into(), venue: venue.into(), seat, ..fact(state, "0xa", fees) };
        let t = tally(&[seat("0xc1", "0xv", 1, "ruled", read(5, 2)), seat("0xC1", "0xV", 0, "resigned", read(1, 0)), seat("0xc1", "0xw", 0, "disputed", read(0, 0))]);
        assert_eq!(t.cases, Cases { all: 2, disputed: 1, ruled: 1, ..Cases::default() }, "victim: a guild told it has three cases where it has two; a case at another venue is its own");
        assert_eq!((t.seated, t.ended, t.standby()), (3, 1, vec![(0, "0xa".to_string(), Raw::units(6))]), "seats and fees go on by the seat");
    }

    #[test]
    fn every_seat_counts_its_two_credited_fields_whatever_its_state() {
        let read = |s, l| Some(Fees { standby: Some(s), litigation: Some(l), unread: false, sourcing: None });
        let facts = vec![
            fact("seated", "0xa", read(1, 0)),
            fact("disputed", "0xa", read(2, 0)),
            fact("ruled", "0xa", read(10, 3)),
            fact("ruled", "0xb", read(7, 0)),
            fact("ruled", "0xa", Some(Fees { unread: true, ..Fees::default() })),
            fact("resigned", "0xa", read(0, 0)),
            fact("lapsed", "0xa", None),
            fact("closed", "0xa", Some(Fees { standby: Some(4), litigation: None, unread: false, sourcing: None })),
        ];
        let t = tally(&facts);
        assert_eq!((t.seated, t.in_flight, t.disputed, t.ruled, t.ended), (8, 1, 1, 3, 3));
        assert_eq!(t.money, vec![(0, "0xa".to_string(), 17, 3), (0, "0xb".to_string(), 7, 0)], "未裁结案的待命费也计");
        assert_eq!(t.fees_unread, 3, "读不全的三席另说");
        let mut seat = Seat::default();
        seat.standby_credited = Raw::of("0x9");
        assert_eq!(credited(&seat), Fees { standby: Some(9), litigation: None, unread: true, sourcing: None });
        seat.sourcing = Some(galeed_chain::consensus::SOURCING_SINGLE);
        assert_eq!(credited(&seat).sourcing, Some(galeed_chain::consensus::SOURCING_SINGLE));
        assert_eq!(credited(&Seat { sourcing: Some(galeed_chain::consensus::SOURCING_SINGLE), ..Seat::default() }).sourcing, None, "nothing read, nothing said");
    }

    #[test]
    fn an_unread_moment_is_in_no_period() {
        assert!(in_period(None, None));
        assert!(!in_period(None, Some(100)));
        assert!(in_period(Some(100), Some(100)));
        assert!(!in_period(Some(99), Some(100)));
    }

    #[test]
    fn the_command_line_span_keeps_seats_by_their_moment() {
        assert!(in_span(None, None, None));
        assert!(in_span(Some(5), None, None));
        assert!(!in_span(None, Some(1), None));
        assert!(!in_span(None, None, Some(9)));
        assert!(in_span(Some(5), Some(5), Some(5)));
        assert!(!in_span(Some(4), Some(5), None));
        assert!(!in_span(Some(6), None, Some(5)));
    }

    #[test]
    fn an_offer_nobody_took_up_is_not_in_hand_and_one_past_its_time_is_over() {
        let seat = |case: &str, state: &str, offered: bool, lapsed: bool| Fact { case_id: case.into(), offered, lapsed, ..fact(state, "0xa", None) };
        let t = tally(&[seat("0xc1", "seated", true, false), seat("0xc2", "seated", true, true), seat("0xc3", "seated", false, false), seat("0xc4", "seated", false, true)]);
        assert_eq!(t.cases, Cases { all: 4, offered: 1, in_flight: 2, ended: 1, ..Cases::default() }, "victim: a guild told a case is in hand that no judge has taken up, while its own list says it is an offer");
        assert_eq!((t.offered, t.in_flight, t.ended), (2, 4, 0), "by the seat, the law's own states: in flight whoever took it up or not, and how many of them nobody did");
    }

    #[test]
    fn a_state_outside_the_six_is_ended() {
        assert_eq!(class_of("nonsense"), Class::Ended);
        assert_eq!(class_of("seated"), Class::InFlight);
    }
}
