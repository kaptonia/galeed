pub mod accept;
pub mod alerts;
pub mod bridge;
pub mod cases;
pub mod company;
pub mod desk;
pub mod deskshell;
pub mod deskwin;
pub mod doorcheck;
pub mod picked;
pub mod quality;
pub mod rail;
pub mod referral;
pub mod roster;
pub mod seats;
pub mod settings;
pub mod sheets;
pub mod studio;
pub mod subscriptions;
pub mod tenure;
pub mod toasts;
pub mod tools;
pub mod verdicts;
pub mod wallet;

use crate::actions::Refusal;
use crate::lang::{t, Key};

pub fn why_said(why: &str) -> String {
    let (name, detail) = match why.split_once(crate::lang::DETAIL_JOIN) {
        Some((h, d)) => (h, Some(d)),
        None => (why, None),
    };
    let head = crate::desk_fault::Fault::of(name.to_string()).human();
    match detail {
        Some(d) if !d.is_empty() => crate::lang::with_detail(&head, amounts_said(d).unwrap_or_else(|| d.split(crate::lang::DETAIL_JOIN).map(|x| if crate::lang::who_of_detail(x).is_some() { detail_said_on(x, None).unwrap_or_default() } else { x.to_string() }).collect::<Vec<_>>().join(crate::lang::DETAIL_JOIN))),
        _ => head,
    }
}

fn amounts_said(detail: &str) -> Option<String> {
    let mut parts: Vec<&str> = detail.split(crate::lang::DETAIL_JOIN).collect();
    let of_chain = |d: &str| d.split_once('=').filter(|(k, _)| *k == galeed_cli::names::K_CHAIN).and_then(|(_, v)| v.parse::<u64>().ok());
    let chain = parts.iter().find_map(|d| of_chain(d));
    parts.retain(|d| of_chain(d).is_none());
    let amount = |d: &&str| d.split_once('=').is_some_and(|(k, _)| [galeed_cli::names::K_NEED, galeed_cli::names::K_HAVE].contains(&k));
    if parts.is_empty() || !parts.iter().all(amount) {
        return None;
    }
    let said: Option<Vec<String>> = parts.iter().map(|d| detail_said_on(d, chain)).collect();
    said.map(|s| s.join(t(Key::RefusalDetailJoin)))
}

#[cfg(test)]
mod amount_words {
    #[test]
    fn a_short_balance_is_said_in_the_chains_coin_not_in_its_smallest_unit() {
        let _turn = crate::desk_port::bench::turn();
        let why = "bridge.short:chain=11155111:need=100000000000000000000001:have=34999793595825656";
        for l in [crate::lang::Lang::Zh, crate::lang::Lang::En] {
            crate::lang::set(l);
            let said = super::why_said(why);
            assert!(said.contains("0.0349 ETH") && said.contains("ETH") && !said.contains("34999793595825656") && !said.contains("chain="), "victim: one who has to count zeros to read what the wallet holds: {said}");
        }
        assert!(super::why_said("bridge.short:0xab").ends_with(":0xab"), "a detail that is no amount is said as it is");
    }
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn said(name: &str) -> String {
    Key::of_said(name).map_or_else(|| refusal_sentence(&Refusal::named(name.to_string())), |k| t(k).to_string())
}

pub fn refusal_sentence(r: &Refusal) -> String {
    match refusal_parts(r) {
        (head, Some(details)) => crate::lang::with_detail(&head, details),
        (head, None) => head,
    }
}

pub fn ends_later(said: &str) -> Option<u64> {
    let of = |k: &str| said.split(crate::lang::DETAIL_JOIN).filter_map(|d| d.trim().split_once('=')).find(|(x, _)| *x == k).map(|(_, v)| v);
    of(galeed_cli::names::K_WHY).filter(|w| *w == galeed_cli::names::PANEL_EXPIRES_EARLY)?;
    of(galeed_cli::names::R_EXPIRES)?.parse().ok()
}

pub fn refusal_parts(r: &Refusal) -> (String, Option<String>) {
    if let Refusal::Fault(f) = r {
        if f.is_family() {
            let tail = f.for_page().trim();
            let coded = tail.strip_prefix(&f.name().split(crate::lang::DETAIL_JOIN).next().unwrap_or_default().to_string()).and_then(|x| x.strip_prefix(crate::lang::DETAIL_JOIN));
            let words = match coded {
                Some(rest) => rest.split(crate::lang::DETAIL_JOIN).filter_map(|d| detail_said_on(d, None)).collect::<Vec<_>>().join(t(Key::RefusalDetailJoin)),
                None => tail.to_string(),
            };
            return (f.human(), (!words.is_empty() && words != f.human() && words != f.name()).then_some(words));
        }
    }
    if let Refusal::Fault(f) = r {
        if let Some(until) = ends_later(f.tail()) {
            return (crate::lang::fill1(Key::PanelEndsLater, &crate::clock::time_text(until, crate::when::zone())), None);
        }
        if let Some((why, chain)) = crate::panel::late_said(f.tail()) {
            let k = crate::actions::refusal_key(why).unwrap_or(Key::RefusalEngageLateCheck);
            return (crate::lang::fill1(k, &crate::own::chain_name(None, chain).unwrap_or_else(|| crate::own::chains_said(&[chain]))), None);
        }
        if let Some(said) = payout_unread(f.tail()) {
            return said;
        }
        let w = f.tail();
        let own = crate::actions::refusal_key(w);
        if let (None, Some(said)) = (own, Key::of_said(w)) {
            return (t(said).to_string(), None);
        }
        if own.is_none() && w.trim_start().starts_with('{') {
            if let Some(face) = galeed::json::read_open(w.as_bytes()) {
                let says = crate::publish::says_of(&face);
                if says != *w && !says.trim_start().starts_with('{') {
                    return refusal_parts(&Refusal::named(says));
                }
            }
        }
        if own.is_none() {
            if let Some((head, tail)) = w.split_once(crate::lang::DETAIL_JOIN) {
                let mut rest: Vec<&str> = tail.split(crate::lang::DETAIL_JOIN).collect();
                let inner = WRAPPERS.contains(&head).then(|| rest.iter().position(|n| crate::actions::refusal_key(n).is_some())).flatten().map(|i| rest.remove(i));
                let named = inner.unwrap_or(head);
                if let Some(said) = crate::scanx::receipt_said(named, &rest) {
                    return said;
                }
                if let Some((next, nonce)) = rest.iter().find_map(|d| crate::publish::gap_said(d)) {
                    return (crate::lang::fill2(Key::NonceGapSaid, &next.to_string(), &nonce.to_string()), None);
                }
                if let Some(said) = unread_on(named, &rest) {
                    return (said, None);
                }
                let first = match crate::actions::refusal_key(named) {
                    Some(k) if crate::lang::slots_of(t(k)).is_ok_and(|s| s == [0]) => match rest.iter().position(|d| d.parse::<u64>().is_ok()) {
                        Some(i) => crate::lang::fill1(k, rest.remove(i)),
                        None => refusal_sentence(&Refusal::named(named.to_string())),
                    },
                    _ => refusal_sentence(&Refusal::named(named.to_string())),
                };
                let chain = rest.iter().find_map(|d| d.split_once('=').filter(|(k, _)| k.trim() == galeed_cli::names::K_CHAIN).and_then(|(_, v)| v.trim().parse::<u64>().ok()));
                let words: Vec<String> = if HOLDER_DETAIL.contains(&named) { rest.iter().map(|d| d.to_string()).collect() } else { rest.iter().filter_map(|d| detail_said_on(d, chain).or_else(|| crate::scanx::chain_detail(d).filter(|_| !rest.iter().any(|x| crate::lang::who_of_detail(x).is_some())).map(|c| crate::own::chains_said(&[c])))).collect() };
                if let (Some(c), true) = (chain, words.is_empty()) {
                    return (first, Some(crate::own::chains_said(&[c])));
                }
                return (first, (!words.is_empty()).then(|| words.join(t(Key::RefusalDetailJoin))));
            }
        }
    }
    if let Refusal::Fault(f) = r {
        if let Some(k) = f.which().map(crate::desk_fault::Known::sentence).filter(|k| *k != Key::RefusalOther) {
            let tail = f.tail().trim();
            return (t(k).to_string(), (!tail.is_empty() && tail != f.name()).then(|| tail.to_string()));
        }
    }
    let key = r.key();
    match r.count() {
        Some(n) => (crate::lang::fill1(key, &n.to_string()), None),
        None => (t(key).to_string(), None),
    }
}

fn payout_unread(w: &str) -> Option<(String, Option<String>)> {
    let bare = w.strip_prefix(galeed_cli::names::R_PAYOUT_UNDETERMINED).and_then(|r| r.strip_prefix(crate::lang::DETAIL_JOIN)).unwrap_or(w);
    let (item, why) = crate::publish::payout::unread_of(bare)?;
    let head = crate::lang::fill1(Key::RefUnreadItem, t(crate::lang::payout_item(item)?));
    Some((head, (!why.is_empty()).then(|| refusal_sentence(&Refusal::named(why.to_string())))))
}

fn unread_on(named: &str, rest: &[&str]) -> Option<String> {
    let [chain, why] = rest else { return None };
    let chain = chain.strip_prefix(galeed_cli::names::K_CHAIN)?.strip_prefix('=')?.parse::<u64>().ok()?;
    let why = Key::of_exit_unread(why).filter(|_| named == galeed_cli::exit::R_UNREADABLE)?;
    Some(crate::lang::fill2(Key::ExitUnreadOn, &crate::own::chains_said(&[chain]), t(why)))
}

pub fn refusal_details(r: &Refusal) -> String {
    match refusal_parts(r).1 {
        Some(words) if !words.is_empty() => crate::lang::two_lines(words, raw_of(r)),
        _ => raw_of(r),
    }
}

pub fn raw_of(r: &Refusal) -> String {
    match r {
        Refusal::Fault(f) if f.for_page() != f.tail() => crate::lang::with_detail(f.name(), f.tail()),
        _ => r.name(),
    }
}

pub const BROKEN_BAR: &str = "audit.broken-bar";

pub const RECHECK_FAILED: &str = "exit.recheck-failed";

pub const ABSENT_BODY: &str = "page.not-this-seat";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Key { label: String, code: u8, kind: galeed_ui::button::Role, on: bool },
    Segment { labels: Vec<String>, counts: Vec<Option<usize>>, at: usize, code: u8 },
    Menu { label: String, items: Vec<String>, code: u8 },
}

pub(crate) const HOLDER_DETAIL: [&str; 2] = [crate::state::GREY_OTHER_WINDOW, galeed_cli::names::R_REFERRAL_UNREAD];

pub(crate) fn detail_said_on(d: &str, chain: Option<u64>) -> Option<String> {
    if let Some(who) = crate::lang::who_of_detail(d) {
        let mut n_said: Vec<String> = Vec::new();
        for (n, said) in &who {
            let line = match n {
                crate::lang::Who::Nth(n) => crate::desk_chainx::said_by_node(None, None, said, |x| crate::lang::filln(Key::RefusalWhoEndpoint, &[&n.to_string(), x])),
                crate::lang::Who::Named(name) => {
                    let at = crate::lang::chain_of_place(name).map(|(c, host)| (crate::own::chains_said(&[c]), host));
                    let place = at.as_ref().map_or_else(|| name.clone(), |(c, host)| format!("{c} \u{b7} {host}"));
                    crate::desk_chainx::said_by_node(Some(&place), at.as_ref().map(|(c, _)| c.as_str()), said, |x| crate::lang::filln(Key::RefusalWhoNode, &[&place, x]))
                }
            };
            if !n_said.contains(&line) {
                n_said.push(line);
            }
        }
        return Some(n_said.join(t(Key::RefusalDetailJoin)));
    }
    if let Some(method) = d.strip_prefix(crate::publish::K_NEEDS).and_then(|m| m.strip_prefix('=')) {
        return Some(crate::lang::fill1(Key::RefusalDetailNeedsMethod, method));
    }
    if let Some(c) = d.strip_prefix(galeed_cli::names::K_NEXT).and_then(|x| x.strip_prefix('=')).filter(|x| x.starts_with(galeed_cli::names::A_SUCCESSION_SWEEP)) {
        return Some(crate::lang::fill1(Key::RefusalDetailSweepFirst, c));
    }
    if let Some((k, v)) = d.split_once('=') {
        let wei = v.trim().parse::<u128>().ok()?;
        return match k.trim() {
            k if k == galeed_cli::names::K_NEED => Some(crate::lang::fill1(Key::RefusalDetailNeed, &crate::own::gas_said(chain, &eth_cap(wei)))),
            k if k == galeed_cli::names::K_FUND_TO => Some(crate::lang::fill1(Key::RefusalDetailFundTo, &crate::own::gas_said(chain, &eth_cap(wei)))),
            k if k == galeed_cli::names::K_HAVE => Some(crate::lang::fill1(Key::RefusalDetailHave, &crate::own::gas_said(chain, &eth_held(wei)))),
            _ => None,
        };
    }
    let chain = || crate::desk_chainx::Known::of_key(d).map(|k| k.sentence());
    if let Some(k) = Key::of_said(d).or_else(|| crate::actions::refusal_key(d)).or_else(chain).or_else(|| Key::of_name(d)) {
        return Some(t(k).to_string());
    }
    let hex = d.strip_prefix("0x").is_some_and(|h| !h.is_empty() && h.chars().all(|c| c.is_ascii_hexdigit()));
    (hex || (!d.is_empty() && d.chars().all(|c| c.is_ascii_digit()))).then(|| d.to_string())
}

pub const WRAPPERS: [&str; 4] = [galeed_cli::names::R_SUCCESSION_REFUSED, galeed_cli::names::R_PANEL, galeed_cli::names::R_CONFLICT, galeed_cli::names::R_NOT_DECLARED];

pub fn elide(a: &str, over: usize, head: usize, tail: usize) -> String {
    let n = a.chars().count();
    if n <= over {
        return a.to_string();
    }
    let first: String = a.chars().take(head).collect();
    let last: String = a.chars().skip(n - tail.min(n)).collect();
    format!("{first}…{last}")
}
pub(crate) fn eth_cap(wei: u128) -> String {
    eth_digits(wei, true)
}

pub(crate) fn eth_held(wei: u128) -> String {
    eth_digits(wei, false)
}

fn eth_digits(wei: u128, up: bool) -> String {
    const WEI_DECIMALS: u32 = 18;
    if wei == 0 {
        return "0".to_string();
    }
    let digits = wei.ilog10() + 1;
    let first = (WEI_DECIMALS + 1).saturating_sub(digits);
    let places = 4.max(first + 2).min(WEI_DECIMALS);
    let step = 10u128.pow(WEI_DECIMALS - places);
    let mut scaled = wei / step;
    if up && wei % step != 0 {
        scaled += 1;
    }
    let scale = 10u128.pow(places);
    let mut frac = format!("{:0width$}", scaled % scale, width = places as usize);
    while frac.len() > 4 && frac.ends_with('0') {
        frac.pop();
    }
    format!("{}.{}", scaled / scale, frac)
}

#[cfg(test)]
mod cut {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).expect("src").flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }

    #[test]
    fn no_module_outside_the_window_reaches_into_it() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        walk(&src, &mut files);
        let window = src.join("window");
        let app_bin = src.join("bin").join("app.rs");
        let mut reached: Vec<String> = Vec::new();
        for f in files.iter().filter(|f| !f.starts_with(&window) && **f != app_bin) {
            let text = std::fs::read_to_string(f).expect("read");
            let shipped = text.split("#[cfg(test)]\nmod").next().unwrap_or_default();
            if shipped.contains("crate::window::") || shipped.contains("super::window::") || shipped.contains("app::window::") {
                reached.push(f.strip_prefix(&src).unwrap_or(f).display().to_string());
            }
        }
        assert!(reached.is_empty(), "the window is the view; the state and the command line stand without it, so the headless command line builds; victim: a server built with --no-default-features: {reached:?}");
        assert!(files.len() > 100, "the scan reads the crate: {}", files.len());
    }
}
