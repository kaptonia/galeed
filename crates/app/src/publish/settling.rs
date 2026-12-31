use super::payout;
use super::{net_with_wire, says_of, Step, Wire, CHAIN_UNREAD};
use galeed::hexform;
use galeed::json::Value;
use galeed_anchor::split::{self as abi, SplitCall, Terms};
use galeed_chain::endpoints::Endpoints;
use galeed_chain::send::{Fees, GAS_LIMIT};
use galeed_cli::cmd;
use galeed_cli::names as n;
use galeed_cli::net::Net;
use galeed_cli::v4::payout::{Item, Unread};
use galeed_venue::split::{Held, U256};
use std::path::Path;

pub const TRIES: usize = 3;

pub const K_ROWS: &str = "rows";
pub const K_PAYEE: &str = "payee";
pub const K_PAID: &str = "paid";
pub const K_KEPT: &str = "kept";
pub const K_BALANCE: &str = "balance";
pub const K_FEE: &str = "fee";
pub const K_GAS: &str = "gas";
pub const K_WEI: &str = "wei";
pub const K_HAVE: &str = "have";

fn twenty(a: &str) -> Option<[u8; 20]> {
    let a = a.trim().to_ascii_lowercase();
    hexform::is_hex20(&a).then(|| hexform::decode_form(&a).try_into().ok()).flatten()
}

fn unread(e: galeed_venue::read::ReadError) -> String {
    payout::said(&Unread::read(Item::Split)(e))
}

fn opened_as(instance: &[u8; 20], rows: Vec<abi::Row>, rest: [u8; 20]) -> Option<Terms> {
    Terms::new(rows, rest).filter(|t| t.instance() == *instance)
}


pub fn terms_at(net: &Net, eps: &Endpoints, chain: u64, instance: &str) -> Result<Terms, String> {
    let at = twenty(instance).ok_or_else(|| n::R_NOT_A_SPLIT.to_string())?;
    let (rows, rest) = galeed_venue::split::terms_of(&net.wire, eps, chain, &at).map_err(unread)?.value;
    opened_as(&at, rows, rest).ok_or_else(|| n::R_NOT_A_SPLIT.to_string())
}

pub(super) fn split_there(net: &Net, eps: &Endpoints, chain: u64, at: &str) -> Result<Option<Terms>, String> {
    match terms_at(net, eps, chain, at) {
        Ok(t) => Ok(Some(t)),
        Err(why) if why == n::R_NOT_A_SPLIT => Ok(None),
        Err(why) => match payout::standard_at(net, eps, chain) {
            payout::Standard::Absent | payout::Standard::Other(_) => Ok(None),
            payout::Standard::Here | payout::Standard::Unread(_) => Err(why),
        },
    }
}

fn held_at(net: &Net, eps: &Endpoints, chain: u64, terms: &Terms, token: &str) -> Result<Held, String> {
    let token = twenty(token).ok_or_else(|| super::SHAPE.to_string())?;
    galeed_venue::split::held(&net.wire, eps, chain, terms, &token).map(|h| h.value).map_err(unread)
}

fn with_floor(fees: Fees) -> Fees {
    Fees { gas_limit: fees.gas_limit.max(abi::RELEASE_GAS_FLOOR), ..fees }
}


fn more(fees: Fees) -> Fees {
    let doubled = |limit: u64| limit.saturating_mul(2).min(GAS_LIMIT).max(limit);
    Fees { gas_limit: doubled(fees.gas_limit), ..fees }
}

fn planned(net: &Net, eps: &Endpoints, chain: u64, sender: &[u8; 20], call: &galeed_anchor::tx::Call) -> Result<Fees, String> {
    let (to, data) = call.to_and_data(sender);
    let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
    net.plan_fees(eps, chain, sender, &to, &data, &mut weakest).map_err(|f| says_of(&f))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SplitPart {
    pub payee: String,
    pub bps: u64,
    pub paid: U256,
    pub kept: U256,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SplitRow {
    pub chain: u64,
    pub at: String,
    pub token: String,
    pub rest: String,
    pub unsettled: U256,
    pub balance: U256,
    pub parts: Vec<SplitPart>,
}

impl SplitRow {
    pub fn key(&self) -> String {
        format!("{}:{}:{}", self.chain, self.at, self.token)
    }

    fn total(&self, of: impl Fn(&SplitPart) -> U256) -> U256 {
        self.parts.iter().fold(U256::ZERO, |a, p| a.saturating_add(of(p)))
    }

    pub fn paid(&self) -> U256 {
        self.total(|p| p.paid)
    }

    pub fn kept(&self) -> U256 {
        self.total(|p| p.kept)
    }

    pub fn settles(&self) -> bool {
        self.balance > U256::ZERO
    }
}

fn terms_key(chain: u64, at: &str) -> String {
    format!("split-terms/{chain}/{at}")
}

fn kept_terms(v: &Value) -> Option<Terms> {
    let rows = v.get(K_ROWS)?.as_arr()?.iter().map(|r| Some((twenty(r.get(K_PAYEE)?.as_str()?)?, u16::try_from(r.get(galeed_payout::doc::m::BPS)?.as_int()?).ok()?))).collect::<Option<Vec<_>>>()?;
    Terms::new(rows, twenty(v.get("rest")?.as_str()?)?)
}

fn terms_fact(t: &Terms) -> Value {
    let rows = t.shares().iter().map(|r| cmd::obj(vec![(galeed_payout::doc::m::BPS, Value::Int(u64::from(r.1))), (K_PAYEE, cmd::s(&hexform::encode(&r.0)))])).collect();
    cmd::obj(vec![("rest", cmd::s(&hexform::encode(&t.rest()))), (K_ROWS, Value::Arr(rows))])
}

fn paid_out(net: &Net, eps: &Endpoints, chain: u64, terms: &Terms, token: &[u8; 20]) -> Result<Vec<([u8; 20], U256)>, String> {
    let at = hexform::encode(&terms.instance());
    let topic = galeed_venue::read::address_topic(&hexform::encode(token)).unwrap_or_default();
    let q = galeed_venue::read::LogQuery { contract: &at, signature: abi::PAID, first: Some(&topic), from_block: eps.start(chain), ..galeed_venue::read::LogQuery::default() };
    let got = galeed_venue::read::events(&net.wire, eps, chain, &q).map_err(unread)?;
    let receipt = cmd::obj(vec![("logs", Value::Arr(got.value.ours))]);
    Ok(parts_of(terms, token, std::slice::from_ref(&receipt)).into_iter().filter_map(|p| Some((p.payee, p.got?.paid))).collect())
}

fn split_row(net: &Net, eps: &Endpoints, chain: u64, terms: &Terms, token: &str) -> Result<SplitRow, String> {
    let held = held_at(net, eps, chain, terms, token)?;
    let coin = twenty(token).ok_or_else(|| super::SHAPE.to_string())?;
    let paid = paid_out(net, eps, chain, terms, &coin)?;
    let of = |list: &[([u8; 20], U256)], who: &[u8; 20]| list.iter().find(|(p, _)| p == who).map_or(U256::ZERO, |(_, x)| *x);
    let part = |payee: &[u8; 20], bps: u64| SplitPart { payee: hexform::encode(payee), bps, paid: of(&paid, payee), kept: of(&held.owed, payee) };
    let taken: u64 = terms.shares().iter().map(|r| u64::from(r.1)).sum();
    let mut parts: Vec<SplitPart> = Vec::new();
    for (payee, bps) in terms.shares().iter().map(|r| (r.0, u64::from(r.1))).chain([(terms.rest(), u64::from(abi::BPS_MAX) - taken)]) {
        match parts.iter_mut().find(|p| p.payee == hexform::encode(&payee)) {
            Some(p) => p.bps += bps,
            None => parts.push(part(&payee, bps)),
        }
    }
    Ok(SplitRow { chain, at: hexform::encode(&terms.instance()), token: token.to_ascii_lowercase(), rest: hexform::encode(&terms.rest()), unsettled: held.unsplit(), balance: held.balance, parts })
}

pub fn splits_on(data: &Path, addr: &str, w: &Wire, asks: &[(String, String)]) -> (Vec<SplitRow>, Option<String>) {
    let chain = w.chain_id;
    let mut one: Vec<(String, String)> = Vec::new();
    for (at, token) in asks.iter().map(|(a, k)| (a.to_ascii_lowercase(), k.to_ascii_lowercase())) {
        if !one.contains(&(at.clone(), token.clone())) {
            one.push((at, token));
        }
    }
    let opened = if one.is_empty() { return (Vec::new(), None) } else { net_with_wire(w) };
    let (net, eps) = match opened {
        Ok(x) => x,
        Err(why) => return (Vec::new(), Some(why)),
    };
    let record = crate::checked::Checked::open(data, addr);
    let known = |at: &str| galeed_scan::kept::Record::fact(&record, &terms_key(chain, at)).and_then(|v| kept_terms(&v)).filter(|t| hexform::encode(&t.instance()) == at);
    if one.iter().any(|(at, _)| known(at).is_none()) {
        match payout::standard_on(w) {
            payout::Standard::Here => {}
            payout::Standard::Unread(why) => return (Vec::new(), Some(why)),
            payout::Standard::Absent | payout::Standard::Other(_) => return (Vec::new(), None),
        }
    }
    let (mut out, mut said) = (Vec::new(), None);
    for (at, token) in &one {
        let terms = match known(at) {
            Some(t) => t,
            None => match terms_at(&net, &eps, chain, at) {
                Ok(t) => {
                    record.put(&terms_key(chain, at), terms_fact(&t));
                    t
                }
                Err(why) if why == n::R_NOT_A_SPLIT => continue,
                Err(why) => {
                    said = Some(why);
                    continue;
                }
            },
        };
        match split_row(&net, &eps, chain, &terms, token) {
            Ok(r) => out.push(r),
            Err(why) => said = Some(why),
        }
    }
    record.save_said();
    (out, said)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ahead {
    pub balance: U256,
    pub rows: Vec<(String, u64)>,
    pub gas: u64,
    pub fee: u128,
    pub wei: u128,
    pub have: u128,
}

impl Ahead {
    pub fn enough(&self) -> bool {
        self.have >= self.wei
    }

    pub fn face(&self) -> Vec<(&'static str, Value)> {
        let rows = self.rows.iter().map(|(p, bps)| cmd::obj(vec![(galeed_payout::doc::m::BPS, Value::Int(*bps)), (K_PAYEE, cmd::s(p))])).collect();
        vec![(K_BALANCE, cmd::s(&self.balance.to_string())), (K_FEE, cmd::s(&self.fee.to_string())), (K_GAS, Value::Int(self.gas)), (K_HAVE, cmd::s(&self.have.to_string())), (K_ROWS, Value::Arr(rows)), (K_WEI, cmd::s(&self.wei.to_string()))]
    }
}

fn release_call(terms: &Terms, token: &str) -> Result<galeed_anchor::tx::Call, String> {
    let token = twenty(token).ok_or_else(|| super::SHAPE.to_string())?;
    Ok(galeed_anchor::tx::Call::Split(SplitCall::Release { terms: terms.clone(), token }))
}

pub fn ahead(w: &Wire, sender: &str, instance: &str, token: &str) -> Result<Ahead, String> {
    let (net, eps) = net_with_wire(w)?;
    let terms = terms_at(&net, &eps, w.chain_id, instance)?;
    let held = held_at(&net, &eps, w.chain_id, &terms, token)?;
    if !held.anything() {
        return Err(n::R_NOTHING_TO_SPLIT.to_string());
    }
    let from = twenty(sender).ok_or_else(|| super::SHAPE.to_string())?;
    let sized = planned(&net, &eps, w.chain_id, &from, &release_call(&terms, token)?)?;
    let (fees, fee) = (with_floor(sized), Fees { gas_limit: galeed_chain::send::estimate_within(sized.gas_limit), ..sized }.cap_wei());
    let have = galeed_chain::settle::balance_first(&net.wire, &eps, w.chain_id, sender).map_err(|_| CHAIN_UNREAD.to_string())?;
    let taken: u64 = terms.shares().iter().map(|r| u64::from(r.1)).sum();
    let rows = terms.shares().iter().map(|r| (hexform::encode(&r.0), u64::from(r.1))).chain([(hexform::encode(&terms.rest()), u64::from(abi::BPS_MAX) - taken)]).collect();
    Ok(Ahead { balance: held.balance, rows, gas: fees.gas_limit, fee, wei: fees.cap_wei(), have })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Got {
    pub paid: U256,
    pub kept: U256,
}

impl Got {
    fn whole(&self) -> bool {
        self.paid > U256::ZERO && self.kept == U256::ZERO
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub payee: [u8; 20],
    pub got: Option<Got>,
}

pub fn parts_of(terms: &Terms, token: &[u8; 20], receipts: &[Value]) -> Vec<Part> {
    let instance = hexform::encode(&terms.instance());
    let words = |l: &Value| -> Option<abi::Told> {
        if !l.get(n::K_ADDRESS)?.as_str()?.eq_ignore_ascii_case(&instance) {
            return None;
        }
        let topics: Vec<Vec<u8>> = l.get("topics")?.as_arr()?.iter().filter_map(|t| t.as_str()).map(|t| hexform::decode_form(&t.to_ascii_lowercase())).collect();
        abi::told(&topics, &hexform::decode_form(&l.get(n::K_DATA)?.as_str()?.to_ascii_lowercase()), token)
    };
    let mut out: Vec<Part> = terms.payees().into_iter().map(|payee| Part { payee, got: Some(Got::default()) }).collect();
    for r in receipts {
        let Some(logs) = r.get("logs").and_then(Value::as_arr) else {
            out.iter_mut().filter(|p| !p.got.is_some_and(|g| g.whole())).for_each(|p| p.got = None);
            continue;
        };
        for l in logs.iter().filter_map(words) {
            let Some(g) = out.iter_mut().find(|p| p.payee == l.payee).and_then(|p| p.got.as_mut()) else { continue };
            *g = if l.paid { Got { paid: g.paid.saturating_add(l.amount), kept: U256::ZERO } } else { Got { kept: l.amount, ..*g } };
        }
    }
    out
}

fn parts_face(parts: &[Part]) -> Value {
    let sum = |p: &Part, of: fn(Got) -> U256| p.got.map_or(Value::Null, |g| cmd::s(&of(g).to_string()));
    Value::Arr(parts.iter().map(|p| cmd::obj(vec![(K_KEPT, sum(p, |g| g.kept)), (K_PAID, sum(p, |g| g.paid)), (K_PAYEE, cmd::s(&hexform::encode(&p.payee)))])).collect())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Released {
    pub step: Step,
    pub face: Value,
}

fn stopped(says: String) -> Released {
    Released { step: Step { ok: false, says, entry_id: String::new() }, face: Value::Null }
}

fn again(landed: bool, parts: &[Part], fees: Fees) -> bool {
    fees.gas_limit < GAS_LIMIT && (!landed || parts.iter().any(|p| p.got.is_some_and(|g| g.kept > U256::ZERO)))
}


pub fn release(data: &Path, who: &crate::account::Signer, w: &Wire, instance: &str, token: &str) -> Released {
    let go = || -> Result<Released, String> {
        let key = super::key_for(data, who, super::Effect::KeyOwn).map_err(|r| r.name())?;
        let (net, eps) = net_with_wire(w)?;
        let chain = w.chain_id;
        let terms = terms_at(&net, &eps, chain, instance)?;
        if !held_at(&net, &eps, chain, &terms, token)?.anything() {
            return Err(n::R_NOTHING_TO_SPLIT.to_string());
        }
        let call = release_call(&terms, token)?;
        let tok = twenty(token).ok_or_else(|| super::SHAPE.to_string())?;
        let mut fees = with_floor(planned(&net, &eps, chain, &key.address(), &call)?);
        let mut receipts: Vec<Value> = Vec::new();
        let mut last: Result<Value, String> = Err(CHAIN_UNREAD.to_string());
        for _ in 0..TRIES {
            let sent = net.funds(&eps, chain, &hexform::encode(&key.address()), fees.cap_wei()).and_then(|()| {
                let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
                net.send_call_noted(&eps, chain, &key, &call, Some(galeed_cli::net::Priced { fees, rest: false }), &|_| Ok(()), &mut weakest)
            });
            let (signed, receipt) = match sent {
                Ok(x) => x,
                Err(face) => {
                    if last.is_err() {
                        last = Err(says_of(&face));
                    }
                    break;
                }
            };
            let face = galeed_cli::net::receipt_face(&signed, &receipt);
            let landed = face.get(n::K_OK) == Some(&Value::Bool(true));
            if landed {
                receipts.push(receipt);
                last = Ok(face);
            } else if last.is_ok() {
                break;
            } else {
                last = Err(says_of(&face));
            }
            if !again(landed, &parts_of(&terms, &tok, &receipts), fees) {
                break;
            }
            fees = more(fees);
        }
        let face = last?;
        let parts = parts_of(&terms, &tok, &receipts);
        let tx = face.get(n::K_TX_HASH).and_then(Value::as_str).unwrap_or_default().to_string();
        Ok(Released {
            step: Step { ok: true, says: tx, entry_id: String::new() },
            face: cmd::obj(vec![(K_ROWS, parts_face(&parts)), (n::K_INSTANCE, cmd::s(&hexform::encode(&terms.instance()))), (n::K_TOKEN, cmd::s(&hexform::encode(&tok)))]),
        })
    };
    go().unwrap_or_else(stopped)
}

pub const K_SETTLED: &str = "settled";

pub fn paid_face(receipt: &Value, to: &str, token: &str) -> Value {
    let word = |a: &str| format!("0x{}{}", "00".repeat(12), a.trim_start_matches("0x").to_ascii_lowercase());
    let moved = |l: &Value| -> Option<U256> {
        let topics = l.get("topics")?.as_arr()?;
        let at = |i: usize| topics.get(i).and_then(Value::as_str).map(str::to_ascii_lowercase);
        let here = l.get(n::K_ADDRESS)?.as_str()?.eq_ignore_ascii_case(token) && at(0)? == hexform::encode(&galeed_venue::abi::topic0(galeed_venue::abi::TRANSFER)) && at(2)? == word(to);
        here.then_some(())?;
        abi::amount_answer(&hexform::decode_form(&l.get(n::K_DATA)?.as_str()?.to_ascii_lowercase()))
    };
    let amount = receipt.get("logs").and_then(Value::as_arr).into_iter().flatten().filter_map(moved).reduce(U256::saturating_add);
    cmd::obj(vec![(n::K_AMOUNT, amount.map_or(Value::Null, |a| cmd::s(&a.to_string()))), (galeed_payout::doc::m::PAYOUT, cmd::s(&to.to_ascii_lowercase())), (n::K_TOKEN, cmd::s(&token.to_ascii_lowercase()))])
}

pub fn after_withdrawal(data: &Path, who: &crate::account::Signer, w: &Wire, paid_to: &str, token: &str) -> Option<Value> {
    let not_yet = |why: &str| cmd::obj(vec![(n::K_INSTANCE, cmd::s(&paid_to.to_ascii_lowercase())), (n::K_OK, Value::Bool(false)), (n::K_WHY, cmd::s(why))]);
    match net_with_wire(w).and_then(|(net, eps)| split_there(&net, &eps, w.chain_id, paid_to)) {
        Ok(None) => return None,
        Err(why) => return Some(not_yet(&why)),
        Ok(Some(_)) => {}
    }
    let got = release(data, who, w, paid_to, token);
    Some(if got.step.ok { cmd::with(cmd::with(got.face, n::K_OK, Value::Bool(true)), n::K_TX_HASH, cmd::s(&got.step.says)) } else { not_yet(&got.step.says) })
}


const SETTLE_GAS_BASE: u64 = 90_000;
const SETTLE_GAS_EACH: u64 = 70_000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Steps {
    pub cover: Option<super::covered::RowCover>,
    pub to: String,
    pub open: Option<u128>,
    pub go: u128,
    pub settle: Option<(u128, u128)>,
}

impl Steps {
    pub fn fee(&self) -> u128 {
        self.open.unwrap_or(0).saturating_add(self.go).saturating_add(self.settle.map_or(0, |s| s.0))
    }
}

pub struct StepsAsk {
    pub contract: String,
    pub token: String,
    pub holder: String,
    pub withdraw: bool,
}

pub fn steps(data: &Path, who: &crate::account::Signer, w: &Wire, ask: &StepsAsk) -> Result<Steps, String> {
    let (net, eps) = net_with_wire(w)?;
    let (chain, account) = (w.chain_id, who.account());
    let zero = crate::wallet::zero_address();
    let from = twenty(who.key()).ok_or_else(|| super::SHAPE.to_string())?;
    let holder = if ask.holder.trim().is_empty() { who.key().to_ascii_lowercase() } else { ask.holder.to_ascii_lowercase() };
    let registered = galeed_venue::read::account_of(&net.wire, &eps, chain, &ask.contract, &holder, if ask.withdraw { &ask.token } else { &zero }).map_err(|e| says_of(&e.face()))?.value.0;
    let done = galeed_cli::v3::already_registered(&registered.to_ascii_lowercase());
    let kept = super::covered::wallet_of(data, account);
    let cover = if done { None } else { super::covered::RowCover::of_target(&super::register_target(data, who, &net, &eps, w, &ask.contract, &holder, ask.withdraw)?, &kept) };
    if let Some(why) = cover.as_ref().and_then(|c| c.undetermined.clone()) {
        return Err(why);
    }
    let to = if done { registered.to_ascii_lowercase() } else { super::payout_to(false, cover.as_ref().map(|c| c.payout.as_str()), &kept)?.unwrap_or_default() };
    let at = twenty(&to).ok_or_else(|| n::R_NO_PAYOUT.to_string())?;
    let about = |f: Fees| Fees { gas_limit: galeed_chain::send::estimate_within(f.gas_limit), ..f }.cap_wei();
    let terms = match &cover {
        Some(c) if c.split() => payout::terms_with(&c.shares, &c.rest),
        _ if done => split_there(&net, &eps, chain, &to)?,
        _ => None,
    };
    let open = match terms.as_ref().filter(|_| !done) {
        Some(t) if payout::unopened(&net, &eps, chain, t)? => Some(about(planned(&net, &eps, chain, &from, &galeed_anchor::tx::Call::Split(SplitCall::Open(t.clone())))?)),
        _ => None,
    };
    let key = twenty(&holder).ok_or_else(|| super::SHAPE.to_string())?;
    let call = if ask.withdraw { galeed_venue::write::Account::Withdraw { token: twenty(&ask.token).ok_or_else(|| super::SHAPE.to_string())?, key, payout: if done { [0; 20] } else { at } } } else { galeed_venue::write::Account::SetPayout { key, payout: at } };
    let venue = twenty(&ask.contract).ok_or_else(|| super::SHAPE.to_string())?;
    let sized = planned(&net, &eps, chain, &from, &galeed_anchor::tx::Call::Venue { venue, data: call.data() })?;
    let settle = terms.as_ref().filter(|_| ask.withdraw).map(|t| {
        let gas = SETTLE_GAS_BASE + SETTLE_GAS_EACH * t.payees().len() as u64;
        (Fees { gas_limit: gas, ..sized }.cap_wei(), Fees { gas_limit: abi::RELEASE_GAS_FLOOR, ..sized }.cap_wei())
    });
    Ok(Steps { cover, to, open, go: about(sized), settle })
}

pub fn rows_of(face: &Value) -> Vec<(String, Option<(String, String)>)> {
    let text = |r: &Value, k: &str| r.get(k).and_then(Value::as_str).map(str::to_string);
    face.get(K_ROWS).and_then(Value::as_arr).map(|a| a.iter().map(|r| (text(r, K_PAYEE).unwrap_or_default(), text(r, K_PAID).zip(text(r, K_KEPT)))).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terms() -> Terms {
        Terms::new(vec![([0xb1; 20], 1_000), ([0xc1; 20], 500)], [0xe1; 20]).unwrap()
    }

    fn log(at: [u8; 20], sig: &str, token: [u8; 20], payee: [u8; 20], amount: u64) -> Value {
        let word = |a: [u8; 20]| format!("0x{}{}", "00".repeat(12), &hexform::encode(&a)[2..]);
        cmd::obj(vec![(n::K_ADDRESS, cmd::s(&hexform::encode(&at))), ("topics", Value::Arr(vec![cmd::s(&hexform::encode(&galeed::cryptox::keccak256(sig.as_bytes()))), cmd::s(&word(token)), cmd::s(&word(payee))])), (n::K_DATA, cmd::s(&format!("0x{amount:064x}")))])
    }

    #[test]
    fn a_withdrawal_says_what_went_where_as_the_receipt_has_it() {
        let (venue, to, token) = ([0x71; 20], [0xa1; 20], [0x70; 20]);
        let at = |a: [u8; 20]| hexform::encode(&a);
        let word = |a: [u8; 20]| format!("0x{}{}", "00".repeat(12), &at(a)[2..]);
        let moved = |coin: [u8; 20], payee: [u8; 20], amount: u64| cmd::obj(vec![(n::K_ADDRESS, cmd::s(&at(coin))), ("topics", Value::Arr(vec![cmd::s(&hexform::encode(&galeed_venue::abi::topic0(galeed_venue::abi::TRANSFER))), cmd::s(&word(venue)), cmd::s(&word(payee))])), (n::K_DATA, cmd::s(&format!("0x{amount:064x}")))]);
        let face = |logs: Vec<Value>| paid_face(&cmd::obj(vec![("logs", Value::Arr(logs))]), &at(to), &at(token));
        let amount = |v: &Value| v.get(n::K_AMOUNT).and_then(Value::as_str).map(str::to_string);
        let got = face(vec![moved([0x72; 20], to, 9), moved(token, [0xa2; 20], 8), moved(token, to, 25_000)]);
        assert_eq!((amount(&got).as_deref(), got.get("payout"), got.get(n::K_TOKEN)), (Some("25000"), Some(&cmd::s(&at(to))), Some(&cmd::s(&at(token)))), "victim: a judge who withdraws and is not told the whole went to a broker: {got:?}");
        assert_eq!(face(Vec::new()).get(n::K_AMOUNT), Some(&Value::Null), "nothing of it on the receipt is said as not known, never as zero");
    }

    #[test]
    fn what_each_was_paid_and_what_is_kept_are_read_for_the_token_asked_about_alone() {
        let (t, token) = (terms(), [0x70; 20]);
        let at = t.instance();
        let first = cmd::obj(vec![("logs", Value::Arr(vec![log(at, abi::PAID, token, [0xb1; 20], 10), log(at, abi::HELD, token, [0xc1; 20], 5), log(at, abi::PAID, [0x71; 20], [0xe1; 20], 9_999), log([0x99; 20], abi::PAID, token, [0xe1; 20], 8_888)]))]);
        let got = parts_of(&t, &token, std::slice::from_ref(&first));
        let row = |p: [u8; 20], got: &[Part]| got.iter().find(|x| x.payee == p).and_then(|x| x.got).map(|g| (g.paid, g.kept));
        let sums = |paid: u64, kept: u64| Some((U256::from(paid), U256::from(kept)));
        assert_eq!(row([0xb1; 20], &got), sums(10, 0));
        assert_eq!(row([0xc1; 20], &got), sums(0, 5), "victim: a guild told it was paid while its part stays in the contract");
        assert_eq!(row([0xe1; 20], &got), sums(0, 0), "another token's event and another contract's event are not this settlement's");
        let second = cmd::obj(vec![("logs", Value::Arr(vec![log(at, abi::PAID, token, [0xc1; 20], 5)]))]);
        let got = parts_of(&t, &token, &[first.clone(), second]);
        assert_eq!(row([0xc1; 20], &got), sums(5, 0), "sent again with more gas and paid");
        let landed = cmd::obj(vec![(n::RECEIPT_BLOCK, cmd::s("0x10")), (n::RECEIPT_STATUS, cmd::s(n::RECEIPT_OK))]);
        let nobody = cmd::obj(vec![("logs", Value::Arr(Vec::new()))]);
        assert!(parts_of(&t, &token, std::slice::from_ref(&nobody)).iter().all(|p| p.got == Some(Got::default())), "read, and it names nobody");
        let unread = parts_of(&t, &token, std::slice::from_ref(&landed));
        assert!(unread.iter().all(|p| p.got.is_none()), "victim: a judge told the broker was paid 0, who pays it a second time");
        assert!(parts_face(&unread).as_arr().unwrap().iter().all(|r| r.get(K_PAID) == Some(&Value::Null) && r.get(K_KEPT) == Some(&Value::Null)));
        let half = parts_of(&t, &token, &[first, landed]);
        assert_eq!((row([0xb1; 20], &half), row([0xc1; 20], &half)), (sums(10, 0), None), "what the first transaction paid stands; what the second one did was not read");
    }

    #[test]
    fn a_settlement_takes_no_gas_limit_from_the_estimate_alone_and_asks_for_more_when_a_part_is_kept() {
        let low = Fees { max_fee: 2, priority: 1, gas_limit: 120_000, from_chain: true, data: 0 };
        assert_eq!(with_floor(low).gas_limit, 3_600_000, "victim: three parties none of whom is paid, when a limit sized by a simulation runs out");
        assert_eq!(with_floor(Fees { gas_limit: 5_000_000, ..low }).gas_limit, 5_000_000);
        let kept = |k: u64| vec![Part { payee: [1; 20], got: Some(Got { paid: U256::ZERO, kept: U256::from(k) }) }];
        assert!(again(true, &kept(5), low) && again(false, &kept(0), low) && !again(true, &kept(0), low));
        assert!(!again(true, &[Part { payee: [1; 20], got: None }], low), "victim: a judge who pays for a second transaction because the first one's receipt did not read");
        assert!(!again(true, &kept(5), Fees { gas_limit: GAS_LIMIT, ..low }) && more(Fees { gas_limit: 9_000_000, ..low }).gas_limit == GAS_LIMIT);
        assert_eq!(more(Fees { gas_limit: 20_000_000, ..low }).gas_limit, 20_000_000, "one the chain asked more for is not cut");
    }

    #[test]
    fn an_address_whose_terms_do_not_open_it_is_no_split() {
        let t = terms();
        assert!(opened_as(&t.instance(), t.shares().to_vec(), t.rest()).is_some());
        assert!(opened_as(&[7; 20], t.shares().to_vec(), t.rest()).is_none() && opened_as(&[7; 20], Vec::new(), [0; 20]).is_none());
    }
}
