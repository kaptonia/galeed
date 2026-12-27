use galeed_store::global::{self, TokenRow};
use std::path::Path;

pub const FACTORY: [(u64, &str, &str, u8); 36] = [
    (MAINNET, "USDT", "0xdAC17F958D2ee523a2206206994597C13D831ec7", 6),
    (MAINNET, "USDC", "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48", 6),
    (MAINNET, "USDS", "0xdC035D45d973E3EC169d2276DDab16f1e407384F", 18),
    (MAINNET, "DAI", "0x6B175474E89094C44Da98b954EedeAC495271d0F", 18),
    (MAINNET, "PYUSD", "0x6c3ea9036406852006290770BEdFcAbA0e23A0e8", 6),
    (MAINNET, "FDUSD", "0xc5f0f7b66764F6ec8C8Dff7BA683102295E16409", 18),
    (MAINNET, "EURC", "0x1aBaEA1f7C830bD89Acc67eC4af516284b1bC33c", 6),
    (MAINNET, "USDe", "0x4c9EDD5852cd905f086C759E8383e09bff1E68B3", 18),
    (MAINNET, "WETH", "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2", 18),
    (MAINNET, "WBTC", "0x2260FAC5E5542a773Aa44fBCfeDf7C193bc2C599", 8),
    (SEPOLIA, "USDC", "0x1c7D4B196Cb0C7B01d743Fbc6116a902379C7238", 6),
    (SEPOLIA, "EURC", "0x08210F9170F89Ab7658F0B5E3fF39b0E03C594D4", 6),
    (SEPOLIA, "USDT", "0xaA8E23Fb1079EA71e0a56F48a2aA51851D8433D0", 6),
    (SEPOLIA, "WETH", "0xfFf9976782d46CC05630D1f6eBAb18b2324d6B14", 18),
    (SEPOLIA, "RPT", "0xc204f101fc22ffe8a4d372b7bb68d23926b0a1d1", 18),
    (OP_MAINNET, "USDC", "0x0b2C639c533813f4Aa9D7837CAf62653d097Ff85", 6),
    (OP_MAINNET, "USDT", "0x01bFF41798a0BcF287b996046Ca68b395DbC1071", 6),
    (OP_MAINNET, "DAI", "0xDA10009cBd5D07dd0CeCc66161FC93D7c9000da1", 18),
    (OP_MAINNET, "WETH", "0x4200000000000000000000000000000000000006", 18),
    (BASE, "USDC", "0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913", 6),
    (BASE, "EURC", "0x60a3E35Cc302bFA44Cb288Bc5a4F316Fdb1adb42", 6),
    (BASE, "WETH", "0x4200000000000000000000000000000000000006", 18),
    (HYPER_EVM, "USDC", "0xb88339CB7199b77E23DB6E890353E22632Ba630f", 6),
    (HYPER_EVM, "USDT", "0xB8CE59FC3717ada4C02eaDF9682A9e934F625ebb", 6),
    (ARBITRUM_ONE, "USDC", "0xaf88d065e77c8cC2239327C5EDb3A432268e5831", 6),
    (ARBITRUM_ONE, "USDT", "0xFd086bC7CD5C481DCC9C85ebE478A1C0b69FCbb9", 6),
    (ARBITRUM_ONE, "WETH", "0x82aF49447D8a07e3bd95BD0d56f35241523fBab1", 18),
    (POLYGON_POS, "USDC", "0x3c499c542cEF5E3811e1192ce70d8cC03d5c3359", 6),
    (POLYGON_POS, "USDT", "0xc2132D05D31c914a87C6611C10748AEb04B58e8F", 6),
    (AVALANCHE_C, "USDC", "0xB97EF9Ef8734C71904D8002F8b6Bc66Dd9c48a6E", 6),
    (AVALANCHE_C, "USDT", "0x9702230A8Ea53601f5cD2dc00fDBc13d4dF4A8c7", 6),
    (AVALANCHE_C, "EURC", "0xC891EB4cbdEFf6e073e859e987815Ed1505c2ACD", 6),
    (X_LAYER, "USDC", "0xB6CEceAB302E2E4948951eE7843FC24E92933061", 6),
    (X_LAYER, "USDT", "0x779Ded0c9e1022225f8E0630b35a9b54bE713736", 6),
    (MONAD, "USDC", "0x754704Bc059F8C67012fEd69BC8A327a5aafb603", 6),
    (MONAD, "USDT", "0xe7cd86e13AC4309349F30B3435a9d337750fC82D", 6),
];

const MAINNET: u64 = galeed_cli::names::MAINNET;
const SEPOLIA: u64 = galeed_cli::names::SEPOLIA;
const OP_MAINNET: u64 = galeed_cli::names::OP_MAINNET;
const BASE: u64 = 8453;
const HYPER_EVM: u64 = 999;
const ARBITRUM_ONE: u64 = 42161;
const POLYGON_POS: u64 = 137;
const AVALANCHE_C: u64 = 43114;
const X_LAYER: u64 = 196;
const MONAD: u64 = 143;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Coins {
    chain: u64,
    rows: std::sync::Arc<Vec<TokenRow>>,
}

impl Coins {
    pub fn new(chain: u64, rows: Vec<TokenRow>) -> Coins {
        Coins { chain, rows: std::sync::Arc::new(rows) }
    }

    pub fn chain(&self) -> u64 {
        self.chain
    }
}

impl std::ops::Deref for Coins {
    type Target = [TokenRow];
    fn deref(&self) -> &[TokenRow] {
        &self.rows
    }
}

impl IntoIterator for Coins {
    type Item = TokenRow;
    type IntoIter = std::vec::IntoIter<TokenRow>;
    fn into_iter(self) -> Self::IntoIter {
        std::sync::Arc::unwrap_or_clone(self.rows).into_iter()
    }
}

pub fn same_on(data: &Path, from: u64, token: &str, to: u64) -> Option<String> {
    same_in(&list(data, from), token, &list(data, to))
}

pub fn same_in(from: &[TokenRow], token: &str, to: &[TokenRow]) -> Option<String> {
    let t = from.iter().find(|r| r.address.eq_ignore_ascii_case(token.trim()))?;
    let d = t.decimals?;
    let mut alike = to.iter().filter(|r| r.label.trim() == t.label.trim() && r.decimals == Some(d));
    let one = alike.next()?;
    alike.next().is_none().then(|| one.address.to_ascii_lowercase())
}

pub fn checked_as(reading: Reading, decimals: u8) -> Result<bool, String> {
    match reading {
        Reading::NoCode => Err(R_NO_CODE.to_string()),
        Reading::OneNode => Err(crate::publish::SINGLE_SOURCE.to_string()),
        Reading::Decimals(said, _) if said != decimals => Err(crate::lang::with_detail(R_DECIMALS_MISMATCH, said.to_string())),
        Reading::Decimals(_, single) => Ok(single),
        Reading::NoDecimals | Reading::Unreachable => Err(galeed_cli::names::R_TOKEN_DECIMALS_UNREAD.to_string()),
    }
}

pub fn register(data: &Path, rows: &[TokenRow]) -> Result<(), String> {
    let mut chains: Vec<u64> = rows.iter().map(|r| r.chain).collect();
    chains.sort_unstable();
    chains.dedup();
    let _turn = crate::kept::changing();
    for chain in chains {
        let mut now = list(data, chain).to_vec();
        let before = now.len();
        for r in rows.iter().filter(|r| r.chain == chain) {
            if !now.iter().any(|t| t.address.eq_ignore_ascii_case(&r.address)) {
                now.push(TokenRow { address: r.address.to_ascii_lowercase(), ..r.clone() });
            }
        }
        if now.len() > before {
            write(data, chain, now)?;
        }
    }
    Ok(())
}

pub fn factory_here(chain: u64) -> impl Iterator<Item = (&'static str, &'static str, u8)> {
    FACTORY.iter().filter(move |(c, ..)| *c == chain).map(|(_, l, a, d)| (*l, *a, *d))
}

pub const R_BAD_ADDRESS: &str = "token-bad-address";
pub const R_REPEATED: &str = "token-repeated";
pub const R_LABEL_EMPTY: &str = "token-label-empty";
pub const R_IN_USE: &str = "token-in-use";
pub const R_UNKNOWN: &str = "token-unknown";
pub const R_NO_CODE: &str = "token-no-code";
pub const R_DECIMALS_BAD: &str = "token-decimals-bad";
pub const R_DECIMALS_MISMATCH: &str = "token-decimals-mismatch";

fn factory_decimals(chain: u64, address: &str) -> Option<u8> {
    factory_here(chain).find(|(_, a, _)| a.eq_ignore_ascii_case(address)).map(|(_, _, d)| d)
}

fn factory(chain: u64) -> Vec<TokenRow> {
    factory_here(chain)
        .map(|(l, a, d)| TokenRow { chain, address: a.to_ascii_lowercase(), label: l.to_string(), decimals: Some(d), decimals_source: global::DECIMALS_FACTORY.to_string(), single_source: false })
        .collect()
}

pub fn list(data: &Path, chain: u64) -> Coins {
    coins_in(global::read(data).ok().as_ref(), chain)
}

pub fn coins_in(g: Option<&global::Global>, chain: u64) -> Coins {
    let mut rows: Vec<TokenRow> = g.and_then(|g| g.tokens.as_ref()).into_iter().flatten().filter(|r| r.chain == chain).cloned().collect();
    let gone = g.map(removed).unwrap_or_default();
    for f in factory(chain) {
        if !rows.iter().any(|r| r.address.eq_ignore_ascii_case(&f.address)) && !gone.contains(&(chain, f.address.clone())) {
            rows.push(f);
        }
    }
    for r in &mut rows {
        if r.decimals_source.is_empty() || (r.decimals.is_none() && r.decimals_source != global::DECIMALS_PENDING) {
            match factory_decimals(chain, &r.address) {
                Some(d) => (r.decimals, r.decimals_source) = (Some(d), global::DECIMALS_FACTORY.to_string()),
                None if r.decimals.is_some() && !r.decimals_source.is_empty() => {}
                None => (r.decimals, r.decimals_source) = unread(),
            }
        }
    }
    Coins::new(chain, rows)
}

const REMOVED: &str = "tokensRemoved";

fn removed(g: &global::Global) -> Vec<(u64, String)> {
    use galeed::json::Value;
    let Some((_, Value::Arr(rows))) = g.extra.iter().find(|(k, _)| k == REMOVED) else { return Vec::new() };
    rows.iter().filter_map(|r| Some((r.get("chain")?.as_int()?, r.get("address")?.as_str()?.to_ascii_lowercase()))).collect()
}

fn note_removed(g: &mut global::Global, chain: u64, rows: &[TokenRow]) {
    use galeed::json::Value;
    let mut gone: Vec<(u64, String)> = removed(g).into_iter().filter(|(c, _)| *c != chain).collect();
    gone.extend(factory(chain).into_iter().filter(|f| !rows.iter().any(|r| r.address.eq_ignore_ascii_case(&f.address))).map(|f| (chain, f.address)));
    g.extra.retain(|(k, _)| k != REMOVED);
    if !gone.is_empty() {
        let row = |(c, a): (u64, String)| Value::Obj(vec![("address".to_string(), Value::Str(a)), ("chain".to_string(), Value::Int(c))]);
        g.extra.push((REMOVED.to_string(), Value::Arr(gone.into_iter().map(row).collect())));
    }
}

pub fn builtin(t: &TokenRow) -> bool {
    factory_decimals(t.chain, &t.address).is_some()
}

pub fn decimals_in(rows: &[TokenRow], address: &str) -> Option<u8> {
    rows.iter().find(|t| t.address.eq_ignore_ascii_case(address)).and_then(|t| t.decimals)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    NoCode,
    OneNode,
    NoDecimals,
    Decimals(u8, bool),
    Unreachable,
}

pub fn read_chain(w: &crate::publish::Wire, address: &str) -> Reading {
    let Ok((net, eps)) = crate::publish::net_with_wire(w) else { return Reading::Unreachable };
    let reading = galeed_chain::consensus::at_head(&net.wire, &eps, w.chain_id, galeed_venue::deployment::CODE_METHOD, vec![galeed::json::Value::Str(address.to_string())]);
    let code = match (reading.agreed_value(), reading.single_source_value()) {
        (Some(v), _) | (None, Some(v)) => v.as_str().and_then(galeed_venue::deployment::code_bytes),
        _ => return Reading::Unreachable,
    };
    match code {
        None => Reading::Unreachable,
        Some(c) if c.is_empty() && reading.agreed_value().is_some() => Reading::NoCode,
        Some(c) if c.is_empty() => Reading::OneNode,
        Some(_) => match galeed_venue::read::decimals(&net.wire, &eps, w.chain_id, address) {
            Ok(d) => u8::try_from(d.value).ok().filter(|d| *d <= global::DECIMALS_MAX).map_or(Reading::NoDecimals, |n| Reading::Decimals(n, d.sourcing == galeed_chain::consensus::SOURCING_SINGLE)),
            Err(_) => Reading::NoDecimals,
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Added {
    Read,
    Pending,
    NeedsDecimals,
}

pub fn label_in(rows: &[TokenRow], address: &str) -> Option<String> {
    rows.iter().find(|t| t.address.eq_ignore_ascii_case(address)).map(|t| t.label.clone())
}

fn checked(data: &Path, chain: u64, address: &str, label: &str) -> Result<String, String> {
    let address = address.trim().to_ascii_lowercase();
    if !galeed::hexform::is_hex20(&address) {
        return Err(R_BAD_ADDRESS.to_string());
    }
    if label.trim().is_empty() {
        return Err(R_LABEL_EMPTY.to_string());
    }
    if list(data, chain).iter().any(|t| t.address.eq_ignore_ascii_case(&address)) {
        return Err(R_REPEATED.to_string());
    }
    Ok(address)
}

fn put(data: &Path, row: TokenRow) -> Result<(), String> {
    let _turn = crate::kept::changing();
    let mut now = list(data, row.chain).to_vec();
    if now.iter().any(|t| t.address.eq_ignore_ascii_case(&row.address)) {
        return Err(R_REPEATED.to_string());
    }
    let chain = row.chain;
    now.push(row);
    write(data, chain, now)
}

pub fn add(data: &Path, chain: u64, address: &str, label: &str, read: &dyn Fn(&str) -> Reading) -> Result<Added, String> {
    let address = checked(data, chain, address, label)?;
    let row = |decimals: Option<u8>, source: &str, single: bool| TokenRow { chain, address: address.clone(), label: label.trim().to_string(), decimals, decimals_source: source.to_string(), single_source: single };
    let (r, added) = match read(&address) {
        Reading::NoCode => return Err(R_NO_CODE.to_string()),
        Reading::OneNode => return Err(crate::publish::SINGLE_SOURCE.to_string()),
        Reading::NoDecimals => return Ok(Added::NeedsDecimals),
        Reading::Decimals(d, single) => (row(Some(d), global::DECIMALS_CHAIN, single), Added::Read),
        Reading::Unreachable => {
            let (d, source) = unread();
            (row(d, &source, false), Added::Pending)
        }
    };
    put(data, r)?;
    Ok(added)
}

fn unread() -> (Option<u8>, String) {
    (None, global::DECIMALS_PENDING.to_string())
}


pub fn decimals_typed(text: &str) -> Result<u8, String> {
    text.trim().parse::<u8>().ok().filter(|d| *d <= global::DECIMALS_MAX).ok_or_else(|| R_DECIMALS_BAD.to_string())
}

pub fn add_typed(data: &Path, chain: u64, address: &str, label: &str, decimals: &str, read: Option<&dyn Fn(&str) -> Reading>) -> Result<(), String> {
    let d = decimals_typed(decimals)?;
    let Some(read) = read else { return add_manual(data, chain, address, label, decimals) };
    let address = checked(data, chain, address, label)?;
    let (source, single) = match read(&address) {
        Reading::NoCode => return Err(R_NO_CODE.to_string()),
        Reading::OneNode => return Err(crate::publish::SINGLE_SOURCE.to_string()),
        Reading::Unreachable => return Err(galeed_cli::names::R_TOKEN_DECIMALS_UNREAD.to_string()),
        Reading::Decimals(said, _) if said != d => return Err(crate::lang::with_detail(R_DECIMALS_MISMATCH, said.to_string())),
        Reading::Decimals(_, single) => (global::DECIMALS_CHAIN, single),
        Reading::NoDecimals => (global::DECIMALS_MANUAL, false),
    };
    put(data, TokenRow { chain, address, label: label.trim().to_string(), decimals: Some(d), decimals_source: source.to_string(), single_source: single })
}

pub fn table_unread(data: &Path) -> Option<String> {
    match global::read(data) {
        Err(e) if !matches!(e, global::GlobalError::Absent) => Some(e.kind().to_string()),
        _ => None,
    }
}

pub fn chain_here(data: &Path, account: Option<&str>, picked: Option<u64>) -> Result<u64, String> {
    let set = account.and_then(|a| crate::endpoints::home_chains(data, a)).unwrap_or_default();
    match picked.filter(|c| set.contains(c)) {
        Some(c) => Ok(c),
        None => chain_of(data, account),
    }
}

pub fn chain_of(data: &Path, account: Option<&str>) -> Result<u64, String> {
    crate::cli_app::chain_taken(account.and_then(|a| crate::endpoints::home_chain(data, a))).ok_or_else(|| galeed_cli::chain::R_CHAIN_UNSET.to_string())
}

pub fn add_manual(data: &Path, chain: u64, address: &str, label: &str, decimals: &str) -> Result<(), String> {
    let d = decimals_typed(decimals)?;
    let address = checked(data, chain, address, label)?;
    put(data, TokenRow { chain, address, label: label.trim().to_string(), decimals: Some(d), decimals_source: global::DECIMALS_MANUAL.to_string(), single_source: false })
}

pub fn set_manual(data: &Path, chain: u64, address: &str, decimals: &str) -> Result<(), String> {
    let d = decimals_typed(decimals)?;
    let _turn = crate::kept::changing();
    let mut now = list(data, chain).to_vec();
    let row = now.iter_mut().find(|t| t.address.eq_ignore_ascii_case(address)).ok_or_else(|| R_UNKNOWN.to_string())?;
    if row.decimals_source != global::DECIMALS_MANUAL && row.decimals_source != global::DECIMALS_PENDING {
        return if row.decimals == Some(d) { Ok(()) } else { Err(R_DECIMALS_MISMATCH.to_string()) };
    }
    (row.decimals, row.decimals_source) = (Some(d), global::DECIMALS_MANUAL.to_string());
    write(data, chain, now)
}

pub fn fill_pending(data: &Path, chain: u64, read: &dyn Fn(&str) -> Reading) -> Result<usize, String> {
    fill_pending_unread(data, chain, read).map(|(settled, _)| settled)
}

pub fn fill_each(data: &Path, lines: &[crate::publish::Wire]) -> Result<(usize, Vec<(u64, usize)>), String> {
    let (mut filled, mut unread) = (0, Vec::new());
    for w in lines {
        let (n, left) = fill_pending_unread(data, w.chain_id, &|address| read_chain(w, address))?;
        filled += n;
        if left > 0 {
            unread.push((w.chain_id, left));
        }
    }
    Ok((filled, unread))
}

pub fn fill_pending_unread(data: &Path, chain: u64, read: &dyn Fn(&str) -> Reading) -> Result<(usize, usize), String> {
    let pending = |r: &TokenRow| r.decimals_source == global::DECIMALS_PENDING;
    let (mut said, mut unread) = (Vec::new(), 0);
    for r in list(data, chain).into_iter().filter(pending) {
        match read(&r.address) {
            Reading::Decimals(d, single) => said.push((r.address, d, single)),
            Reading::Unreachable | Reading::OneNode => unread += 1,
            Reading::NoCode | Reading::NoDecimals => {}
        }
    }
    let _turn = crate::kept::changing();
    let mut now = list(data, chain).to_vec();
    let mut settled = 0;
    for r in now.iter_mut().filter(|r| pending(r)) {
        if let Some((_, d, single)) = said.iter().find(|(a, ..)| a.eq_ignore_ascii_case(&r.address)) {
            (r.decimals, r.decimals_source, r.single_source) = (Some(*d), global::DECIMALS_CHAIN.to_string(), *single);
            settled += 1;
        }
    }
    if settled > 0 {
        write(data, chain, now)?;
    }
    Ok((settled, unread))
}

pub fn remove(data: &Path, chain: u64, address: &str) -> Result<(), String> {
    let _turn = crate::kept::changing();
    let now = list(data, chain).to_vec();
    if !now.iter().any(|t| t.address.eq_ignore_ascii_case(address)) {
        return Err(R_UNKNOWN.to_string());
    }
    if !used_in(data, chain, address).is_empty() {
        return Err(R_IN_USE.to_string());
    }
    write(data, chain, now.into_iter().filter(|t| !t.address.eq_ignore_ascii_case(address)).collect())
}

fn write(data: &Path, chain: u64, rows: Vec<TokenRow>) -> Result<(), String> {
    global::update(data, |g| {
        let kept = g.tokens.iter().flatten().filter(|r| r.chain != chain).cloned();
        g.tokens = Some(rows.iter().cloned().chain(kept).collect());
        note_removed(g, chain, &rows);
        Ok(())
    })
    .map_err(|e| e.kind().to_string())
}

fn names_token(key: &str, cells: &[String], words: &str, address: &str) -> bool {
    let address = address.trim().to_ascii_lowercase();
    let padded = format!("{}{}", "0".repeat(24), address.trim_start_matches("0x"));
    key.split(crate::amanah::KEY_SEP).nth(2).is_some_and(|t| t.eq_ignore_ascii_case(&address))
        || cells.iter().any(|c| c.trim().eq_ignore_ascii_case(&address))
        || words.as_bytes().chunks(64).any(|w| w.eq_ignore_ascii_case(padded.as_bytes()))
}

pub fn quoted_by(data: &Path, account: &str, chain: u64, address: &str) -> Vec<String> {
    let on = |key: &str| key.split(crate::amanah::KEY_SEP).next().and_then(|c| c.parse::<u64>().ok()) == Some(chain);
    let mut keys = Vec::new();
    let rows = crate::ledger::read(data, account).rows().map(|r| r.to_vec()).unwrap_or_default();
    if let Some(latest) = crate::amanah::versions(&rows).into_iter().max_by_key(|v| v.seq) {
        if let Some(galeed::json::Value::Obj(quotes)) = latest.body.get(crate::amanah::member::QUOTES) {
            for (k, v) in quotes.iter().filter(|(k, _)| on(k)) {
                let words = v.as_str().unwrap_or_default().trim_start_matches("0x");
                if names_token(k, &[], words, address) {
                    keys.push(k.clone());
                }
            }
        }
    }
    for d in crate::amanah::Draft::read(data, account).into_iter().chain(crate::roster::Draft::read(data, account).map(|r| r.terms_draft)) {
        keys.extend(d.quotes.iter().filter(|q| on(&q.key) && names_token(&q.key, &q.cells, "", address)).map(|q| q.key.clone()));
    }
    keys.sort();
    keys.dedup();
    keys
}

pub fn listed(data: &Path, account: Option<&str>, chains: &[u64]) -> galeed::json::Value {
    use galeed::json::Value;
    let s = |x: &str| Value::Str(x.to_string());
    Value::Arr(
        chains
            .iter()
            .flat_map(|c| list(data, *c))
            .map(|r| {
                let quotes = account.map(|a| quoted_by(data, a, r.chain, &r.address)).unwrap_or_default();
                Value::Obj(vec![
                    ("address".to_string(), s(&r.address)),
                    ("builtin".to_string(), Value::Bool(builtin(&r))),
                    ("chain".to_string(), Value::Int(r.chain)),
                    ("decimals".to_string(), r.decimals.map_or(Value::Null, |d| Value::Int(u64::from(d)))),
                    ("decimalsSource".to_string(), s(&r.decimals_source)),
                    ("label".to_string(), s(&r.label)),
                    ("quotes".to_string(), Value::Arr(quotes.into_iter().map(Value::Str).collect())),
                ])
            })
            .collect(),
    )
}

pub fn used_in(data: &Path, chain: u64, address: &str) -> Vec<String> {
    galeed_store::identity::list(data).into_iter().filter(|a| !quoted_by(data, a, chain, address).is_empty()).map(|a| format!("quotes:{a}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHAIN: u64 = MAINNET;

    fn tmp(n: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("tokens-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_list_reads_each_chain_asked_with_the_quotes_naming_each_token_and_a_named_token_is_not_removed() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x63; 16], "judge");
        let me = crate::account::root_of(&d, &me);
        let (one, two) = (31_337u64, 424_242u64);
        let (a, b, c) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000b2", "0x00000000000000000000000000000000000000c3");
        add_manual(&d, one, a, "美元券", "6").unwrap();
        add_manual(&d, two, b, "中文币", "18").unwrap();
        add_manual(&d, two, c, "C", "6").unwrap();
        let code = format!("0x{}", "9f".repeat(32));
        let key = crate::amanah::quote_key(two, &code, Some(b));
        let draft = crate::amanah::Draft { quotes: vec![crate::amanah::Quote::blank(&key, "(address token)")], ..Default::default() };
        draft.write(&d, &me).expect("the draft");
        let rows = |chains: &[u64]| match listed(&d, Some(&me), chains) {
            galeed::json::Value::Arr(a) => a,
            other => panic!("{other:?}"),
        };
        let cell = |r: &galeed::json::Value, k: &str| r.get(k).cloned();
        let both = rows(&[one, two]);
        assert_eq!(both.iter().map(|r| (cell(r, "chain"), cell(r, "address"))).collect::<Vec<_>>(), vec![
            (Some(galeed::json::Value::Int(one)), Some(galeed::json::Value::Str(a.into()))),
            (Some(galeed::json::Value::Int(two)), Some(galeed::json::Value::Str(b.into()))),
            (Some(galeed::json::Value::Int(two)), Some(galeed::json::Value::Str(c.into()))),
        ]);
        let of = |addr: &str| both.iter().find(|r| r.get("address").and_then(galeed::json::Value::as_str) == Some(addr)).cloned().expect("listed");
        assert_eq!(cell(&of(b), "quotes"), Some(galeed::json::Value::Arr(vec![galeed::json::Value::Str(key.clone())])), "the draft's quote names it");
        assert_eq!(cell(&of(c), "quotes"), Some(galeed::json::Value::Arr(vec![])));
        assert_eq!((cell(&of(b), "label"), cell(&of(b), "decimals"), cell(&of(b), "decimalsSource"), cell(&of(b), "builtin")), (Some(galeed::json::Value::Str("中文币".into())), Some(galeed::json::Value::Int(18)), Some(galeed::json::Value::Str("manual".into())), Some(galeed::json::Value::Bool(false))));
        assert_eq!(rows(&[two]).len(), 2, "one chain asked: its rows alone");
        assert_eq!(quoted_by(&d, &me, one, b), Vec::<String>::new(), "a quote on another chain is not this chain's");
        assert_eq!(remove(&d, two, b), Err(R_IN_USE.to_string()));
        remove(&d, two, c).expect("named by no quote");
        assert_eq!(rows(&[two]).len(), 1);
    }

    #[test]
    fn a_token_is_kept_while_a_quote_on_its_chain_names_it_in_any_seats_latest_version_or_covenant_draft() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x64; 16], "judge");
        let signer = crate::account::Signer::of(&d, &me);
        let me = crate::account::root_of(&d, &me);
        let other = galeed_cli::vault_own::port().add_words(&[0x65; 16], "judge", "", 1).expect("a second seat");
        crate::desk_port::bench::on_first_row(&d, &other);
        let other = crate::account::root_of(&d, &other);
        let (one, two) = (31_337u64, 424_242u64);
        let (a, b, c) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000b2", "0x00000000000000000000000000000000000000c3");
        let guild = galeed_cli::vault_own::port().add_words(&[0x66; 16], "guild", "", 1).expect("a guild seat");
        crate::desk_port::bench::on_first_row(&d, &guild);
        let guild = crate::account::root_of(&d, &guild);
        let e = "0x00000000000000000000000000000000000000e5";
        for (chain, t) in [(one, a), (one, b), (one, c), (two, c), (one, e)] {
            add_manual(&d, chain, t, "T", "6").unwrap();
        }
        let code = format!("0x{}", "9f".repeat(32));
        let quote = |chain: u64, t: &str| crate::amanah::Quote::blank(&crate::amanah::quote_key(chain, &code, Some(t)), "(address token)");
        let (root, dir) = crate::publish::ledger_at(&d, &me).expect("its ledger");
        let genesis = galeed::json::Value::Obj(vec![(galeed_cli::names::B_STATEMENT_MD.to_string(), galeed::json::Value::Str("seat".into()))]);
        for (entry_type, body) in [(galeed::body::GENESIS, genesis), (galeed::body::AMANAH, crate::amanah::Draft { version: 1, text_md: "terms".into(), quotes: vec![quote(one, a)], ..Default::default() }.body())] {
            let minted = galeed_cli::v1::mint(galeed_cli::v1::Mint { key: crate::publish::signing_key(&d, &signer).expect("the seat's key"), root: root.clone(), dir: dir.clone(), entry_type, body });
            assert_eq!(minted.get(galeed_cli::names::K_OK), Some(&galeed::json::Value::Bool(true)), "{minted:?}");
        }
        crate::amanah::Draft { quotes: vec![quote(two, c)], ..Default::default() }.write(&d, &me).expect("this seat's draft");
        crate::amanah::Draft { quotes: vec![quote(one, b)], ..Default::default() }.write(&d, &other).expect("the other seat's draft");
        assert_eq!(quoted_by(&d, &me, one, a).len(), 1, "named by this seat's latest version alone");
        assert_eq!(remove(&d, one, a), Err(R_IN_USE.to_string()), "what the token sheet counts as used is not removed");
        assert_eq!((quoted_by(&d, &me, one, b).len(), quoted_by(&d, &other, one, b).len()), (0, 1));
        assert_eq!(remove(&d, one, b), Err(R_IN_USE.to_string()), "a quote of another seat on this machine keeps it");
        assert_eq!(used_in(&d, one, b), vec![format!("quotes:{other}")]);
        crate::roster::Draft { terms_draft: crate::amanah::Draft { quotes: vec![quote(one, e)], ..Default::default() }, ..Default::default() }.write(&d, &guild).expect("the guild's covenant draft");
        assert_eq!((quoted_by(&d, &guild, one, e).len(), used_in(&d, one, e)), (1, vec![format!("quotes:{guild}")]), "the guild's covenant draft counts as the judge's draft does");
        assert_eq!(remove(&d, one, e), Err(R_IN_USE.to_string()));
        assert_eq!(remove(&d, two, c), Err(R_IN_USE.to_string()));
        remove(&d, one, c).expect("the same address on another chain is named there, not here");
        assert!(!list(&d, one).iter().any(|r| r.address == c) && list(&d, two).iter().any(|r| r.address == c));
    }

    #[test]
    fn a_token_table_that_does_not_read_is_said_by_name() {
        let d = tmp("unread");
        assert_eq!(table_unread(&d), None, "never written");
        let at = galeed_store::places::global_settings_path(&d);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, b"not the settings").unwrap();
        assert!(table_unread(&d).is_some(), "there and unreadable: its name");
        assert!(include_str!("window/desk_settings.rs").contains("if let Some(why) = s.tokens_unread.clone() {"), "设置页照说");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_token_row_is_written_under_the_one_chain_reading_or_refused_chain_unset() {
        let d = tmp("chain-of");
        let me = "0x00000000000000000000000000000000000000b2";
        assert_eq!(chain_of(&d, None), Err(galeed_cli::chain::R_CHAIN_UNSET.to_string()), "no account in use");
        let sepolia = galeed_cli::chain::ROWS[1].id;
        crate::archive::bed(&d, me).unwrap();
        crate::endpoints::write(&d, me, &crate::endpoints::table(sepolia, &["http://127.0.0.1:9".to_string()], None)).unwrap();
        assert_eq!(chain_of(&d, Some(me)), Ok(sepolia), "the account's chain, as the window reads it");
        let window = include_str!("desk_action.rs");
        assert_eq!(window.matches("crate::tokens::chain_here(&s.data, s.account().as_deref(), s.tokens_chain)").count(), 3, "窗口三动作同调");
        assert_eq!(chain_here(&d, Some(me), Some(424_999)), Ok(sepolia), "选的链不在家的集合里:照旧取家的链");
        assert!(!window.contains("tokens::add_manual(&s.data, s.seat_chain()") && !window.contains("tokens::remove(&s.data, s.seat_chain()"), "窗口不另取链");
        let cli = include_str!("cli_app.rs");
        let body = &cli[cli.find("fn token_chain(").unwrap()..];
        let body = &body[..body.find("\n}\n").unwrap()];
        assert!(body.contains("crate::tokens::chain_of(") && !body.contains("FIXED"), "命令行同调,不另设兜底");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn sepolia_lists_five_stable_and_wrapped_tokens_and_a_label_has_one_decimals_on_every_chain() {
        let sepolia: Vec<&str> = factory_here(SEPOLIA).map(|(l, ..)| l).collect();
        assert_eq!(sepolia, vec!["USDC", "EURC", "USDT", "WETH", "RPT"], "测试网预置五种,依此次序");
        for (c, l, _, d) in FACTORY {
            for (c2, l2, _, d2) in FACTORY {
                if l == l2 {
                    assert_eq!(d, d2, "同标签各链小数位相同,报价照搬换币不改金额:{l} 在 {c} 与 {c2}");
                }
            }
        }
        let usdc = FACTORY.iter().find(|(c, l, ..)| *c == SEPOLIA && *l == "USDC").map(|(_, _, a, _)| a.to_ascii_lowercase()).unwrap();
        let d = tmp("same-factory");
        assert_eq!(same_on(&d, MAINNET, "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48", SEPOLIA), Some(usdc), "主网 USDC 在 Sepolia 上对得上");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_factory_rows_are_distinct_addresses_with_their_decimals_and_a_build_lists_only_its_chains() {
        let mut a: Vec<(u64, String)> = FACTORY.iter().map(|(c, _, x, _)| (*c, x.to_ascii_lowercase())).collect();
        a.sort();
        a.dedup();
        assert_eq!(a.len(), FACTORY.len());
        assert!(FACTORY.iter().all(|(_, _, x, d)| galeed::hexform::is_hex20(&x.to_ascii_lowercase()) && *d <= global::DECIMALS_MAX));
        let d = tmp("factory");
        let listed = list(&d, CHAIN);
        assert_eq!(listed.len(), factory_here(CHAIN).count(), "列的正是本线那条链的出厂行");
        assert!(listed.iter().all(|r| r.chain == CHAIN && r.decimals.is_some() && r.decimals_source == global::DECIMALS_FACTORY), "出厂行照表带小数位");
        for (chain, _, address, decimals) in FACTORY {
            let want = (chain == CHAIN).then_some(decimals);
            assert_eq!(decimals_in(&list(&d, CHAIN), &address.to_ascii_lowercase()), want, "别链的出厂地址在本线不认:{address}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn adding_ends_three_ways_and_a_pending_row_is_read_again() {
        let d = tmp("add");
        let a = |n: u8| format!("0x{:040x}", n);
        assert_eq!(add(&d, CHAIN, &a(1), "无码", &|_| Reading::NoCode).unwrap_err(), R_NO_CODE, "无码即拒");
        assert_eq!(add(&d, CHAIN, &a(2), "不答", &|_| Reading::NoDecimals), Ok(Added::NeedsDecimals), "有码不答即手填");
        let base = factory_here(CHAIN).count();
        assert_eq!(list(&d, CHAIN).len(), base, "要手填的那一种还没登载");
        assert_eq!(add_manual(&d, CHAIN, &a(2), "不答", "78").unwrap_err(), R_DECIMALS_BAD);
        add_manual(&d, CHAIN, &a(2), "不答", "4").unwrap();
        assert_eq!(add(&d, CHAIN, &a(3), "十八位", &|_| Reading::Decimals(18, false)), Ok(Added::Read));
        assert_eq!(add(&d, CHAIN, &a(4), "六位单源", &|_| Reading::Decimals(6, true)), Ok(Added::Read));
        assert_eq!(add(&d, CHAIN, &a(5), "八位", &|_| Reading::Decimals(8, false)), Ok(Added::Read));
        assert_eq!(add(&d, CHAIN, &a(6), "不通", &|_| Reading::Unreachable), Ok(Added::Pending), "端点不通即照登载、待读链");
        let row = |n: u8| list(&d, CHAIN).into_iter().find(|r| r.address == a(n)).unwrap();
        assert_eq!((row(2).decimals, row(2).decimals_source.as_str()), (Some(4), global::DECIMALS_MANUAL));
        assert_eq!((row(3).decimals, row(3).decimals_source.as_str(), row(3).single_source), (Some(18), global::DECIMALS_CHAIN, false));
        assert!(row(4).single_source, "只一家读成照样落表,标单源");
        assert_eq!((row(6).decimals, row(6).decimals_source.as_str()), (None, global::DECIMALS_PENDING));
        assert_eq!(fill_pending(&d, CHAIN, &|_| Reading::Unreachable), Ok(0), "还是不通即照旧待读");
        assert_eq!(fill_pending(&d, CHAIN, &|_| Reading::Decimals(6, false)), Ok(1), "有链即读补");
        assert_eq!((row(6).decimals, row(6).decimals_source.as_str()), (Some(6), global::DECIMALS_CHAIN));
        set_manual(&d, CHAIN, &a(2), "5").unwrap();
        assert_eq!(row(2).decimals, Some(5), "手填的可改");
        assert_eq!(set_manual(&d, CHAIN, &a(3), "5").unwrap_err(), R_DECIMALS_MISMATCH, "链上读成的不手改,另填的位数照与链上不符拒");
        assert_eq!(set_manual(&d, CHAIN, &a(3), "18"), Ok(()), "与链上相同即无可改");
        assert_eq!((row(3).decimals, row(3).decimals_source.as_str()), (Some(18), global::DECIMALS_CHAIN));
        assert_eq!(set_manual(&d, CHAIN, &a(3), "78").unwrap_err(), R_DECIMALS_BAD);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn typed_decimals_are_checked_against_the_chain_given_a_line() {
        let d = tmp("typed");
        let a = |n: u8| format!("0x{:040x}", n);
        let said = |r: Reading| move |_: &str| r;
        let off = add_typed(&d, CHAIN, &a(1), "错位", "6", Some(&said(Reading::Decimals(18, false)))).unwrap_err();
        assert_eq!(off, crate::lang::with_detail(R_DECIMALS_MISMATCH, "18"));
        assert!(list(&d, CHAIN).iter().all(|t| !t.address.eq_ignore_ascii_case(&a(1))), "不符一行不落");
        assert_eq!(add_typed(&d, CHAIN, &a(2), "无码", "6", Some(&said(Reading::NoCode))).unwrap_err(), R_NO_CODE);
        assert_eq!(add_typed(&d, CHAIN, &a(3), "读不成", "6", Some(&said(Reading::Unreachable))).unwrap_err(), galeed_cli::names::R_TOKEN_DECIMALS_UNREAD);
        add_typed(&d, CHAIN, &a(4), "相符", "18", Some(&said(Reading::Decimals(18, false)))).unwrap();
        add_typed(&d, CHAIN, &a(5), "无小数位", "4", Some(&said(Reading::NoDecimals))).unwrap();
        add_typed(&d, CHAIN, &a(6), "无线", "9", None).unwrap();
        let row = |n: u8| list(&d, CHAIN).into_iter().find(|t| t.address.eq_ignore_ascii_case(&a(n))).expect("listed");
        assert_eq!((row(4).decimals, row(4).decimals_source.as_str()), (Some(18), global::DECIMALS_CHAIN));
        assert_eq!((row(5).decimals, row(5).decimals_source.as_str()), (Some(4), global::DECIMALS_MANUAL));
        assert_eq!((row(6).decimals, row(6).decimals_source.as_str()), (Some(9), global::DECIMALS_MANUAL));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_older_file_without_decimals_is_settled_on_reading() {
        let d = tmp("old");
        let (label, address, settled) = match factory_here(CHAIN).next() {
            Some((l, a, d)) => (l, a, (Some(d), global::DECIMALS_FACTORY)),
            None => ("Old", "0x1111111111111111111111111111111111111111", (None, global::DECIMALS_PENDING)),
        };
        let bytes = format!(r#"{{"active.guild":null,"active.judge":null,"active.verifier":null,"formatVersion":1,"language":null,"lastExport":null,"lastSeat":null,"order":[],"ready":{{"guild":false,"judge":false,"verifier":false}},"tokens":[{{"address":"{}","chainId":{CHAIN},"label":"{label}"}},{{"address":"0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4c","chainId":{CHAIN},"label":"Mine"}}],"ui":null}}"#, address.to_ascii_lowercase());
        std::fs::write(d.join(galeed_store::places::GLOBAL_SETTINGS), bytes).unwrap();
        let rows = list(&d, CHAIN);
        assert_eq!(rows.iter().filter(|r| r.label == "Mine" || r.address.eq_ignore_ascii_case(address)).count(), 2, "{rows:?}");
        assert_eq!((rows[0].decimals, rows[0].decimals_source.as_str()), settled, "出厂币照表补,别的待读链");
        assert_eq!((rows[1].decimals, rows[1].decimals_source.as_str()), (None, global::DECIMALS_PENDING), "自添的按待读链走");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_added_token_survives_the_write_and_read_back_with_the_factory_ten() {
        let d = tmp("rt");
        add(&d, CHAIN, "0x5A0b54D5dc17e0AadC383d2db43B0a0D3E029c4c", "测试币", &|_| Reading::Decimals(18, false)).unwrap();
        let base = factory_here(CHAIN).count();
        assert_eq!(list(&d, CHAIN).len(), base + 1, "出厂行与自添那一种写回读得回");
        assert_eq!(add(&d, CHAIN, "0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4c", "又一次", &|_| Reading::Decimals(18, false)).unwrap_err(), R_REPEATED);
        remove(&d, CHAIN, "0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4c").unwrap();
        assert_eq!(list(&d, CHAIN).len(), base);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_row_for_another_chain_is_not_listed_and_kept_as_it_was() {
        let d = tmp("other");
        let (label, address) = factory_here(CHAIN).next().map_or(("Mine", "0x1111111111111111111111111111111111111111"), |(l, a, _)| (l, a));
        let bytes = format!(r#"{{"active.guild":null,"active.judge":null,"active.verifier":null,"formatVersion":1,"language":null,"lastExport":null,"lastSeat":null,"order":[],"ready":{{"guild":false,"judge":false,"verifier":false}},"tokens":[{{"address":"{}","chainId":{CHAIN},"label":"{label}"}},{{"address":"0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4c","chainId":31337,"label":"Anvil"}}],"ui":null}}"#, address.to_ascii_lowercase());
        std::fs::write(d.join(galeed_store::places::GLOBAL_SETTINGS), bytes).unwrap();
        assert_eq!(list(&d, CHAIN).iter().map(|r| r.label.as_str()).collect::<Vec<_>>(), factory_here(CHAIN).map(|(l, _, _)| l).collect::<Vec<_>>(), "别的链那一行不列");
        assert_eq!(list(&d, CHAIN)[0].label, label);
        assert_eq!(label_in(&list(&d, CHAIN), "0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4c"), None);
        add(&d, CHAIN, "0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4c", "主网同址", &|_| Reading::Decimals(18, false)).unwrap();
        let on_disk = global::read(&d).unwrap().tokens.unwrap();
        assert_eq!(on_disk.iter().filter(|r| r.chain == 31337).count(), 1, "旧那一行照原样留在盘上");
        assert!(list(&d, CHAIN).iter().all(|r| r.chain == CHAIN));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_built_in_token_is_listed_beside_the_rows_kept_and_a_removed_one_stays_removed() {
        let d = tmp("builtin");
        let mine = "0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4c";
        let usdc = "0x0b2c639c533813f4aa9d7837caf62653d097ff85";
        let old = format!(r#"{{"formatVersion":1,"lastExport":null,"tokens":[{{"address":"{mine}","chainId":{OP_MAINNET},"decimals":6,"decimalsSource":"manual","label":"Mine"}}]}}"#);
        std::fs::write(d.join(galeed_store::places::GLOBAL_SETTINGS), old).unwrap();
        let has = |a: &str| list(&d, OP_MAINNET).iter().any(|r| r.address == a);
        assert!(has(mine) && has(usdc), "victim: one whose saved table was written before the built-in tokens of that chain: {:?}", list(&d, OP_MAINNET));
        remove(&d, OP_MAINNET, usdc).unwrap();
        assert!(!has(usdc) && has(mine), "removed: it does not come back");
        add(&d, OP_MAINNET, "0x1111111111111111111111111111111111111111", "Later", &|_| Reading::Decimals(6, false)).unwrap();
        assert!(!has(usdc), "nor with the next token added");
        add(&d, OP_MAINNET, usdc, "USDC", &|_| Reading::Decimals(6, false)).unwrap();
        assert!(has(usdc), "added again: listed");
        assert!(list(&d, CHAIN).iter().any(|r| r.label == "USDC"), "one chain's removal is not another's");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn op_mainnets_factory_rows_are_the_addresses_read_on_that_chain() {
        let op: Vec<(&str, String, u8)> = factory_here(OP_MAINNET).map(|(l, a, d)| (l, a.to_ascii_lowercase(), d)).collect();
        assert_eq!(
            op,
            vec![
                ("USDC", "0x0b2c639c533813f4aa9d7837caf62653d097ff85".to_string(), 6),
                ("USDT", "0x01bff41798a0bcf287b996046ca68b395dbc1071".to_string(), 6),
                ("DAI", "0xda10009cbd5d07dd0cecc66161fc93d7c9000da1".to_string(), 18),
                ("WETH", "0x4200000000000000000000000000000000000006".to_string(), 18),
            ],
            "四行:USDT 为 USDT0 官方那一枚,WBTC 去掉"
        );
        let mut seen: Vec<(u64, String)> = FACTORY.iter().map(|(c, _, a, _)| (*c, a.to_ascii_lowercase())).collect();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), FACTORY.len(), "一链一址只一行");
    }

    #[test]
    fn the_five_tokens_on_the_ten_busiest_evm_chains_are_listed_once_a_home_has_the_chain_and_carry_by_label() {
        let added: Vec<(u64, &str)> = FACTORY.iter().filter(|(c, ..)| ![MAINNET, SEPOLIA, OP_MAINNET].contains(c)).map(|(c, l, ..)| (*c, *l)).collect();
        assert_eq!(added.len(), 17, "新加七条链 17 行");
        let chains: std::collections::BTreeSet<u64> = added.iter().map(|(c, _)| *c).collect();
        assert_eq!(chains, [BASE, HYPER_EVM, ARBITRUM_ONE, POLYGON_POS, AVALANCHE_C, X_LAYER, MONAD].into_iter().collect(), "七条链");
        assert!(added.iter().all(|(_, l)| ["USDT", "USDC", "EURC", "WETH", "WBTC"].contains(l)), "标签只用五个词:{added:?}");
        let d = tmp("t28");
        let arb: Vec<String> = list(&d, ARBITRUM_ONE).iter().map(|r| r.label.clone()).collect();
        assert_eq!(arb, vec!["USDC", "USDT", "WETH"], "链表外的链(家里添了即读这一张)列出它的预置行");
        assert!(list(&d, ARBITRUM_ONE).iter().all(|r| r.chain == ARBITRUM_ONE && r.decimals_source == global::DECIMALS_FACTORY));
        assert_eq!(coins_in(Some(&global::Global { tokens: Some(Vec::new()), ..Default::default() }), ARBITRUM_ONE).len(), 3, "币种页与 token-list --chain 同读");
        let usdc_1 = "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48";
        assert_eq!(same_on(&d, MAINNET, usdc_1, ARBITRUM_ONE).as_deref(), Some("0xaf88d065e77c8cc2239327c5edb3a432268e5831"), "主网 USDC 照搬到 Arbitrum One 的 USDC");
        assert_eq!(same_on(&d, MAINNET, "0xdAC17F958D2ee523a2206206994597C13D831ec7", BASE), None, "Base 表里没有 USDT:照搬具名不带");
        assert_eq!(same_on(&d, MAINNET, "0x2260FAC5E5542a773Aa44fBCfeDf7C193bc2C599", BASE), None, "Base 表里没有 WBTC");
        assert_eq!(same_on(&d, MAINNET, usdc_1, BASE).as_deref(), Some("0x833589fcd6edb6e08f4c7c32d4f71b54bda02913"), "USDC 对得上");
        assert_eq!(same_on(&d, MAINNET, "0x2260FAC5E5542a773Aa44fBCfeDf7C193bc2C599", OP_MAINNET), None, "OP 的 WBTC 已去掉");
        assert_eq!(same_on(&d, MAINNET, "0xdAC17F958D2ee523a2206206994597C13D831ec7", OP_MAINNET).as_deref(), Some("0x01bff41798a0bcf287b996046ca68b395dbc1071"), "OP 的 USDT 是 USDT0 官方那一枚");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_token_is_carried_to_the_one_row_of_the_same_name_and_decimals_in_the_local_table() {
        let d = tmp("same-local");
        let op_sepolia = 11_155_420;
        let usdc_s = factory_here(SEPOLIA).find(|(l, ..)| *l == "USDC").map(|(_, a, _)| a.to_ascii_lowercase()).unwrap();
        assert_eq!(same_on(&d, SEPOLIA, &usdc_s, op_sepolia), None, "nothing registered on a chain outside the built-in table");
        let mine = "0x5fd84259d66cd46123540766be93dfe6d43130d7";
        add_manual(&d, op_sepolia, mine, "USDC", "6").unwrap();
        assert_eq!(same_on(&d, SEPOLIA, &usdc_s.to_ascii_uppercase().replacen("0X", "0x", 1), op_sepolia).as_deref(), Some(mine), "registered here under the same name and decimals: the same token");
        let six_other = "0x00000000000000000000000000000000000000c6";
        add_manual(&d, op_sepolia, six_other, "USDC", "18").unwrap();
        assert_eq!(same_on(&d, SEPOLIA, &usdc_s, op_sepolia).as_deref(), Some(mine), "the same name with other decimals is not the same token");
        let twin = "0x00000000000000000000000000000000000000c7";
        add_manual(&d, op_sepolia, twin, "USDC", "6").unwrap();
        assert_eq!(same_on(&d, SEPOLIA, &usdc_s, op_sepolia), None, "two of the same name and decimals: none taken");
        assert_eq!(same_on(&d, SEPOLIA, "0x00000000000000000000000000000000000000ee", op_sepolia), None, "a token the first chain's table does not list");
        let pending = TokenRow { chain: SEPOLIA, address: "0x00000000000000000000000000000000000000d0".into(), label: "USDC".into(), decimals: None, decimals_source: global::DECIMALS_PENDING.into(), single_source: false };
        assert_eq!(same_in(&[pending], "0x00000000000000000000000000000000000000d0", &list(&d, op_sepolia)), None, "decimals not read yet: no match");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_token_given_for_another_chain_is_checked_against_the_first_chains_decimals() {
        assert_eq!(checked_as(Reading::Decimals(6, true), 6), Ok(true));
        assert_eq!(checked_as(Reading::Decimals(6, false), 6), Ok(false));
        assert_eq!(checked_as(Reading::NoCode, 6), Err(R_NO_CODE.to_string()));
        assert_eq!(checked_as(Reading::OneNode, 6), Err(crate::publish::SINGLE_SOURCE.to_string()), "victim: one told there is no contract on the word of a single node");
        assert_eq!(checked_as(Reading::Decimals(18, false), 6), Err(crate::lang::with_detail(R_DECIMALS_MISMATCH, "18")));
        assert_eq!(checked_as(Reading::NoDecimals, 6), Err(galeed_cli::names::R_TOKEN_DECIMALS_UNREAD.to_string()));
        assert_eq!(checked_as(Reading::Unreachable, 6), Err(galeed_cli::names::R_TOKEN_DECIMALS_UNREAD.to_string()));
    }

    #[test]
    fn registering_the_checked_tokens_adds_each_once_beside_the_rows_already_there() {
        let d = tmp("register");
        let op_sepolia = 11_155_420;
        let row = |chain: u64, a: &str, l: &str| TokenRow { chain, address: a.into(), label: l.into(), decimals: Some(6), decimals_source: global::DECIMALS_CHAIN.into(), single_source: false };
        let fresh = vec![row(op_sepolia, "0x5FD84259D66CD46123540766BE93DFE6D43130D7", "USDC"), row(op_sepolia, "0x00000000000000000000000000000000000000c8", "USDT"), row(SEPOLIA, "0x00000000000000000000000000000000000000c9", "EURX")];
        register(&d, &fresh).unwrap();
        let op = list(&d, op_sepolia);
        assert_eq!(op.iter().map(|r| (r.address.as_str(), r.label.as_str(), r.decimals, r.decimals_source.as_str())).collect::<Vec<_>>(), vec![("0x5fd84259d66cd46123540766be93dfe6d43130d7", "USDC", Some(6), global::DECIMALS_CHAIN), ("0x00000000000000000000000000000000000000c8", "USDT", Some(6), global::DECIMALS_CHAIN)]);
        assert_eq!(list(&d, SEPOLIA).len(), factory_here(SEPOLIA).count() + 1, "a chain with built-in rows keeps them beside the new one");
        register(&d, &fresh).unwrap();
        assert_eq!(list(&d, op_sepolia).len(), 2, "registered again: nothing doubled");
        register(&d, &[]).unwrap();
        assert_eq!(list(&d, op_sepolia).len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_token_added_while_another_is_being_looked_up_stays() {
        let d = tmp("beside");
        let a = |i: u64| format!("0x{i:040}");
        add(&d, CHAIN, &a(1), "one", &|_| {
            add_manual(&d, CHAIN, &a(2), "two", "6").unwrap();
            Reading::Decimals(18, false)
        })
        .unwrap();
        let has = |x: &str| list(&d, CHAIN).iter().any(|t| t.address == x);
        assert!(has(&a(1)) && has(&a(2)), "victim: a token saved while the chain answered about another one, gone from the list");
        add(&d, CHAIN, &a(3), "three", &|_| Reading::Unreachable).unwrap();
        let settled = fill_pending(&d, CHAIN, &|_| {
            remove(&d, CHAIN, &a(1)).unwrap();
            Reading::Decimals(6, false)
        });
        assert_eq!((settled, has(&a(1)), list(&d, CHAIN).iter().find(|t| t.address == a(3)).and_then(|t| t.decimals)), (Ok(1), false, Some(6)), "one removed meanwhile does not come back");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn each_chain_lists_its_own_rows() {
        let d = tmp("chains");
        for p in &galeed_cli::chain::ROWS {
            assert_eq!(list(&d, p.id).len(), factory_here(p.id).count(), "{}", p.id);
            assert!(list(&d, p.id).iter().all(|r| r.chain == p.id), "{}", p.id);
        }
        add(&d, SEPOLIA, "0x5A0b54D5dc17e0AadC383d2db43B0a0D3E029c4c", "Mine", &|_| Reading::Decimals(18, false)).unwrap();
        assert_eq!(list(&d, SEPOLIA).len(), factory_here(SEPOLIA).count() + 1);
        assert_eq!(label_in(&list(&d, MAINNET), "0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4c"), None, "Sepolia 那一行不在主网列");
        add(&d, MAINNET, "0x5A0b54D5dc17e0AadC383d2db43B0a0D3E029c4c", "Same", &|_| Reading::Decimals(6, false)).unwrap();
        assert_eq!(decimals_in(&list(&d, SEPOLIA), "0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4c"), Some(18), "各链各存");
        assert_eq!(decimals_in(&list(&d, MAINNET), "0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4c"), Some(6));
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod same_on_tests {
    #[test]
    fn a_token_on_one_chain_is_the_same_symbols_row_on_another_or_none() {
        let d = std::env::temp_dir().join(format!("tokens-same-none-{}", std::process::id()));
        let usdc_1 = "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48";
        assert_eq!(super::same_on(&d, 1, usdc_1, 10).as_deref(), Some("0x0b2c639c533813f4aa9d7837caf62653d097ff85"));
        assert_eq!(super::same_on(&d, 1, "0xdC035D45d973E3EC169d2276DDab16f1e407384F", 10), None, "USDS has no OP Mainnet row");
        assert_eq!(super::same_on(&d, 1, "0x00000000000000000000000000000000000000ee", 10), None, "a token not in the table");
    }
}
