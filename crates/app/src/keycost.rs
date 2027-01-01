use crate::publish::Wire;
use crate::roles::Role;
use galeed::json::Value;
use galeed_anchor::tx::Call;
use galeed_cli::{cmd, names as n};
use galeed_roster::Kind;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taker {
    Held,
    Request,
    Declared,
}

impl Taker {
    pub fn of(new: &crate::moves::NewKey, declare_only: bool) -> Taker {
        match new {
            crate::moves::NewKey::Held(_) => Taker::Held,
            crate::moves::NewKey::Declared(_) => Taker::Declared,
            crate::moves::NewKey::Request(_) if declare_only => Taker::Declared,
            crate::moves::NewKey::Request(_) => Taker::Request,
        }
    }

    fn takes_up(self, first: bool) -> bool {
        self == Taker::Held || (self == Taker::Request && first)
    }
}

#[derive(Clone, Debug)]
pub struct Ask {
    pub data: PathBuf,
    pub account: String,
    pub role: Role,
    pub wire: Wire,
    pub from: String,
    pub to: String,
    pub taker: Taker,
    pub statement: usize,
    pub republishes: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnChain {
    pub chain: u64,
    pub sends: usize,
    pub fee: Result<u128, String>,
    pub old_short: u128,
    pub new_short: u128,
}

pub mod key {
    pub const NEW_SHORT: &str = "newShort";
    pub const OLD_SHORT: &str = "oldShort";
    pub const SENDS: &str = "sends";
}

impl OnChain {
    pub fn face(&self) -> Value {
        cmd::obj(vec![
            (n::K_CHAIN, Value::Int(self.chain)),
            (n::K_FEE, self.fee.as_ref().map_or(Value::Null, |f| Value::Str(f.to_string()))),
            (key::NEW_SHORT, Value::Str(self.new_short.to_string())),
            (key::OLD_SHORT, Value::Str(self.old_short.to_string())),
            (key::SENDS, Value::Int(self.sends as u64)),
            (n::K_WHY, self.fee.as_ref().err().map_or(Value::Null, |w| Value::Str(w.clone()))),
        ])
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Bill {
    old: Vec<u128>,
    new: Vec<u128>,
    moved: Option<(u128, u128)>,
}

impl Bill {
    fn row(&self, chain: u64, (has_old, has_new): (u128, u128)) -> OnChain {
        let sum = |v: &[u128]| v.iter().fold(0u128, |a, b| a.saturating_add(*b));
        let (old, new) = (sum(&self.old), sum(&self.new));
        let (value, swept) = self.moved.unwrap_or_default();
        let taking = self.new.first().copied().unwrap_or(0);
        let short = |need: u128, has: u128| if has >= need { 0 } else { galeed_cli::net::fund_to(need).saturating_sub(has) };
        OnChain {
            chain,
            sends: self.old.len() + self.new.len() + usize::from(self.moved.is_some()),
            fee: Ok(old.saturating_add(new).saturating_add(swept)),
            old_short: short(old, has_old),
            new_short: short(taking, has_new).max(short(new, has_new.saturating_add(value.saturating_sub(old)))),
        }
    }
}

const ENTRY_BYTES: usize = 700;
const DOC_BYTES: usize = 4096;
const SERVICE_BYTES: usize = 512;

fn bytes20(a: &str) -> Result<[u8; 20], String> {
    crate::key::Address::parse(a).map(|x| x.0).ok_or_else(|| crate::publish::SHAPE.to_string())
}

fn price(w: &Wire, sender: &[u8; 20], call: &Call) -> Result<u128, String> {
    let (to, data) = call.to_and_data(sender);
    crate::roster::estimate_call(w, sender, &to, &data).map(|(_, wei, _)| wei).map_err(str::to_string)
}

#[derive(Default)]
struct Papers {
    everywhere: Option<Vec<u8>>,
    first: &'static [Kind],
    binds: bool,
}

fn papers(a: &Ask, chains: &[u64]) -> Papers {
    match a.role {
        _ if a.taker != Taker::Held => Papers::default(),
        Role::Judge => {
            let everywhere = match crate::publish::doc_over(&a.data, &a.account, &a.to, chains) {
                Ok(doc) => Some(doc),
                Err(why) if why == crate::publish::R_NO_VERSION => None,
                Err(_) => Some(crate::amanah::stored_docs(&a.data, &a.account).pop().unwrap_or_else(|| blank(DOC_BYTES))),
            };
            let binds = crate::keybind::identity(&a.data, &crate::account::Signer::of(&a.data, &a.to)).is_ok();
            Papers { everywhere, binds, ..Papers::default() }
        }
        Role::Guild if !a.republishes => Papers::default(),
        Role::Guild => Papers { first: &[Kind::Roster, Kind::Guildcard, Kind::Guildamanah], ..Papers::default() },
        Role::Verifier => Papers { first: &[Kind::Verifier], ..Papers::default() },
    }
}

fn blank(n: usize) -> Vec<u8> {
    vec![b' '; n]
}

fn read_on(a: &Ask, chain: u64, w: &Wire, papers: &Papers) -> Result<OnChain, String> {
    use galeed_cli::v4;
    let said = |f: Value| crate::publish::says_of(&f);
    let (net, eps) = crate::publish::net_with_wire(w)?;
    let (from, to, first) = (bytes20(&a.from)?, bytes20(&a.to)?, chain == a.wire.chain_id);
    let mut bill = Bill::default();
    if let Some((book, _)) = galeed_cli::chain::book_at(chain).filter(|(b, _)| !b.is_empty()) {
        if v4::book_present(&net, &eps, chain, &book).map_err(said)? {
            let at = bytes20(&book)?;
            let v = v4::book_views(&net, &eps, chain, &book, &a.from).map_err(said)?;
            if v.current.eq_ignore_ascii_case(&a.from) {
                if !v.pending.as_deref().is_some_and(|p| p.eq_ignore_ascii_case(&a.to)) {
                    bill.old.push(price(w, &from, &Call::Declare { book: at, to })?);
                }
                if a.taker.takes_up(first) {
                    bill.new.push(v4::accede_cost(&net, &eps, chain, (&at, &from, &to)).map_err(said)?);
                }
            }
        }
    }
    if a.role == Role::Judge {
        let entry = blank(ENTRY_BYTES + a.statement);
        if first {
            bill.old.push(price(w, &from, &Call::Anchor { registry: bytes20(&w.registry)?, entries: vec![entry] })?);
        } else {
            let e = crate::publish::anchor_estimate(&a.data, &a.account, &from, w, entry)?;
            bill.old.push(e.wei);
            bill.old.extend(std::iter::repeat_n(0, e.sends.saturating_sub(1)));
        }
    }
    let mut docs: Vec<Vec<u8>> = papers.everywhere.iter().cloned().collect();
    if first && !papers.first.is_empty() {
        let logs = crate::roster::fetch(w, &a.from)?;
        docs.extend(papers.first.iter().filter_map(|k| crate::roster::record_standing(&logs, &a.from, *k)).map(|p| p.document.clone()));
        if a.role == Role::Verifier && docs.is_empty() {
            docs.push(blank(SERVICE_BYTES));
        }
    }
    for doc in docs {
        bill.new.push(crate::roster::estimate_bytes(w, &a.to, doc).map_err(str::to_string)?.1);
    }
    if first && papers.binds {
        bill.new.push(price(w, &to, &Call::Anchor { registry: bytes20(&w.registry)?, entries: vec![blank(crate::publish::BINDING_BYTES)] })?);
    }
    if first && a.taker == Taker::Held && a.role != Role::Verifier {
        let registry = w.registry.trim().to_ascii_lowercase();
        let (logs, _) = v4::registry_logs(&net, &eps, chain, &registry, std::slice::from_ref(&a.from), 0).map_err(said)?;
        if !logs.active(&a.from) {
            bill.new.push(price(w, &to, &Call::SetStatus { active: false, registry: bytes20(&registry)? })?);
        }
    }
    if first && a.taker == Taker::Held {
        let mut weakest = galeed_chain::consensus::SOURCING_AGREED;
        if let galeed_cli::succession::Sweep::Send { value, fees, .. } = galeed_cli::succession::sweep_reading(&net, &eps, chain, &from, &to, &mut weakest).map_err(said)? {
            bill.moved = Some((value, fees.cap_wei()));
        }
    }
    let held = |who: &str| galeed_chain::settle::balance_first(&net.wire, &eps, chain, who).map_err(|_| crate::publish::CHAIN_UNREAD.to_string());
    Ok(bill.row(chain, (held(&a.from)?, held(&a.to)?)))
}

pub fn read(a: &Ask) -> Result<Vec<OnChain>, String> {
    if a.role == Role::Guild && crate::company::mode_read(&a.data, &a.account)?.is_some() {
        return Ok(Vec::new());
    }
    let mut chains = crate::endpoints::home_chains(&a.data, &a.account).unwrap_or_default();
    chains.retain(|c| *c != a.wire.chain_id && a.taker != Taker::Declared);
    chains.insert(0, a.wire.chain_id);
    let papers = std::sync::Arc::new(papers(a, &chains));
    let lines = chains.iter().map(|c| (*c, if *c == a.wire.chain_id { Some(a.wire.clone()) } else { crate::endpoints::chain_line(&a.data, &a.account, *c) })).collect();
    let ask = a.clone();
    let got = crate::endpoints::together(lines, move |chain, w: Option<Wire>| read_on(&ask, chain, &w.ok_or_else(|| crate::align::R_NO_NODE.to_string())?, &papers));
    Ok(got.into_iter().map(|(chain, one)| {
        let why = crate::endpoints::said_of(&one).unwrap_or_default();
        match one {
            crate::endpoints::Got::Read(row) => row,
            _ => OnChain { chain, sends: 0, fee: Err(why), old_short: 0, new_short: 0 },
        }
    }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_is_taken_up_on_the_chain_it_was_signed_for_and_a_bare_declaration_nowhere() {
        let new = crate::moves::NewKey::Request(Vec::new());
        assert_eq!((Taker::of(&new, false), Taker::of(&new, true)), (Taker::Request, Taker::Declared));
        assert_eq!([Taker::Held, Taker::Request, Taker::Declared].map(|t| (t.takes_up(true), t.takes_up(false))), [(true, true), (true, false), (false, false)], "victim: one told of transactions that never go out");
    }

    #[test]
    fn a_key_short_on_a_chain_is_told_how_much_and_what_the_old_key_hands_over_counts_only_after_the_taking() {
        let bill = Bill { old: vec![10, 5], new: vec![4, 6], moved: Some((100, 2)) };
        let row = bill.row(1, (15, 4));
        assert_eq!((row.sends, row.fee.clone(), row.old_short, row.new_short), (5, Ok(27), 0, 0), "the document is paid from what the old key handed over");
        assert_eq!(bill.row(1, (15, 1)).new_short, 4, "victim: a judge whose new key cannot pay to take over, before anything reaches it");
        let away = Bill { moved: None, ..bill };
        assert_eq!((away.row(10, (12, 4)).old_short, away.row(10, (12, 4)).new_short, away.row(10, (12, 4)).sends), (6, 8, 4), "victim: a judge with an empty new key on an added chain, told only after the press");
        let bare = Bill { old: vec![90], new: vec![10, 100], moved: Some((100, 2)) }.row(1, (192, 0));
        assert_eq!(bare.new_short, 122, "victim: a judge who sends exactly what the estimate names and is refused once more: the old key pays its own two before it hands anything over, and a fifth more is asked for, as the refusal itself does");
    }
}
