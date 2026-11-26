use galeed_store::global::{self, TokenRow};
use std::path::Path;

pub const FACTORY: [(u64, &str, &str, u8); 11] = [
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
    (SEPOLIA, "WETH", "0xfFf9976782d46CC05630D1f6eBAb18b2324d6B14", 18),
];

const MAINNET: u64 = galeed_cli::names::MAINNET;
const SEPOLIA: u64 = galeed_cli::names::SEPOLIA;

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

pub fn list(data: &Path, chain: u64) -> Vec<TokenRow> {
    let mut rows: Vec<TokenRow> = global::read(data).ok().and_then(|g| g.tokens).unwrap_or_default().into_iter().filter(|r| r.chain == chain).collect();
    if rows.is_empty() {
        rows = factory(chain);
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
    rows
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
        Some(c) if c.is_empty() => Reading::NoCode,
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

fn checked(data: &Path, chain: u64, address: &str, label: &str) -> Result<(String, Vec<TokenRow>), String> {
    let address = address.trim().to_ascii_lowercase();
    if !galeed::hexform::is_hex20(&address) {
        return Err(R_BAD_ADDRESS.to_string());
    }
    if label.trim().is_empty() {
        return Err(R_LABEL_EMPTY.to_string());
    }
    let now = list(data, chain);
    if now.iter().any(|t| t.address.eq_ignore_ascii_case(&address)) {
        return Err(R_REPEATED.to_string());
    }
    Ok((address, now))
}

pub fn add(data: &Path, chain: u64, address: &str, label: &str, read: &dyn Fn(&str) -> Reading) -> Result<Added, String> {
    let (address, mut now) = checked(data, chain, address, label)?;
    let row = |decimals: Option<u8>, source: &str, single: bool| TokenRow { chain, address: address.clone(), label: label.trim().to_string(), decimals, decimals_source: source.to_string(), single_source: single };
    let (r, added) = match read(&address) {
        Reading::NoCode => return Err(R_NO_CODE.to_string()),
        Reading::NoDecimals => return Ok(Added::NeedsDecimals),
        Reading::Decimals(d, single) => (row(Some(d), global::DECIMALS_CHAIN, single), Added::Read),
        Reading::Unreachable => {
            let (d, source) = unread();
            (row(d, &source, false), Added::Pending)
        }
    };
    now.push(r);
    write(data, chain, now)?;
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
    let (address, mut now) = checked(data, chain, address, label)?;
    let (source, single) = match read(&address) {
        Reading::NoCode => return Err(R_NO_CODE.to_string()),
        Reading::Unreachable => return Err(galeed_cli::names::R_TOKEN_DECIMALS_UNREAD.to_string()),
        Reading::Decimals(said, _) if said != d => return Err(crate::lang::with_detail(R_DECIMALS_MISMATCH, said.to_string())),
        Reading::Decimals(_, single) => (global::DECIMALS_CHAIN, single),
        Reading::NoDecimals => (global::DECIMALS_MANUAL, false),
    };
    now.push(TokenRow { chain, address, label: label.trim().to_string(), decimals: Some(d), decimals_source: source.to_string(), single_source: single });
    write(data, chain, now)
}

pub fn table_unread(data: &Path) -> Option<String> {
    match global::read(data) {
        Err(e) if !matches!(e, global::GlobalError::Absent) => Some(e.kind().to_string()),
        _ => None,
    }
}

pub fn chain_of(data: &Path, account: Option<&str>) -> Result<u64, String> {
    crate::cli_app::chain_taken(account.and_then(|a| crate::endpoints::home_chain(data, a))).ok_or_else(|| galeed_cli::chain::R_CHAIN_UNSET.to_string())
}

pub fn add_manual(data: &Path, chain: u64, address: &str, label: &str, decimals: &str) -> Result<(), String> {
    let d = decimals_typed(decimals)?;
    let (address, mut now) = checked(data, chain, address, label)?;
    now.push(TokenRow { chain, address, label: label.trim().to_string(), decimals: Some(d), decimals_source: global::DECIMALS_MANUAL.to_string(), single_source: false });
    write(data, chain, now)
}

pub fn set_manual(data: &Path, chain: u64, address: &str, decimals: &str) -> Result<(), String> {
    let d = decimals_typed(decimals)?;
    let mut now = list(data, chain);
    let row = now.iter_mut().find(|t| t.address.eq_ignore_ascii_case(address)).ok_or_else(|| R_UNKNOWN.to_string())?;
    if row.decimals_source != global::DECIMALS_MANUAL && row.decimals_source != global::DECIMALS_PENDING {
        return Err(R_DECIMALS_BAD.to_string());
    }
    (row.decimals, row.decimals_source) = (Some(d), global::DECIMALS_MANUAL.to_string());
    write(data, chain, now)
}

pub fn fill_pending(data: &Path, chain: u64, read: &dyn Fn(&str) -> Reading) -> Result<usize, String> {
    let mut now = list(data, chain);
    let mut settled = 0;
    for r in now.iter_mut().filter(|r| r.decimals_source == global::DECIMALS_PENDING) {
        if let Reading::Decimals(d, single) = read(&r.address) {
            (r.decimals, r.decimals_source, r.single_source) = (Some(d), global::DECIMALS_CHAIN.to_string(), single);
            settled += 1;
        }
    }
    if settled > 0 {
        write(data, chain, now)?;
    }
    Ok(settled)
}

pub fn remove(data: &Path, chain: u64, address: &str) -> Result<(), String> {
    let now = list(data, chain);
    if !now.iter().any(|t| t.address.eq_ignore_ascii_case(address)) {
        return Err(R_UNKNOWN.to_string());
    }
    if !used_in(data, address).is_empty() {
        return Err(R_IN_USE.to_string());
    }
    write(data, chain, now.into_iter().filter(|t| !t.address.eq_ignore_ascii_case(address)).collect())
}

fn write(data: &Path, chain: u64, rows: Vec<TokenRow>) -> Result<(), String> {
    global::update(data, |g| {
        let kept = g.tokens.iter().flatten().filter(|r| r.chain != chain).cloned();
        g.tokens = Some(rows.iter().cloned().chain(kept).collect());
        Ok(())
    })
    .map_err(|e| e.kind().to_string())
}

pub fn used_in(data: &Path, address: &str) -> Vec<String> {
    let mut out = Vec::new();
    for addr in galeed_store::identity::list(data) {
        if let Some(d) = crate::amanah::Draft::read(data, &addr) {
            let named = d.quotes.iter().any(|q| q.key.split(':').nth(2).is_some_and(|t| t.eq_ignore_ascii_case(address)) || q.cell(&[crate::amanah::field::TOKEN]).is_some_and(|t| t.eq_ignore_ascii_case(address)));
            if named {
                out.push(format!("quotes:{addr}"));
            }
        }
    }
    out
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
        assert_eq!(window.matches("crate::tokens::chain_of(&s.data, s.account().as_deref())").count(), 3, "窗口三动作同调");
        assert!(!window.contains("tokens::add_manual(&s.data, s.seat_chain()") && !window.contains("tokens::remove(&s.data, s.seat_chain()"), "窗口不另取链");
        let cli = include_str!("cli_app.rs");
        let body = &cli[cli.find("fn token_chain(").unwrap()..];
        let body = &body[..body.find("\n}\n").unwrap()];
        assert!(body.contains("crate::tokens::chain_of(") && !body.contains("FIXED"), "命令行同调,不另设兜底");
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
        assert_eq!(set_manual(&d, CHAIN, &a(3), "5").unwrap_err(), R_DECIMALS_BAD, "链上读成的不手改");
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
        assert_eq!(rows.len(), 2, "{rows:?}");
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
        assert_eq!(list(&d, CHAIN).iter().map(|r| r.label.as_str()).collect::<Vec<_>>(), vec![label], "别的链那一行不列");
        assert_eq!(label_in(&list(&d, CHAIN), "0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4c"), None);
        add(&d, CHAIN, "0x5a0b54d5dc17e0aadc383d2db43b0a0d3e029c4c", "主网同址", &|_| Reading::Decimals(18, false)).unwrap();
        let on_disk = global::read(&d).unwrap().tokens.unwrap();
        assert_eq!(on_disk.iter().filter(|r| r.chain == 31337).count(), 1, "旧那一行照原样留在盘上");
        assert!(list(&d, CHAIN).iter().all(|r| r.chain == CHAIN));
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
