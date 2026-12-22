use crate::bridge::{self, Row, Stage};
use crate::ethbridge::{LineKey, LineMark};
use crate::lang::{fill1, t, Key};
use galeed_ethbridge::judge::State;
use galeed_ethbridge::steps::State as Back;

pub fn chain_name(s: &crate::settings::Settings, chain: u64) -> String {
    let name = s.chain(chain).and_then(|c| c.name.clone()).or_else(|| crate::own::chain_named(chain));
    name.unwrap_or_else(|| fill1(Key::ChainNumbered, &chain.to_string()))
}

fn state_said(s: &crate::settings::Settings, r: &Row) -> String {
    let to = chain_name(s, r.flow.to);
    if let Some((name, detail)) = &r.unread {
        return super::why_said(&crate::lang::with_detail(name, detail));
    }
    match r.state {
        Stage::In(State::Signing) | Stage::Back(Back::Signing) => t(Key::BridgeSigning).to_string(),
        Stage::In(State::Sent) | Stage::Back(Back::Sent | Back::ClaimSent) => t(Key::BridgeSent).to_string(),
        Stage::In(State::Arriving) => t(Key::BridgeArriving).to_string(),
        Stage::In(State::Late) => t(Key::BridgeLate).to_string(),
        Stage::In(State::Unfinished) => crate::lang_own::fill_chain(Key::BridgeUnfinished, &to),
        Stage::In(State::Failed) => crate::lang_own::fill_chain(Key::BridgeFailed, &to),
        Stage::Back(Back::Failed) => crate::lang_own::fill_chain(Key::BridgeFailed, &chain_name(s, r.flow.from)),
        Stage::Back(Back::AwaitGame) => t(Key::WdAwait).to_string(),
        Stage::Back(Back::Provable) => t(Key::WdProvable).to_string(),
        Stage::Back(Back::Reprove) => t(Key::WdReprove).to_string(),
        Stage::Back(Back::Proven) => fill1(Key::WdProven, &r.flow.next_at.map(crate::when::when).unwrap_or_default()),
        Stage::Back(Back::Finalizable) => t(Key::WdReady).to_string(),
    }
}

fn amount_said(chain: u64, wei: &str) -> String {
    match wei.parse::<u128>() {
        Ok(w) => crate::own::gas_said(Some(chain), &bridge::eth_text(w)),
        Err(_) => wei.to_string(),
    }
}

pub const KEY_COPY: &str = "copy";
pub const KEY_NEXT: &str = "next";

fn mark_of(r: &Row) -> LineMark {
    if r.unread.is_some() {
        return LineMark::Warn;
    }
    match r.state {
        Stage::In(State::Late | State::Failed | State::Unfinished) | Stage::Back(Back::Failed | Back::Reprove) => LineMark::Warn,
        Stage::Back(Back::Provable | Back::Finalizable) if r.l1_short == Some(true) => LineMark::Warn,
        Stage::Back(Back::Provable | Back::Finalizable) => LineMark::Ok,
        _ => LineMark::Busy,
    }
}

fn keys_of(s: &crate::settings::Settings, r: &Row, busy: bool) -> Vec<(&'static str, LineKey)> {
    let key = |word: Key, primary: bool, why: Option<String>| (KEY_NEXT, LineKey { word: t(word).to_string(), primary, why });
    let lit = || busy.then(String::new);
    let no_gas = || Some(crate::lang_own::fill_chain(Key::WdNoGasWhy, &chain_name(s, r.flow.to)));
    match r.state {
        Stage::In(State::Late | State::Unfinished) if !r.tx().is_empty() => vec![(KEY_COPY, LineKey { word: t(Key::BridgeCopyTx).to_string(), primary: false, why: None })],
        Stage::Back(Back::AwaitGame) => vec![key(Key::WdProveKey, false, Some(t(Key::WdAwaitWhy).to_string()))],
        Stage::Back(Back::Provable) => vec![key(Key::WdProveKey, true, if r.l1_short == Some(true) { no_gas() } else { lit() })],
        Stage::Back(Back::Reprove) => vec![key(Key::WdReproveKey, true, if r.l1_short == Some(true) { no_gas() } else { lit() })],
        Stage::Back(Back::Proven) => vec![key(Key::FlowClaim, false, Some(t(Key::WdProvenWhy).to_string()))],
        Stage::Back(Back::Finalizable) => vec![key(Key::FlowClaim, true, if r.l1_short == Some(true) { no_gas() } else { lit() })],
        _ => Vec::new(),
    }
}

fn head_of(s: &crate::settings::Settings, r: &Row) -> String {
    let amount = amount_said(r.flow.from, &r.flow.amount);
    if bridge::goes_back(&r.flow) {
        return crate::lang_own::fill_named(Key::FlowCrossHead, &["ETH", &chain_name(s, r.flow.to), &amount], &[1]);
    }
    crate::lang_own::fill_named(Key::BridgeLineHead, &[&amount, &chain_name(s, r.flow.to)], &[1])
}

pub fn lines(s: &crate::settings::Settings, rows: &[&Row], busy: bool) -> Vec<(crate::ethbridge::Line, Vec<&'static str>)> {
    rows.iter()
        .map(|r| {
            let (acts, keys): (Vec<&'static str>, Vec<LineKey>) = keys_of(s, r, busy).into_iter().unzip();
            (crate::ethbridge::Line { id: r.flow.id.clone(), head: head_of(s, r), sub: state_said(s, r), mark: mark_of(r), keys }, acts)
        })
        .collect()
}

