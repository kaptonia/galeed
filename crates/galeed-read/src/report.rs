use crate::reader::{twenty, Reader};
use crate::views::{self, View};
use crate::wire::{canon, list, obj, opt, s, Failed, Stop, Wire};
use galeed::audit;
use galeed::hexform;
use galeed::json::Value;
use galeed_anchor::split::{SplitCall, Terms, RELEASE_GAS_FLOOR};
use galeed_payout::check::{self, At, Case, Facts, GuildAsked, GuildRead, JudgeRead, Judged, Ledgers};
use galeed_payout::doc::{m, Body, Share, DAY};
use galeed_payout::law::{self, Cover, Destination, Held, Split, State, Verdict};
use galeed_payout::num;
use galeed_payout::publisher::Kind;
use galeed_payout::reads::{Docs, Item, Place, Seated, Sent};
use galeed_payout::{answer, harness};
use galeed_roster as ro;
use std::collections::{BTreeMap, BTreeSet};

pub const NOT_READ: &str = "notRead";
const SOON: u64 = 30 * DAY;
const BACK_MOST: u64 = 64;

#[derive(Clone, Debug)]
pub struct Token {
    pub address: String,
    pub symbol: String,
    pub decimals: u64,
}

#[derive(Clone, Debug)]
pub struct Table {
    pub chain: u64,
    pub registry: String,
    pub book: Option<String>,
    pub from: u64,
    pub tokens: Vec<Token>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Who {
    pub guild: bool,
    pub address: String,
}

pub struct Query {
    pub table: Table,
    pub publishers: Vec<Who>,
    pub broker: Option<String>,
    pub cases: Vec<String>,
    pub only_these: bool,
    pub entries: BTreeMap<String, Vec<u8>>,
    pub last: Option<Value>,
    pub block: Option<u64>,
    pub all_cases: bool,
}

pub fn address(v: Option<&Value>) -> Option<String> {
    v?.as_str().map(str::to_ascii_lowercase).filter(|a| hexform::is_hex20(a) && a != ro::ZERO)
}

fn rows<T>(v: &Value, k: &str, read: impl Fn(&Value) -> Option<T>) -> Option<Vec<T>> {
    match v.get(k) {
        None | Some(Value::Null) => Some(Vec::new()),
        Some(x) => x.as_arr()?.iter().map(read).collect(),
    }
}

fn some<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    v.get(k).filter(|x| **x != Value::Null)
}

fn flag(v: &Value, k: &str) -> bool {
    v.get(k) == Some(&Value::Bool(true))
}

impl Table {
    pub fn of(q: &Value) -> Option<Table> {
        let (chain, t) = (q.get("chainId")?.as_int()?, q.get("table")?);
        let token = |x: &Value| Some(Token { address: address(x.get("address"))?, symbol: x.get("symbol")?.as_str()?.to_string(), decimals: x.get("decimals")?.as_int()? });
        let book = match some(t, "book") {
            Some(b) => Some(address(Some(b))?),
            None => galeed::literals::succession_book(chain).map(|b| b.to_ascii_lowercase()),
        };
        Some(Table { chain, registry: address(t.get("registry"))?, book, from: t.get("fromBlock")?.as_int()?, tokens: rows(t, "tokens", token)? })
    }

    pub fn reader<'a>(&self, wire: &'a Wire, block: u64, entries: &'a BTreeMap<String, Vec<u8>>) -> Reader<'a> {
        Reader { wire, place: Place { chain: self.chain, registry: self.registry.clone(), book: self.book.clone(), block }, from: self.from, entries }
    }
}

impl Who {
    pub fn of(v: &Value) -> Option<Who> {
        let guild = match v.get("role")?.as_str()? {
            "guild" => true,
            "judge" => false,
            _ => return None,
        };
        Some(Who { guild, address: address(v.get("address"))? })
    }
}

impl Query {
    pub fn of(v: &Value) -> Option<Query> {
        let entry = |x: &Value| galeed_payout::reads::bytes_of(x).map(|b| (hexform::encode(&galeed::cryptox::sha256(&b)), b));
        let broker = match some(v, "broker") {
            Some(b) => Some(address(Some(b))?),
            None => None,
        };
        let mut publishers = rows(v, "publishers", Who::of)?;
        publishers.sort();
        publishers.dedup();
        Some(Query {
            table: Table::of(v)?,
            publishers,
            broker,
            cases: rows(v, "cases", |x| address(x.get("contract")))?,
            only_these: flag(v, "onlyThese"),
            entries: rows(v, "ledgerEntries", entry)?.into_iter().collect(),
            last: match some(v, "last") {
                Some(x) => Some(galeed::json::read_open(x.as_str()?.as_bytes())?),
                None => None,
            },
            block: match some(v, "block") {
                Some(b) => Some(b.as_int()?),
                None => None,
            },
            all_cases: flag(v, "allCases"),
        })
    }
}

#[derive(Clone, Debug)]
pub struct Basis {
    pub block: u64,
    pub hash: String,
    pub time: u64,
    pub settled: bool,
}

pub fn basis(wire: &Wire, asked: Option<u64>) -> Result<Basis, Stop> {
    let head = wire.head()?;
    let mut at = asked.unwrap_or(head.saturating_sub(1)).min(head);
    let mut left = if asked.is_some() { 0 } else { BACK_MOST };
    loop {
        let (hash, time) = wire.block(at)?;
        let settled = at < head && wire.block(at + 1)?.1 > time;
        if settled || left == 0 || at == 0 {
            return Ok(Basis { block: at, hash, time, settled });
        }
        (at, left) = (at - 1, left - 1);
    }
}

pub fn basis_face(t: &Table, b: &Basis, wire: &Wire) -> Value {
    obj(vec![("block", Value::Int(b.block)), ("blockHash", s(&b.hash)), ("blockTime", Value::Int(b.time)), ("book", opt(t.book.as_deref(), s)), ("chainId", Value::Int(t.chain)), ("registry", s(&t.registry)), ("settled", Value::Bool(b.settled)), ("sources", wire.sources())])
}

pub enum Papers {
    Guild(Box<GuildAsked>),
    Judge { keys: BTreeSet<String>, read: Option<Box<JudgeRead>> },
}

pub struct Publishing {
    pub who: Who,
    pub view: View,
    pub papers: Papers,
}

pub fn publishing(r: &Reader, who: &Who, sent: &[Sent]) -> Result<Publishing, Stop> {
    if who.guild {
        let g = check::ask_guild(r, &who.address)?;
        return Ok(Publishing { who: who.clone(), view: View::guild(&who.address, &g.read), papers: Papers::Guild(Box::new(g)) });
    }
    let keys = check::judge_keys(r, &who.address, sent)?;
    let read = match check::entry_of_key(sent, &who.address) {
        Some(id) => Some(Box::new(check::read_judge(r, &check::walk(r, id, sent)?.root, sent)?)),
        None => None,
    };
    let view = read.as_deref().map_or_else(|| View::nothing(&who.address, Kind::Judge, r.place.chain), |x| View::judge(&who.address, x));
    Ok(Publishing { who: who.clone(), view, papers: Papers::Judge { keys, read } })
}

fn dated_logs(g: &GuildRead) -> Value {
    let int = Value::Int;
    let at = |b: u64, i: u64| vec![(ro::harness::F_BLOCK_NUMBER, int(b)), (ro::harness::F_LOG_INDEX, int(i))];
    let logs = &g.dated.logs;
    let publication = |p: &ro::Publication| {
        let time = g.dated.times.get(&(p.block_number, p.log_index)).copied().unwrap_or(0);
        obj([at(p.block_number, p.log_index), vec![(harness::F_BLOCK_TIMESTAMP, int(time)), ("document", s(&hexform::encode(&p.document))), ("emitter", s(&p.emitter)), ("word", s(&p.word))]].concat())
    };
    obj(vec![
        ("accessions", list(&logs.accessions, |a| obj([at(a.block_number, a.log_index), vec![("emitter", s(&a.emitter)), ("holder", s(&a.holder)), ("root", s(&a.root))]].concat()))),
        ("declarations", list(&logs.declarations, |d| obj([at(d.block_number, d.log_index), vec![("emitter", s(&d.emitter)), ("to", s(&d.to))]].concat()))),
        (ro::harness::F_PUBLICATIONS, list(&logs.publications, publication)),
        ("statuses", Value::Arr(Vec::new())),
    ])
}

fn judge_input(i: &audit::Input) -> Value {
    let row = |r: &audit::Record| {
        let mut out = vec![("blockNumber", Value::Int(r.block_number)), ("blockTimestamp", Value::Int(r.block_timestamp)), ("chainId", Value::Int(r.chain_id)), ("hash", s(&r.hash)), ("sender", s(&r.sender)), ("tx", s(&r.tx)), ("verdict", s(r.verdict.as_str()))];
        out.extend(r.entry.as_deref().map(|b| ("entry", s(&hexform::encode(b)))));
        obj(out)
    };
    obj(vec![("anchors", list(&i.anchors, row)), ("basis", i.basis.clone()), ("root", s(&i.root))])
}

fn seat_input(f: &Facts) -> Value {
    let x = &f.seat;
    obj(vec![
        (harness::F_ACCEPTED, Value::Int(x.accepted)),
        (harness::F_AMANAH_HASH, s(&x.amanah_hash)),
        (ro::harness::F_BLOCK_NUMBER, Value::Int(x.block_number)),
        (harness::F_BLOCK_TIMESTAMP, Value::Int(x.block_timestamp)),
        (harness::F_CODE_HASH, s(&x.code_hash)),
        (harness::F_CONTRACT, s(&x.contract)),
        (harness::F_JUDGE, s(&x.judge)),
        (harness::F_OTHERS, list(&x.others, |b| Value::Int(*b))),
        (harness::F_PARTIES, list(&x.parties, |p| s(p))),
        (m::PAYOUT, opt(x.payout.as_deref(), s)),
        (harness::F_RULING, s(&x.ruling_credited)),
        (harness::F_STANDBY, s(&x.standby_credited)),
    ])
}

fn split_input(x: &Split) -> Value {
    let terms = opt(x.fixed.as_deref(), |rows| obj(vec![(harness::F_FIXED, views::shares(rows))]));
    obj(vec![(harness::F_CODE_HASH, opt(x.code_hash.as_deref(), s)), (harness::F_TERMS, terms)])
}

pub fn input(chain: u64, publisher: Value, logs: Value, j: &Judged) -> Value {
    obj(vec![(harness::F_CHAIN, Value::Int(chain)), (harness::F_LOGS, logs), (harness::F_PUBLISHER, publisher), (harness::F_SEAT, seat_input(&j.facts)), (harness::F_SPLIT, split_input(&j.split))])
}

pub fn key_of(contract: &str, at: &Seated) -> String {
    format!("{contract}:{}:{}", at.case(), at.seat)
}

pub struct Shown {
    pub publisher: usize,
    pub key: String,
    pub case: Case<Stop>,
    pub input: Option<Value>,
}

impl Shown {
    pub fn judged(&self) -> Option<&Judged> {
        self.case.got.as_ref().ok()
    }

    fn verdict(&self) -> Option<Verdict> {
        self.judged().map(|j| j.answer.verdict)
    }

    pub fn mine(&self, broker: Option<&str>) -> bool {
        matches!(self.judged().and_then(|j| j.answer.cover.as_ref()), Some(Cover::Referral { in_force, .. }) if Some(in_force.doc.broker.as_str()) == broker)
    }

    fn malformed(&self) -> bool {
        matches!(&self.case.got, Err(Stop::Unread(f)) if f.detail.iter().any(|(_, x)| x == audit::NO_LABEL))
    }
}

pub type Failures = Vec<(Failed, Vec<String>)>;

pub fn note(failures: &mut Failures, e: &Stop, case: Option<&str>) {
    let Some(f) = views::failed(e) else { return };
    match failures.iter_mut().find(|(x, _)| x == f) {
        Some((_, cases)) => cases.extend(case.map(str::to_string)),
        None => failures.push((f.clone(), case.map(str::to_string).into_iter().collect())),
    }
}

fn listing(r: &Reader, q: &Query, p: &Publishing) -> Result<BTreeMap<String, Vec<Seated>>, Stop> {
    let mut out: BTreeMap<String, Vec<Seated>> = BTreeMap::new();
    if !q.only_these {
        let keys: Vec<String> = match &p.papers {
            Papers::Judge { keys, .. } => keys.iter().cloned().collect(),
            Papers::Guild(g) => {
                let listed: Vec<String> = check::members(&g.read.dated).into_iter().collect();
                let records = r.records(&listed)?;
                listed.iter().flat_map(|k| ro::record_keys(&records, k)).collect::<BTreeSet<_>>().into_iter().collect()
            }
        };
        for (at, x) in r.seated_by(&keys, None)? {
            out.entry(at).or_default().push(x);
        }
    }
    for c in &q.cases {
        out.insert(c.clone(), r.seated_by(&[], Some(c))?.into_iter().map(|(_, x)| x).collect());
    }
    Ok(out)
}

pub fn cases_of(r: &Reader, q: &Query, n: usize, p: &Publishing, sent: &[Sent], failures: &mut Failures) -> Vec<Shown> {
    let found = match listing(r, q, p) {
        Ok(x) => x,
        Err(e) => {
            note(failures, &e, None);
            return Vec::new();
        }
    };
    let mut ledgers = Ledgers { sent, read: BTreeMap::new() };
    let mut out = Vec::new();
    for (contract, all) in &found {
        let code = match r.wire.code_hash(Item::Venue, contract, r.place.block) {
            Ok(Some(c)) => c,
            Ok(None) => continue,
            Err(e) => {
                note(failures, &e, None);
                continue;
            }
        };
        let at = At { contract, code: &code };
        let by_hand = q.cases.contains(contract);
        let rows = match &p.papers {
            Papers::Guild(g) => check::guild_cases(r, g, &at, all, &all.iter().collect::<Vec<_>>(), false),
            Papers::Judge { keys, .. } => check::judge_cases(r, &mut ledgers, &at, all, &all.iter().filter(|x| keys.contains(&x.judge)).collect::<Vec<_>>()),
        };
        for c in rows {
            let key = key_of(contract, &c.at);
            if let Err(e) = &c.got {
                note(failures, e, Some(&key));
            }
            let input = c.got.as_ref().ok().and_then(|j| match (&p.papers, &c.root) {
                (Papers::Guild(g), _) => Some(input(r.place.chain, obj(vec![(m::GUILD, s(j.under.as_deref().unwrap_or(&g.read.guild.first().address)))]), dated_logs(&g.read), j)),
                (Papers::Judge { .. }, Some(root)) => ledgers.read.get(root).map(|x| {
                    let logs = GuildRead { guild: galeed_payout::guild::Guild { keys: Vec::new() }, dated: x.dated.clone(), txs: BTreeMap::new() };
                    input(r.place.chain, obj(vec![(harness::F_JUDGE, judge_input(&x.input))]), dated_logs(&logs), j)
                }),
                _ => None,
            });
            let shown = Shown { publisher: n, key, case: c, input };
            if shown.verdict() != Some(Verdict::OutOfScope) || q.all_cases || by_hand {
                out.push(shown);
            }
        }
    }
    out
}

fn cover_face(c: &Cover) -> Value {
    answer::cover(c)
}

fn answer_face(x: &Shown) -> Value {
    match &x.case.got {
        Err(e) => views::failed(e).map_or(Value::Null, |f| views::unread_answer(f, &x.key)),
        Ok(j) => {
            let a = &j.answer;
            let mut out = vec![("ok", Value::Bool(true)), ("verdict", s(a.verdict.word()))];
            out.extend(a.reason.map(|x| ("reason", s(x.word()))));
            if let (Some(c), Some(due)) = (&a.cover, a.due()) {
                out.extend([("cover", cover_face(c)), ("credited", s(&a.credited)), ("due", s(&due))]);
            }
            obj(out)
        }
    }
}

fn registered_face(r: &Reader, j: &Judged) -> Value {
    let Some(to) = j.facts.seat.payout.as_deref().filter(|p| *p != ro::ZERO) else { return Value::Null };
    let code = r.wire.code(Item::Venue, to, r.place.block);
    let fixed = j.split.fixed.as_deref().filter(|x| !x.is_empty());
    obj(vec![("address", s(to)), ("fixed", opt(fixed, views::shares)), ("hasCode", code.map_or(Value::Null, |c| Value::Bool(!c.is_empty())))])
}

fn case_face(r: &Reader, q: &Query, all: &[Publishing], x: &Shown) -> Value {
    let j = x.judged();
    let p = &all[x.publisher];
    let f = j.map(|j| &j.facts);
    let seat = f.map(|f| &f.seat);
    let versions = j.and_then(|j| Some(views::versions(j.answer.cover.as_ref()?, &p.view, j.facts.seat.block_timestamp))).unwrap_or_default();
    let to = |(id, d): &(String, Destination)| match d {
        Destination::Address(a) => obj(vec![("address", s(a)), ("version", s(id))]),
        Destination::Table(rows) => obj(vec![("fixed", views::shares(rows)), ("version", s(id))]),
    };
    let mut out = vec![
        ("accepted", opt(seat.map(|x| x.accepted), Value::Int)),
        ("answer", answer_face(x)),
        ("caseId", s(&x.case.at.case())),
        ("contract", s(&x.case.contract)),
        ("covenant", opt(seat.map(|x| x.amanah_hash.as_str()), s)),
        ("destinations", list(&versions, to)),
        ("input", opt(x.input.as_ref(), |v| Value::Str(String::from_utf8(canon(v)).unwrap_or_default()))),
        ("judge", s(&x.case.at.judge)),
        ("key", s(&x.key)),
        ("mine", Value::Bool(x.mine(q.broker.as_deref()))),
        ("parties", opt(seat, |x| list(&x.parties, |p| s(p)))),
        ("registered", j.map_or(Value::Null, |j| registered_face(r, j))),
        ("seat", Value::Int(x.case.at.seat)),
        ("seated", opt(seat, |x| obj(vec![("block", Value::Int(x.block_number)), ("time", Value::Int(x.block_timestamp))]))),
        ("token", opt(f.map(|f| f.token.as_str()), s)),
    ];
    if let Some(j) = j.filter(|_| p.who.guild) {
        out.push(("onRoster", opt(j.on_roster, Value::Bool)));
        out.extend(j.under.as_deref().map(|u| ("under", s(u))));
    }
    out.extend(j.and_then(|j| views::registered_version(j, &versions)).map(|id| ("registeredVersion", s(&id))));
    obj(out)
}

struct SplitHeld {
    fixed: Vec<Share>,
    rest: String,
    cases: Vec<String>,
    tokens: BTreeMap<String, Amounts>,
}

#[derive(Default)]
struct Amounts {
    release: Option<String>,
    kept: Option<String>,
    paid: Option<String>,
}

fn part_for(rows: &[Share], rest: &str, who: &str, amount: &str) -> String {
    let own: u64 = rows.iter().filter(|x| x.payee == who).map(|x| x.bps).sum();
    let named = num::part(amount, own);
    if rest != who {
        return named;
    }
    let others = rows.iter().fold(num::ZERO.to_string(), |a, x| num::sum(&a, &num::part(amount, x.bps)));
    num::sum(&named, &num::less(amount, &others).unwrap_or_default())
}

fn amounts(r: &Reader, at: &str, fixed: &[Share], rest: &str, token: &str, broker: Option<&str>) -> Amounts {
    let payees: BTreeSet<&str> = fixed.iter().map(|x| x.payee.as_str()).chain([rest]).collect();
    let owed: Vec<(&str, Option<String>)> = payees.iter().map(|p| (*p, r.owed(at, p, token).ok())).collect();
    let balance = r.balance(token, at).ok();
    let held = owed.iter().try_fold(num::ZERO.to_string(), |a, (_, o)| o.as_deref().map(|o| num::sum(&a, o)));
    let free = balance.zip(held).and_then(|(b, h)| num::less(&b, &h));
    match broker {
        None => Amounts { release: free, kept: None, paid: None },
        Some(b) => Amounts { release: free.map(|x| part_for(fixed, rest, b, &x)), kept: owed.iter().find(|(p, _)| *p == b).map_or(Some(num::ZERO.to_string()), |(_, o)| o.clone()), paid: r.paid(at, token, b).ok() },
    }
}

fn splits_of(r: &Reader, q: &Query, cases: &[Shown]) -> BTreeMap<String, SplitHeld> {
    let mut out: BTreeMap<String, SplitHeld> = BTreeMap::new();
    let broker = q.broker.as_deref();
    for x in cases.iter().filter(|x| broker.is_none() || x.mine(broker)) {
        let Some(j) = x.judged() else { continue };
        let Some(at) = j.facts.seat.payout.clone().filter(|_| j.split.fixed.as_ref().is_some_and(|f| !f.is_empty())) else { continue };
        let held = match out.entry(at.clone()) {
            std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::btree_map::Entry::Vacant(e) => {
                let Ok((fixed, rest)) = r.terms(&at) else { continue };
                e.insert(SplitHeld { fixed, rest, cases: Vec::new(), tokens: BTreeMap::new() })
            }
        };
        held.cases.push(x.key.clone());
        if !held.tokens.contains_key(&j.facts.token) {
            let got = amounts(r, &at, &held.fixed, &held.rest, &j.facts.token, broker);
            held.tokens.insert(j.facts.token.clone(), got);
        }
    }
    out
}

fn release_call(at: &str, x: &SplitHeld, token: &str) -> Option<Value> {
    let rows = x.fixed.iter().map(|r| Some((twenty(&r.payee)?, u16::try_from(r.bps).ok()?))).collect::<Option<Vec<_>>>()?;
    let (to, data) = SplitCall::Release { terms: Terms::new(rows, twenty(&x.rest)?)?, token: twenty(token)? }.to_and_data();
    let to = hexform::encode(&to);
    (to == at).then(|| obj(vec![("data", s(&hexform::encode(&data))), ("minGas", Value::Int(RELEASE_GAS_FLOOR)), ("to", s(&to))]))
}

fn amount(x: &Option<String>) -> Value {
    opt(x.as_deref(), s)
}

fn split_faces(all: &BTreeMap<String, SplitHeld>) -> Value {
    list(all, |(at, x)| {
        let token = |(t, a): (&String, &Amounts)| obj(vec![("kept", amount(&a.kept)), ("paid", amount(&a.paid)), ("releaseCall", opt(release_call(at, x, t), |v| v)), ("toRelease", amount(&a.release)), ("token", s(t))]);
        obj(vec![("address", s(at)), ("byToken", list(&x.tokens, token)), ("cases", list(&x.cases, |c| s(c))), ("fixed", views::shares(&x.fixed)), ("rest", s(&x.rest))])
    })
}

fn total(a: Option<String>, b: Option<String>) -> Option<String> {
    Some(num::sum(&a?, &b?))
}

fn money(r: &Reader, q: &Query, cases: &[Shown], splits: &BTreeMap<String, SplitHeld>) -> Value {
    let Some(broker) = q.broker.as_deref() else { return Value::Null };
    let mine: Vec<(&Shown, &Judged)> = cases.iter().filter(|x| x.mine(Some(broker))).filter_map(|x| Some((x, x.judged()?))).collect();
    let tokens: BTreeSet<&str> = mine.iter().map(|(_, j)| j.facts.token.as_str()).collect();
    let left_out = cases.iter().filter(|x| x.case.got.is_err()).count() as u64;
    list(tokens, |t| {
        let here: Vec<&Judged> = mine.iter().map(|(_, j)| *j).filter(|j| j.facts.token == t).collect();
        let due = |keep: &dyn Fn(Verdict) -> bool| here.iter().filter(|j| keep(j.answer.verdict)).filter_map(|j| j.answer.due()).fold(num::ZERO.to_string(), |a, d| num::sum(&a, &d));
        let zero = || Some(num::ZERO.to_string());
        let accounts: BTreeMap<(&str, &str), &Judged> = here.iter().filter(|j| j.answer.verdict == Verdict::Declared && j.split.fixed.is_some()).map(|j| ((j.facts.seat.contract.as_str(), j.facts.seat.judge.as_str()), *j)).collect();
        let withdraw = accounts.iter().fold(zero(), |a, ((c, judge), j)| {
            let to = j.facts.seat.payout.as_deref().and_then(|p| splits.get(p));
            let got = r.account(c, judge, t).ok().zip(to).map(|((_, x), h)| part_for(&h.fixed, &h.rest, broker, &x));
            total(a, got)
        });
        let sum = |of: &dyn Fn(&Amounts) -> Option<String>| splits.values().filter_map(|x| x.tokens.get(t)).fold(zero(), |a, x| total(a, of(x)));
        let known = q.table.tokens.iter().find(|x| x.address == t);
        obj(vec![
            ("casesLeftOut", Value::Int(left_out)),
            ("decimals", opt(known.map(|k| k.decimals), Value::Int)),
            ("due", s(&due(&|_| true))),
            ("kept", amount(&sum(&|x| x.kept.clone()))),
            ("mismatched", s(&due(&|v| v == Verdict::Broken))),
            ("paid", amount(&sum(&|x| x.paid.clone()))),
            ("pending", s(&due(&|v| v == Verdict::Pending))),
            ("symbol", opt(known.map(|k| k.symbol.as_str()), s)),
            ("toRelease", amount(&sum(&|x| x.release.clone()))),
            ("toWithdraw", amount(&withdraw)),
            ("token", s(t)),
            ("undecided", s(&due(&|v| v == Verdict::Undetermined))),
        ])
    })
}

struct Consenting {
    id: String,
    replaces: String,
    by: String,
    at: (u64, u64),
    time: u64,
    tx: Option<String>,
}

fn consents(r: &Reader, broker: Option<&str>) -> Result<Vec<Consenting>, Stop> {
    let Some(broker) = broker else { return Ok(Vec::new()) };
    let (logs, txs) = r.published(Item::Consents, &[broker.to_string()])?;
    let mut out = Vec::new();
    for p in &logs.publications {
        if let Ok(galeed_payout::doc::Document { body: Body::Consent(c), .. }) = galeed_payout::doc::read_document(p) {
            let at = (p.block_number, p.log_index);
            out.push(Consenting { id: p.word.clone(), replaces: c.replaces, by: c.by, at, time: r.time(p.block_number)?, tx: txs.get(&at).cloned() });
        }
    }
    Ok(out)
}

fn consent_face(c: &Consenting, all: &[Publishing], now: u64) -> Value {
    let of = all.iter().find(|p| p.view.declaration(&c.replaces).is_some());
    let mut effective = None;
    let (state, why) = match of {
        None => ("not-asked", None),
        Some(p) if p.view.lines.replaced_by(&c.replaces) == Some(c.by.as_str()) => {
            effective = p.view.lines.stands(&c.by).map(|(at, time)| obj(vec![("block", Value::Int(at.0)), ("time", Value::Int(*time))]));
            ("in-effect", None)
        }
        Some(p) => match p.view.declaration(&c.by) {
            None => ("by-unplaced", None),
            Some(d) if d.doc.replaces.as_deref() != Some(c.replaces.as_str()) => ("no-effect", Some("by-cannot-replace")),
            Some(d) => match p.view.state(d, now) {
                State::Dead(x) => ("no-effect", Some(views::dead_word(x))),
                State::OtherChain => ("no-effect", Some("by-cannot-replace")),
                _ => ("no-effect", Some("not-the-broker")),
            },
        },
    };
    let mut out = vec![("by", s(&c.by)), ("id", s(&c.id)), ("placed", obj(vec![("block", Value::Int(c.at.0)), ("time", Value::Int(c.time)), ("tx", opt(c.tx.as_deref(), s))])), ("replaces", s(&c.replaces)), ("state", s(state))];
    out.extend(effective.map(|e| ("effective", e)));
    out.extend(why.map(|w| ("why", s(w))));
    obj(out)
}

const CODES: [(&str, &str); 15] = [
    ("replace-awaits-consent", "bad"),
    ("consent-to-unplaced", "bad"),
    ("breach", "bad"),
    ("note-not-attached", "bad"),
    ("note-ran-out", "bad"),
    ("earlier-note", "bad"),
    ("breach-unreadable", "bad"),
    ("note-ends-soon", "warn"),
    ("segment-changes-soon", "warn"),
    ("term-ends-soon", "warn"),
    ("pending-with-fees", "warn"),
    ("held-for-you", "warn"),
    ("waiting-release", "warn"),
    ("changed-since-last", "warn"),
    ("replacement-dead", "quiet"),
];

struct Alerts(Vec<(usize, Value)>);

impl Alerts {
    fn put(&mut self, code: &str, args: Vec<(&str, String)>, goto: Vec<(&str, &str)>) {
        let at = CODES.iter().position(|(c, _)| *c == code).unwrap_or(CODES.len() - 1);
        let words = |rows: Vec<(&str, String)>| Value::Obj(rows.into_iter().map(|(k, v)| (k.to_string(), Value::Str(v))).collect());
        let mut out = vec![("args", words(args)), ("code", s(CODES[at].0)), ("tone", s(CODES[at].1))];
        if !goto.is_empty() {
            out.push(("goto", words(goto.into_iter().map(|(k, v)| (k, v.to_string())).collect())));
        }
        self.0.push((at, obj(out)));
    }

    fn sorted(mut self) -> Value {
        self.0.sort_by_key(|x| x.0);
        Value::Arr(self.0.into_iter().map(|x| x.1).collect())
    }
}

fn days(from: u64, to: u64) -> String {
    to.saturating_sub(from).div_ceil(DAY).to_string()
}

struct Whole<'a> {
    q: &'a Query,
    now: u64,
    all: &'a [Publishing],
    cases: &'a [Shown],
    splits: &'a BTreeMap<String, SplitHeld>,
    consents: &'a [Consenting],
    standard: Option<String>,
}

fn alerts(w: &Whole) -> Value {
    let mut out = Alerts(Vec::new());
    let (now, broker) = (w.now, w.q.broker.as_deref());
    let theirs = |b: &str| broker.is_none_or(|x| x == b);
    for p in w.all {
        let v = &p.view;
        for d in &v.publisher.declarations {
            let old = d.doc.replaces.as_deref().and_then(|r| v.declaration(r));
            let concerned = theirs(&d.doc.broker) || old.is_some_and(|o| theirs(&o.doc.broker));
            if !concerned {
                continue;
            }
            match v.state(d, now) {
                State::Awaiting => out.put("replace-awaits-consent", vec![("id", d.doc.replaces.clone().unwrap_or_default()), ("by", d.id.clone()), ("publisher", v.address.clone())], vec![("declaration", &d.id)]),
                State::Dead(why) => out.put("replacement-dead", vec![("id", d.id.clone()), ("why", views::dead_word(why).into())], vec![("declaration", &d.id)]),
                State::Standing if theirs(&d.doc.broker) && d.doc.until - now <= SOON => out.put("term-ends-soon", vec![("id", d.id.clone()), ("date", d.doc.until.to_string())], vec![("declaration", &d.id)]),
                _ => {}
            }
            let split = matches!(d.doc.to, galeed_payout::doc::ReferralTo::Split { .. });
            if split && theirs(&d.doc.broker) && v.lines.stands(&d.id).is_some() && w.standard.as_deref().is_some_and(|h| h != galeed::literals::SPLIT_CODE_HASH) {
                out.put("breach-unreadable", vec![("id", d.id.clone())], vec![("declaration", &d.id)]);
            }
        }
        for n in &v.publisher.notes {
            let of = law::version_of(&v.publisher, &v.lines, n).or_else(|| v.declaration(&n.doc.declaration));
            if !of.is_some_and(|d| theirs(&d.doc.broker)) {
                continue;
            }
            let (who, to) = (("client", n.doc.client.clone()), vec![("client", n.doc.client.as_str())]);
            match v.held(n, now) {
                Held::Loose(l) => out.put("note-not-attached", vec![who, ("why", views::loose_word(l).into())], to),
                Held::Ended => {
                    let end = law::version_of(&v.publisher, &v.lines, n).and_then(|d| law::runs_until(&d.doc.schedule, n.time, n.doc.until)).unwrap_or(now);
                    out.put("note-ran-out", vec![who, ("date", end.to_string())], to);
                }
                Held::Behind(_, first) => out.put("earlier-note", vec![("address", n.doc.client.clone()), ("id", first.note)], to),
                Held::Live(x) => {
                    if let Some(end) = x.ends.filter(|e| e - now <= SOON) {
                        out.put("note-ends-soon", vec![who, ("date", end.to_string()), ("n", days(now, end))], to);
                    } else if let Some(end) = x.segment_ends.filter(|e| e - now <= SOON) {
                        let next = v.declaration(&x.declaration).and_then(|d| d.doc.schedule.get(x.segment + 1)).map_or(x.bps, |s| s.bps);
                        out.put("segment-changes-soon", vec![who, ("bps1", x.bps.to_string()), ("bps2", next.to_string()), ("date", (end + 1).to_string())], to);
                    }
                }
            }
        }
    }
    for x in w.cases.iter().filter(|x| broker.is_none() || x.mine(broker)) {
        let Some(j) = x.judged() else { continue };
        match j.answer.verdict {
            Verdict::Broken => out.put("breach", vec![("case", x.case.contract.clone())], vec![("case", &x.key)]),
            Verdict::Pending if j.answer.credited != num::ZERO => out.put("pending-with-fees", vec![("amount", j.answer.credited.clone()), ("case", x.case.contract.clone()), ("token", j.facts.token.clone())], vec![("case", &x.key)]),
            _ => {}
        }
    }
    for (at, x) in w.splits.iter().filter(|_| broker.is_some()) {
        for (t, a) in &x.tokens {
            for (code, n) in [("held-for-you", &a.kept), ("waiting-release", &a.release)] {
                if let Some(n) = n.as_ref().filter(|n| *n != num::ZERO) {
                    out.put(code, vec![("amount", n.clone()), ("split", at.clone()), ("token", t.clone())], vec![("split", at)]);
                }
            }
        }
    }
    for c in w.consents {
        let standing = w.all.iter().find(|p| p.view.declaration(&c.replaces).is_some());
        if standing.is_some_and(|p| p.view.declaration(&c.by).is_none() && p.view.lines.replaced_by(&c.replaces).is_none()) {
            out.put("consent-to-unplaced", vec![("id", c.by.clone())], Vec::new());
        }
    }
    for (key, contract, old, new) in changed(w) {
        out.put("changed-since-last", vec![("case", contract), ("date", old.1), ("new", new), ("old", old.0)], vec![("case", &key)]);
    }
    out.sorted()
}

fn changed(w: &Whole) -> Vec<(String, String, (String, String), String)> {
    let Some(last) = &w.q.last else { return Vec::new() };
    let date = last.get("basis").and_then(|b| b.get("blockTime")).and_then(Value::as_int).unwrap_or(0).to_string();
    let was: BTreeMap<&str, &str> = last.get("cases").and_then(Value::as_arr).into_iter().flatten().filter_map(|c| Some((c.get("key")?.as_str()?, c.get("answer")?.get("verdict")?.as_str()?))).collect();
    let row = |x: &Shown| {
        let (old, new) = (*was.get(x.key.as_str())?, x.verdict()?.word());
        (old != new).then(|| (x.key.clone(), x.case.contract.clone(), (old.to_string(), date.clone()), new.to_string()))
    };
    w.cases.iter().filter_map(row).collect()
}

fn unread_count(cases: &[Shown]) -> u64 {
    cases.iter().filter(|x| matches!(x.case.got, Err(Stop::Unread(_))) && !x.malformed()).count() as u64
}

fn worst_first(x: &Shown) -> (usize, usize) {
    let at = x.verdict().and_then(|v| Verdict::WORST_FIRST.iter().position(|w| *w == v));
    (at.map_or(0, |i| i + 1), usize::MAX - x.judged().map_or(0, |j| usize::try_from(j.facts.seat.block_number).unwrap_or(0)))
}

fn trail(all: &[Publishing], cases: &[Shown], sent: &[Sent], r: &Reader) -> Value {
    let mut out: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let judges = cases.iter().filter(|x| !all[x.publisher].who.guild);
    for word in judges.filter_map(|x| Some(x.judged()?.facts.seat.amanah_hash.clone())) {
        out.extend(check::walk(r, &word, sent).map(|t| t.entries).unwrap_or_default());
    }
    list(&out, |(id, b)| obj(vec![("entry", s(&hexform::encode(b))), ("id", s(id))]))
}

pub fn empty(q: &Query, wire: &Wire) -> Value {
    let b = Basis { block: 0, hash: String::new(), time: 0, settled: false };
    whole_face(q, &b, wire, Parts::default(), &Vec::new())
}

#[derive(Default)]
struct Parts {
    overall: Option<Verdict>,
    unread: u64,
    alerts: Option<Value>,
    publishers: Vec<Value>,
    cases: Vec<Value>,
    money: Option<Value>,
    splits: Option<Value>,
    consents: Vec<Value>,
    trail: Option<Value>,
}

fn whole_face(q: &Query, b: &Basis, wire: &Wire, p: Parts, failures: &Failures) -> Value {
    let none = || Value::Arr(Vec::new());
    let basis = basis_face(&q.table, b, wire);
    let kept: Vec<Value> = p.cases.iter().map(|c| obj(["answer", "input", "key"].into_iter().map(|k| (k, c.get(k).cloned().unwrap_or(Value::Null))).collect())).collect();
    let export = obj(vec![("basis", basis.clone()), ("broker", opt(q.broker.as_deref(), s)), ("cases", Value::Arr(kept)), ("entries", p.trail.unwrap_or_else(none)), ("kind", s(EXPORT_KIND)), ("lib", s(&crate::version())), ("publishers", list(&q.publishers, |w| obj(vec![("address", s(&w.address)), ("role", s(if w.guild { "guild" } else { "judge" }))])))]);
    obj(vec![
        ("alerts", p.alerts.unwrap_or_else(none)),
        ("basis", basis),
        ("cases", Value::Arr(p.cases)),
        ("consents", Value::Arr(p.consents)),
        ("export", Value::Str(String::from_utf8(canon(&export)).unwrap_or_default())),
        ("failures", list(failures, |(f, cases)| f.face(cases))),
        ("money", p.money.unwrap_or(Value::Null)),
        (NOT_READ, Value::Int(p.unread)),
        ("overall", s(p.overall.unwrap_or(Verdict::OutOfScope).word())),
        ("publishers", Value::Arr(p.publishers)),
        ("splits", p.splits.unwrap_or_else(none)),
    ])
}

pub const EXPORT_KIND: &str = "galeed.payout-report";

pub fn run(q: &Query, wire: &Wire) -> Value {
    let mut failures: Failures = Vec::new();
    let b = match basis(wire, q.block) {
        Ok(b) => b,
        Err(e) => {
            note(&mut failures, &e, None);
            let b = Basis { block: 0, hash: String::new(), time: 0, settled: false };
            return whole_face(q, &b, wire, Parts::default(), &failures);
        }
    };
    let r = q.table.reader(wire, b.block, &q.entries);
    let everyone = if q.publishers.iter().any(|w| !w.guild) { r.everyone() } else { Ok(Vec::new()) };
    if let Err(e) = &everyone {
        note(&mut failures, e, None);
    }
    let sent = everyone.as_deref().unwrap_or_default();
    let mut all: Vec<Publishing> = Vec::new();
    for w in q.publishers.iter().filter(|w| w.guild || everyone.is_ok()) {
        match publishing(&r, w, sent) {
            Ok(p) => all.push(p),
            Err(e) => note(&mut failures, &e, None),
        }
    }
    let mut cases: Vec<Shown> = Vec::new();
    for (i, p) in all.iter().enumerate() {
        for x in cases_of(&r, q, i, p, sent, &mut failures) {
            cases.push(x);
        }
    }
    cases.sort_by_key(worst_first);
    let splits = splits_of(&r, q, &cases);
    let given = match consents(&r, q.broker.as_deref()) {
        Ok(c) => c,
        Err(e) => {
            note(&mut failures, &e, None);
            Vec::new()
        }
    };
    let split_named = all.iter().any(|p| p.view.publisher.declarations.iter().any(|d| matches!(d.doc.to, galeed_payout::doc::ReferralTo::Split { .. })));
    let standard = if split_named { r.standard().ok() } else { None };
    let whole = Whole { q, now: b.time, all: &all, cases: &cases, splits: &splits, consents: &given, standard };
    let per_note = |id: &str| cases.iter().filter(|x| matches!(x.judged().and_then(|j| j.answer.cover.as_ref()), Some(Cover::Referral { note, .. }) if note.id == id)).count() as u64;
    let publishers = all
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let v = &p.view;
            let declared = v.publisher.declarations.iter().map(|d| views::declaration(&r, v, d, b.time, &per_note)).chain(v.publisher.dues.iter().filter_map(|d| views::dues(&r, v, d, b.time)));
            let mut out = vec![("address", s(&p.who.address)), ("declarations", Value::Arr(declared.collect())), ("role", s(v.role()))];
            let worst = cases.iter().filter(|x| x.publisher == i).filter_map(Shown::judged).min_by_key(|j| j.answer.verdict);
            out.extend(worst.and_then(|j| j.under.as_deref()).map(|u| ("answeredUnder", s(u))));
            obj(out)
        })
        .collect();
    let parts = Parts {
        overall: Some(law::overall(cases.iter().filter_map(Shown::verdict))),
        unread: unread_count(&cases),
        alerts: Some(alerts(&whole)),
        publishers,
        cases: cases.iter().filter(|x| !matches!(x.case.got, Err(Stop::Wait))).map(|x| case_face(&r, q, &all, x)).collect(),
        money: Some(money(&r, q, &cases, &splits)),
        splits: Some(split_faces(&splits)),
        consents: given.iter().map(|c| consent_face(c, &all, b.time)).collect(),
        trail: Some(trail(&all, &cases, sent, &r)),
    };
    whole_face(q, &b, wire, parts, &failures)
}
