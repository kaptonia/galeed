use crate::doc::{Client, Dues, DuesTo, Referral, ReferralTo, Segment, Share, DAY};
use crate::num;
use crate::publisher::{Consented, Kind, Placed, Position, Publisher};
use galeed::literals::SPLIT_CODE_HASH;
use galeed_roster::ZERO;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    pub contract: String,
    pub code_hash: String,
    pub judge: String,
    pub amanah_hash: String,
    pub parties: Vec<String>,
    pub standby_credited: String,
    pub ruling_credited: String,
    pub block_number: u64,
    pub block_timestamp: u64,
    pub accepted: u64,
    pub payout: Option<String>,
    pub others: Vec<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Split {
    pub code_hash: Option<String>,
    pub fixed: Option<Vec<Share>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Destination {
    Address(String),
    Table(Vec<Share>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cover {
    Referral { note: Placed<Client>, named: Box<Placed<Referral>>, in_force: Box<Placed<Referral>>, segment: usize, bps: u64, destinations: Vec<Destination> },
    Dues { declaration: Placed<Dues>, destination: Destination },
}

impl Cover {
    pub fn bps(&self) -> u64 {
        match self {
            Cover::Referral { bps, .. } => *bps,
            Cover::Dues { declaration, .. } => declaration.doc.bps,
        }
    }

    pub fn destinations(&self) -> &[Destination] {
        match self {
            Cover::Referral { destinations, .. } => destinations,
            Cover::Dues { destination, .. } => std::slice::from_ref(destination),
        }
    }

    pub fn named(&self) -> (&str, &Position) {
        match self {
            Cover::Referral { named, .. } => (&named.id, &named.position),
            Cover::Dues { declaration, .. } => (&declaration.id, &declaration.position),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    Broken,
    NotAsDeclared,
    Undetermined,
    Pending,
    Declared,
    OutOfScope,
}

impl Verdict {
    pub const WORST_FIRST: [Verdict; 6] = [Verdict::Broken, Verdict::NotAsDeclared, Verdict::Undetermined, Verdict::Pending, Verdict::Declared, Verdict::OutOfScope];

    pub const fn word(self) -> &'static str {
        match self {
            Verdict::Broken => "broken",
            Verdict::NotAsDeclared => "not-as-declared",
            Verdict::Undetermined => "undetermined",
            Verdict::Pending => "pending",
            Verdict::Declared => "registered-as-declared",
            Verdict::OutOfScope => "out-of-scope",
        }
    }

    pub fn of_word(w: &str) -> Option<Verdict> {
        Verdict::WORST_FIRST.into_iter().find(|v| v.word() == w)
    }
}

pub fn overall(verdicts: impl IntoIterator<Item = Verdict>) -> Verdict {
    verdicts.into_iter().min().unwrap_or(Verdict::OutOfScope)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    PayoutUnread,
    SplitUnread,
    SplitAbsent,
    NotAccepted,
    EarlierSeat,
}

impl Reason {
    pub const ALL: [Reason; 5] = [Reason::PayoutUnread, Reason::SplitUnread, Reason::SplitAbsent, Reason::NotAccepted, Reason::EarlierSeat];

    pub const fn word(self) -> &'static str {
        match self {
            Reason::PayoutUnread => "PAYOUT_UNREAD",
            Reason::SplitUnread => "SPLIT_UNREAD",
            Reason::SplitAbsent => "SPLIT_ABSENT",
            Reason::NotAccepted => "NOT_ACCEPTED",
            Reason::EarlierSeat => "EARLIER_SEAT",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub verdict: Verdict,
    pub reason: Option<Reason>,
    pub cover: Option<Cover>,
    pub credited: String,
}

impl Answer {
    pub fn due(&self) -> Option<String> {
        self.cover.as_ref().map(|c| num::part(&self.credited, c.bps()))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lines {
    standing: BTreeMap<String, (Position, u64)>,
    next: BTreeMap<String, String>,
}

impl Lines {
    pub fn of(p: &Publisher) -> Lines {
        let on: Vec<&Placed<Referral>> = p.declarations.iter().filter(|d| d.doc.chain_id == p.chain).collect();
        let mut out = Lines::default();
        let mut work: Vec<&Placed<Referral>> = on.iter().copied().filter(|d| d.doc.replaces.is_none()).collect();
        for d in &work {
            out.standing.insert(d.id.clone(), (d.position.clone(), d.time));
        }
        while let Some(v) = work.pop() {
            let stood = out.standing[&v.id].0.clone();
            let best = on.iter().filter(|d| d.doc.replaces.as_ref() == Some(&v.id) && stood < d.position).filter_map(|d| consented(p.kind, &p.consents, v, d).map(|(at, time)| (at, time, *d))).min_by(|a, b| a.0.cmp(&b.0));
            if let Some((at, time, d)) = best {
                out.standing.insert(d.id.clone(), (at, time));
                out.next.insert(v.id.clone(), d.id.clone());
                work.push(d);
            }
        }
        out
    }

    pub fn stands(&self, id: &str) -> Option<&(Position, u64)> {
        self.standing.get(id)
    }

    pub fn replaced_by(&self, id: &str) -> Option<&str> {
        self.next.get(id).map(String::as_str)
    }

    pub fn line(&self, id: &str) -> Vec<String> {
        let mut root = id;
        while let Some(up) = self.next.iter().find(|(_, n)| n.as_str() == root).map(|(u, _)| u.as_str()) {
            root = up;
        }
        self.from(root)
    }

    fn from(&self, id: &str) -> Vec<String> {
        let mut out = vec![id.to_string()];
        while let Some(n) = out.last().and_then(|l| self.next.get(l)) {
            out.push(n.clone());
        }
        out
    }
}

fn consented(kind: Kind, consents: &[Consented], v: &Placed<Referral>, d: &Placed<Referral>) -> Option<(Position, u64)> {
    let first = consents.iter().filter(|c| c.broker == v.doc.broker && c.replaces == v.id && c.by == d.id).min_by_key(|c| c.at)?;
    let (block, second, third) = d.position.clone();
    Some(match kind {
        Kind::Guild if (block, second) > first.at => (d.position.clone(), d.time),
        Kind::Guild => ((first.at.0, first.at.1, String::new()), first.time),
        Kind::Judge => ((block.max(first.at.0), second, third), if block >= first.at.0 { d.time } else { first.time }),
    })
}


pub fn segment(schedule: &[Segment], noted: u64, until: Option<u64>, seated: u64) -> Option<usize> {
    let mut end = noted;
    for (i, s) in schedule.iter().enumerate() {
        let Some(days) = s.days else { return Some(i) };
        end += days * DAY;
        if seated < end {
            return Some(i);
        }
    }
    until.filter(|u| seated <= *u).map(|_| schedule.len() - 1)
}

pub fn runs_until(schedule: &[Segment], noted: u64, until: Option<u64>) -> Option<u64> {
    let days: u64 = schedule.iter().map(|s| s.days).sum::<Option<u64>>()?;
    let last = noted + days * DAY - 1;
    Some(until.map_or(last, |u| u.max(last)))
}

fn share_at(d: &Referral, i: usize) -> u64 {
    d.schedule[i].bps
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Running {
    pub note: String,
    pub client: String,
    pub broker: String,
    pub declaration: String,
    pub segment: usize,
    pub bps: u64,
    pub segment_ends: Option<u64>,
    pub ends: Option<u64>,
}

pub const AFTER_ALL: u64 = u64::MAX;

pub fn running(p: &Publisher, lines: &Lines, n: &Placed<Client>, now: u64, before: u64) -> Option<Running> {
    let v = attached(p, lines, n)?;
    let w = in_force(p, lines, n, v, before);
    let segment = segment(&w.doc.schedule, n.time, n.doc.until, now)?;
    let ends = runs_until(&w.doc.schedule, n.time, n.doc.until);
    let boundary = w.doc.schedule[..=segment].iter().map(|s| s.days).sum::<Option<u64>>().map(|d| n.time + d * DAY - 1);
    Some(Running { note: n.id.clone(), client: n.doc.client.clone(), broker: w.doc.broker.clone(), declaration: w.id.clone(), segment, bps: share_at(&w.doc, segment), segment_ends: if segment + 1 == w.doc.schedule.len() { ends } else { boundary }, ends })
}

pub fn running_now(p: &Publisher, lines: &Lines, now: u64) -> Vec<Running> {
    let mut notes: Vec<&Placed<Client>> = p.notes.iter().collect();
    notes.sort_by(|a, b| a.position.cmp(&b.position));
    notes.into_iter().filter_map(|n| running(p, lines, n, now, AFTER_ALL)).collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    pub client: String,
    pub before: Running,
    pub after: Option<Running>,
}

pub enum Next<'a> {
    Placed(&'a str),
    Draft(&'a Referral),
}

pub fn once_replaced(p: &Publisher, old: &str, next: Next, now: u64) -> Vec<Moved> {
    let lines = Lines::of(p);
    let Some(v) = p.declarations.iter().find(|d| d.id == old).filter(|_| lines.stands(old).is_some() && lines.replaced_by(old).is_none()) else { return Vec::new() };
    let mut then = p.clone();
    let by = match next {
        Next::Placed(id) => id.to_string(),
        Next::Draft(d) => {
            let id = format!("0x{}", "ff".repeat(32));
            then.declarations.push(Placed { id: id.clone(), position: (AFTER_ALL - 2, 0, id.clone()), time: now, doc: Referral { replaces: Some(old.to_string()), ..d.clone() } });
            id
        }
    };
    then.consents.push(Consented { broker: v.doc.broker.clone(), replaces: old.to_string(), by, at: (AFTER_ALL - 1, 0), time: now });
    let after = Lines::of(&then);
    let line = lines.line(old);
    let mut notes: Vec<&Placed<Client>> = p.notes.iter().filter(|n| line.contains(&n.doc.declaration)).collect();
    notes.sort_by(|a, b| a.position.cmp(&b.position));
    let mut out: Vec<Moved> = Vec::new();
    for n in &notes {
        if out.iter().any(|m| m.client == n.doc.client) {
            continue;
        }
        let Some(before) = running(p, &lines, n, now, AFTER_ALL) else { continue };
        let kept = notes.iter().filter(|x| x.doc.client == n.doc.client).find_map(|x| running(&then, &after, x, now, AFTER_ALL));
        out.push(Moved { client: n.doc.client.clone(), before, after: kept });
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Standing,
    NotStarted,
    TermOver,
    Awaiting,
    Replaced,
    OtherChain,
    Dead(Dead),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dead {
    OriginalNotStanding,
    AnotherFirst,
    NoConsent,
}

pub fn state(p: &Publisher, lines: &Lines, d: &Placed<Referral>, now: u64) -> State {
    if d.doc.chain_id != p.chain {
        return State::OtherChain;
    }
    if lines.stands(&d.id).is_some() {
        return match (lines.replaced_by(&d.id), now) {
            (Some(_), _) => State::Replaced,
            (None, t) if t < d.doc.from => State::NotStarted,
            (None, t) if t > d.doc.until => State::TermOver,
            _ => State::Standing,
        };
    }
    let old = d.doc.replaces.as_deref().unwrap_or_default();
    if !lines.stands(old).is_some_and(|(at, _)| *at < d.position) {
        return State::Dead(Dead::OriginalNotStanding);
    }
    let broker = p.declarations.iter().find(|x| x.id == old).map(|x| x.doc.broker.as_str());
    match lines.replaced_by(old) {
        None => State::Awaiting,
        Some(_) if p.consents.iter().any(|c| Some(c.broker.as_str()) == broker && c.replaces == old && c.by == d.id) => State::Dead(Dead::AnotherFirst),
        Some(_) => State::Dead(Dead::NoConsent),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loose {
    NotStanding,
    Replaced,
    OutsideTerm,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Held {
    Live(Running),
    Behind(Running, Running),
    Ended,
    Loose(Loose),
}

pub fn held(p: &Publisher, lines: &Lines, n: &Placed<Client>, now: u64) -> Held {
    let Some(own) = running(p, lines, n, now, AFTER_ALL) else {
        if attached(p, lines, n).is_some() {
            return Held::Ended;
        }
        let named = p.declarations.iter().find(|d| d.id == n.doc.declaration);
        let standing = named.and_then(|d| lines.stands(&d.id)).is_some_and(|(at, _)| *at < n.position);
        let in_term = named.is_some_and(|d| (d.doc.from..=d.doc.until).contains(&n.time));
        return Held::Loose(match (standing, in_term) {
            (false, _) => Loose::NotStanding,
            (true, false) => Loose::OutsideTerm,
            (true, true) => Loose::Replaced,
        });
    };
    let earlier = p.notes.iter().filter(|o| o.doc.client == n.doc.client && o.position < n.position).filter_map(|o| running(p, lines, o, now, AFTER_ALL)).next();
    match earlier {
        Some(first) => Held::Behind(own, first),
        None => Held::Live(own),
    }
}

pub fn version_of<'a>(p: &'a Publisher, lines: &Lines, n: &Placed<Client>) -> Option<&'a Placed<Referral>> {
    attached(p, lines, n).map(|v| in_force(p, lines, n, v, AFTER_ALL))
}

pub fn destination(d: &Referral, i: usize) -> Destination {
    match &d.to {
        ReferralTo::Address(a) => Destination::Address(a.clone()),
        ReferralTo::Split { guild } => Destination::Table(std::iter::once(Share { payee: d.broker.clone(), bps: share_at(d, i) }).chain(guild.clone()).collect()),
    }
}

fn dues_destination(d: &Dues) -> Destination {
    match &d.to {
        DuesTo::Address(a) => Destination::Address(a.clone()),
        DuesTo::Split { payee } => Destination::Table(vec![Share { payee: payee.clone(), bps: d.bps }]),
    }
}

pub fn dues_current(p: &Publisher, before: Option<u64>) -> Option<&Placed<Option<Dues>>> {
    p.dues.iter().filter(|d| before.is_none_or(|b| d.position.0 < b)).max_by(|a, b| a.position.cmp(&b.position))
}


pub fn attached<'a>(p: &'a Publisher, lines: &Lines, n: &Placed<Client>) -> Option<&'a Placed<Referral>> {
    let v = p.declarations.iter().find(|d| d.id == n.doc.declaration)?;
    let (stood, _) = lines.stands(&v.id)?;
    let kept = lines.replaced_by(&v.id).and_then(|by| lines.stands(by)).is_none_or(|(at, _)| n.position < *at);
    (*stood < n.position && kept && (v.doc.from..=v.doc.until).contains(&n.time)).then_some(v)
}

pub fn in_force<'a>(p: &'a Publisher, lines: &Lines, n: &Placed<Client>, v: &'a Placed<Referral>, before: u64) -> &'a Placed<Referral> {
    let mut w = v;
    for id in lines.from(&v.id).into_iter().skip(1) {
        let Some((_, time)) = lines.stands(&id).filter(|(at, _)| at.0 < before) else { break };
        if segment(&w.doc.schedule, n.time, n.doc.until, *time).is_none() {
            break;
        }
        let Some(x) = p.declarations.iter().find(|d| d.id == id) else { break };
        w = x;
    }
    w
}

fn referral_cover(p: &Publisher, seat: &Seat) -> Option<Cover> {
    let lines = Lines::of(p);
    let mut notes: Vec<&Placed<Client>> = p.notes.iter().filter(|n| n.position.0 < seat.block_number && seat.parties.contains(&n.doc.client) && seat.block_timestamp >= n.time).collect();
    notes.sort_by(|a, b| a.position.cmp(&b.position));
    notes.into_iter().find_map(|n| {
        let v = attached(p, &lines, n)?;
        let w = in_force(p, &lines, n, v, seat.block_number);
        let at = |d: &Referral| segment(&d.schedule, n.time, n.doc.until, seat.block_timestamp);
        let i = at(&w.doc)?;
        let destinations = lines.from(&w.id).iter().filter_map(|id| p.declarations.iter().find(|d| d.id == *id)).filter_map(|x| at(&x.doc).map(|j| destination(&x.doc, j))).collect();
        Some(Cover::Referral { note: n.clone(), named: Box::new(v.clone()), in_force: Box::new(w.clone()), segment: i, bps: share_at(&w.doc, i), destinations })
    })
}

fn dues_cover(p: &Publisher, seat: &Seat) -> Option<Cover> {
    if p.kind != Kind::Guild {
        return None;
    }
    let Placed { id, position, time, doc: Some(d) } = dues_current(p, Some(seat.block_number))? else { return None };
    (d.chain_id == p.chain && (d.from..=d.until).contains(&seat.block_timestamp)).then(|| Cover::Dues { declaration: Placed { id: id.clone(), position: position.clone(), time: *time, doc: d.clone() }, destination: dues_destination(d) })
}

pub fn cover(p: &Publisher, seat: &Seat) -> Option<Cover> {
    p.on_track(seat).then(|| referral_cover(p, seat).or_else(|| dues_cover(p, seat))).flatten()
}

pub fn verdict(p: &Publisher, seat: &Seat, split: &Split) -> Answer {
    let credited = num::sum(&seat.standby_credited, &seat.ruling_credited);
    let Some(cover) = cover(p, seat) else { return Answer { verdict: Verdict::OutOfScope, reason: None, cover: None, credited } };
    let (verdict, reason) = decide(&cover, seat, split);
    Answer { verdict, reason, cover: Some(cover), credited }
}

fn decide(cover: &Cover, seat: &Seat, split: &Split) -> (Verdict, Option<Reason>) {
    let undetermined = |r: Reason| (Verdict::Undetermined, Some(r));
    let Some(payout) = seat.payout.as_deref() else { return undetermined(Reason::PayoutUnread) };
    if payout == ZERO {
        return (Verdict::Pending, None);
    }
    let to = cover.destinations();
    if to.iter().any(|d| matches!(d, Destination::Address(a) if a == payout)) {
        return (Verdict::Declared, None);
    }
    if to.iter().any(|d| matches!(d, Destination::Table(_))) {
        match (&split.code_hash, &split.fixed) {
            (None, _) => return undetermined(Reason::SplitUnread),
            (Some(h), _) if h != SPLIT_CODE_HASH => return undetermined(Reason::SplitAbsent),
            (Some(_), None) => return undetermined(Reason::SplitUnread),
            (Some(_), Some(fixed)) if to.iter().any(|d| matches!(d, Destination::Table(t) if t == fixed)) => return (Verdict::Declared, None),
            _ => {}
        }
    }
    unmet(cover, seat)
}

fn unmet(cover: &Cover, seat: &Seat) -> (Verdict, Option<Reason>) {
    if seat.accepted == 0 {
        return (Verdict::Undetermined, Some(Reason::NotAccepted));
    }
    if seat.others.iter().any(|b| *b <= seat.block_number) {
        return (Verdict::Undetermined, Some(Reason::EarlierSeat));
    }
    (word_for(cover), None)
}


fn word_for(cover: &Cover) -> Verdict {
    match cover {
        Cover::Referral { .. } => Verdict::Broken,
        Cover::Dues { .. } => Verdict::NotAsDeclared,
    }
}
