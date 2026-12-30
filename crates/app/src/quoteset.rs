use crate::amanah::{field, Form, Quote, KEY_SEP};

pub type Named<'a> = dyn Fn(u64, &str) -> Option<(String, u8)> + 'a;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Coin {
    chain: u64,
    address: String,
    named: Option<(String, u8)>,
}

impl Coin {
    fn same(&self, other: &Coin) -> bool {
        if self.chain == other.chain { self.address == other.address } else { self.named.is_some() && self.named == other.named }
    }
}

fn same(a: &Option<Coin>, b: &Option<Coin>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.same(b),
        (None, None) => true,
        _ => false,
    }
}

struct Facts {
    venue: String,
    type_string: String,
    form: Form,
    terms: Vec<(String, String)>,
    amounts: Vec<(String, String)>,
    token: Option<Coin>,
    unit: Option<Coin>,
}

fn plain(cell: &str) -> String {
    let t = cell.trim().to_ascii_lowercase();
    match t.as_str() {
        "true" => return "1".into(),
        "false" => return "0".into(),
        _ => {}
    }
    if t.bytes().all(|b| b.is_ascii_digit()) {
        let n = t.trim_start_matches('0');
        return if n.is_empty() { "0".into() } else { n.into() };
    }
    t
}

pub fn part_of(key: &str) -> String {
    key.split(KEY_SEP).nth(1).unwrap_or_default().trim().to_ascii_lowercase()
}

fn by_coin(name: &str) -> bool {
    name == field::TOKEN || [&field::FEE_UNIT, &field::FEED_TOKEN, &field::FEED_UNIT].iter().any(|f| field::is(name, *f))
}

fn by_amount(name: &str) -> bool {
    field::ABSOLUTE.iter().any(|f| field::is(name, f))
}

fn facts(q: &Quote, named: &Named) -> Facts {
    let coin = |a: Option<&str>| a.filter(|a| !crate::amanah::is_zero_address(a)).map(|a| Coin { chain: q.chain(), address: a.trim().to_ascii_lowercase(), named: named(q.chain(), a.trim()) });
    let (mut terms, mut amounts) = (Vec::new(), Vec::new());
    for (i, (_, name)) in q.fields().into_iter().enumerate() {
        let cell = plain(q.cells.get(i).map(String::as_str).unwrap_or_default());
        if by_amount(&name) {
            amounts.push((name, cell));
        } else if !by_coin(&name) {
            terms.push((name, cell));
        }
    }
    let token = q.cell(&[field::TOKEN]).or_else(|| q.key.split(KEY_SEP).nth(2));
    Facts { venue: part_of(&q.key), type_string: q.type_string.clone(), form: q.form(), terms, amounts, token: coin(token), unit: coin(q.amount_token()) }
}

fn differing(a: &Facts, b: &Facts) -> Vec<String> {
    if a.type_string != b.type_string {
        return vec![String::new()];
    }
    let cells = |x: &[(String, String)], y: &[(String, String)]| x.iter().zip(y).filter(|(x, y)| x.1 != y.1).map(|(x, _)| x.0.clone()).collect::<Vec<_>>();
    let mut out = Vec::new();
    if a.form != b.form {
        out.push(field::FEE_UNIT[0].to_string());
    }
    out.extend(cells(&a.terms, &b.terms));
    if same(&a.unit, &b.unit) {
        out.extend(cells(&a.amounts, &b.amounts));
    }
    out
}

pub fn sets(quotes: &[Quote], named: &Named) -> Vec<Vec<usize>> {
    let all: Vec<Facts> = quotes.iter().map(|q| facts(q, named)).collect();
    let alike = |a: &[usize], b: &[usize]| a.iter().all(|i| b.iter().all(|j| all[*i].venue == all[*j].venue && differing(&all[*i], &all[*j]).is_empty()));
    let label = |f: &Facts| f.token.as_ref().map(|c| c.named.as_ref().map_or_else(|| (true, c.address.clone()), |(l, _)| (false, l.clone())));
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by_cached_key(|i| (quotes[*i].chain(), label(&all[*i]), quotes[*i].key.clone()));
    let mut on_each: Vec<Vec<usize>> = Vec::new();
    for i in order {
        match on_each.iter_mut().find(|set| quotes[set[0]].chain() == quotes[i].chain() && alike(set, &[i])) {
            Some(set) => set.push(i),
            None => on_each.push(vec![i]),
        }
    }
    let mut out: Vec<Vec<usize>> = Vec::new();
    for group in on_each {
        match out.iter_mut().find(|set| alike(set, &group)) {
            Some(set) => set.extend(group),
            None => out.push(group),
        }
    }
    out.sort_by_key(|set| (all.iter().position(|f| f.venue == all[set[0]].venue), std::cmp::Reverse(set.len())));
    out
}

pub fn lines(quotes: &[Quote], set: &[usize], named: &Named) -> Vec<Vec<usize>> {
    let all: Vec<(usize, Facts)> = set.iter().filter_map(|i| quotes.get(*i).map(|q| (*i, facts(q, named)))).collect();
    let mut out: Vec<Vec<usize>> = Vec::new();
    for (at, (_, f)) in all.iter().enumerate() {
        match out.iter_mut().find(|line| line.iter().all(|j| same(&all[*j].1.token, &f.token) && same(&all[*j].1.unit, &f.unit) && all[*j].1.amounts == f.amounts)) {
            Some(line) => line.push(at),
            None => out.push(vec![at]),
        }
    }
    out.into_iter().map(|line| line.into_iter().map(|at| all[at].0).collect()).collect()
}

pub fn apart(quotes: &[Quote], a: &[usize], b: &[usize], named: &Named) -> Vec<String> {
    let of = |set: &[usize]| set.iter().filter_map(|i| quotes.get(*i)).map(|q| facts(q, named)).collect::<Vec<_>>();
    let (a, b) = (of(a), of(b));
    let mut out: Vec<String> = Vec::new();
    for name in a.iter().flat_map(|x| b.iter().flat_map(|y| differing(x, y))) {
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

pub fn nth(quotes: &[Quote], sets: &[Vec<usize>], at: usize) -> Option<(usize, usize)> {
    let venue = |set: &Vec<usize>| set.first().and_then(|i| quotes.get(*i)).map(|q| part_of(&q.key));
    let here = venue(sets.get(at)?)?;
    let mine: Vec<usize> = (0..sets.len()).filter(|i| venue(&sets[*i]).as_ref() == Some(&here)).collect();
    (mine.len() > 1).then(|| (mine.iter().position(|i| *i == at).map_or(1, |p| p + 1), mine[0]))
}

pub fn typed(quotes: &galeed::json::Value, type_of: &dyn Fn(&str) -> Option<String>) -> (Vec<Quote>, Vec<String>) {
    let (mut read, mut unread) = (Vec::new(), Vec::new());
    for (key, bytes) in crate::state::reads::quote_bytes(quotes) {
        match type_of(&key).zip(bytes).and_then(|(ty, b)| galeed_venue::quote::cells_of(&ty, &b).map(|cells| Quote { key: key.clone(), type_string: ty, cells })) {
            Some(q) => read.push(q),
            None => unread.push(key),
        }
    }
    (read, unread)
}

pub fn count(quotes: &[Quote], unread: &[String], named: &Named) -> usize {
    let known: Vec<String> = quotes.iter().map(|q| part_of(&q.key)).collect();
    let mut more: Vec<String> = unread.iter().map(|k| part_of(k)).filter(|p| !known.contains(p)).collect();
    more.sort();
    more.dedup();
    sets(quotes, named).len() + more.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TY: &str = "(address token,uint16 premiumBps,address feeUnit,address feedToken,address feedUnit,uint32 maxStale,uint256 feeFixed,uint16 feeBps,uint256 feeMin,uint256 feeMax,uint256 amountCap,uint32 rulingWindow,uint32 offerWindow,uint8 lapseDefault,bool autoAccept)";
    const VENUE: &str = "0x231091139f91a9d0914d6e477cb7b93aaac3dc3bbffd0cf452fe6f1fd0cf5519";

    fn addr(chain: u64, n: u8) -> String {
        format!("0x{chain:038x}{n:02x}")
    }

    fn named(chain: u64, a: &str) -> Option<(String, u8)> {
        [(1u8, "USDC", 6u8), (2, "USDT", 6), (3, "EURC", 6)].iter().find(|(n, ..)| addr(chain, *n) == a.to_ascii_lowercase()).map(|(_, l, d)| (l.to_string(), *d))
    }

    fn quote(chain: u64, coin: u8, set: &[(&str, &str)]) -> Quote {
        let mut q = Quote::blank(&crate::amanah::quote_key(chain, VENUE, Some(&addr(chain, coin))), TY);
        q.set(&[field::TOKEN], &addr(chain, coin));
        for (k, v) in [("feeFixed", "2500000"), ("feeBps", "100"), ("rulingWindow", "604800"), ("offerWindow", "259200")].iter().chain(set) {
            q.set(&[k], v);
        }
        q
    }

    fn three_by_three() -> Vec<Quote> {
        [1u64, 10, 8453].iter().flat_map(|c| [1u8, 2, 3].map(|n| quote(*c, n, &[("feeFixed", ["2500000", "2600000", "2400000"][usize::from(n) - 1])]))).collect()
    }

    #[test]
    fn three_tokens_on_three_networks_with_the_same_terms_are_one_quote() {
        let all = three_by_three();
        let got = sets(&all, &named);
        assert_eq!(got.len(), 1, "victim: a party who reads nine fees where the judge has one: {got:?}");
        let lines = lines(&all, &got[0], &named);
        assert_eq!(lines, vec![vec![2, 5, 8], vec![0, 3, 6], vec![1, 4, 7]], "one line a token, with every network it is on");
        assert_eq!((nth(&all, &got, 0), count(&all, &[], &named)), (None, 1));
    }

    #[test]
    fn one_token_on_other_terms_is_a_second_quote_and_says_where() {
        for (cell, value) in [("feeBps", "200"), ("rulingWindow", "86400"), ("lapseDefault", "2"), ("autoAccept", "true"), ("premiumBps", "5"), ("maxStale", "60")] {
            let mut all = three_by_three();
            for q in all.iter_mut().filter(|q| q.cell(&[field::TOKEN]).is_some_and(|a| a.ends_with("03"))) {
                q.set(&[cell], value);
            }
            let got = sets(&all, &named);
            assert_eq!(got, vec![vec![0, 1, 3, 4, 6, 7], vec![2, 5, 8]], "{cell}");
            let mut back = all.clone();
            back.reverse();
            assert_eq!(sets(&back, &named).iter().map(Vec::len).collect::<Vec<_>>(), [6, 3], "quote 1 is the same one whatever order the rows come in");
            assert_eq!(apart(&all, &got[0], &got[1], &named), vec![cell.to_string()], "victim: one told there are two fees and not what sets them apart");
            assert_eq!((nth(&all, &got, 0), nth(&all, &got, 1)), (Some((1, 0)), Some((2, 0))));
        }
    }

    #[test]
    fn the_same_token_at_another_amount_on_another_network_is_a_second_quote() {
        let all = vec![quote(1, 1, &[]), quote(10, 1, &[("feeFixed", "9000000")]), quote(10, 2, &[("feeFixed", "9000000")])];
        let got = sets(&all, &named);
        assert_eq!(got, vec![vec![1, 2], vec![0]], "victim: a party told the fee is one, charged 9 USDC on one network and 2.5 on the other");
        assert_eq!(apart(&all, &got[0], &got[1], &named), vec!["feeFixed".to_string()]);
    }

    #[test]
    fn priced_in_one_unit_the_amounts_are_that_units_whatever_token_pays() {
        let by_unit = |chain: u64, coin: u8, fixed: &str| quote(chain, coin, &[("feeUnit", &addr(chain, 1)), ("feedToken", &addr(chain, 40 + coin)), ("feedUnit", &addr(chain, 50)), ("feeFixed", fixed)]);
        let alike = [by_unit(1, 2, "5000000"), by_unit(1, 3, "5000000"), by_unit(10, 2, "5000000")];
        assert_eq!(sets(&alike, &named).len(), 1, "each network's own price sources are no difference");
        let apart_ = [by_unit(1, 2, "5000000"), by_unit(1, 3, "6000000")];
        assert_eq!(sets(&apart_, &named).len(), 2, "5 USDC and 6 USDC are two fees");
        assert_eq!(sets(&[by_unit(1, 2, "5000000"), quote(1, 3, &[])], &named).len(), 2, "priced in a unit and priced in the token itself are two ways to charge");
    }

    #[test]
    fn another_venue_is_another_quote_and_a_cell_is_read_by_its_value() {
        let mut other = quote(1, 1, &[]);
        other.key = crate::amanah::quote_key(1, "0x00000000000000000000000000000000000000d1", Some(&addr(1, 1)));
        assert_eq!(sets(&[quote(1, 1, &[]), other.clone()], &named).len(), 2);
        assert_eq!(sets(&[quote(1, 1, &[("feeMin", ""), ("autoAccept", "0")]), quote(10, 1, &[("feeMin", "0"), ("autoAccept", "false")])], &named).len(), 1, "an empty cell and a zero are written alike on chain");
        assert_eq!(count(&[quote(1, 1, &[])], &[quote(10, 2, &[]).key, other.key.clone(), other.key], &named), 2, "one that does not read is counted once a venue");
    }

    #[test]
    fn a_token_no_table_names_is_never_taken_for_another() {
        let all = [quote(1, 9, &[]), quote(10, 9, &[("feeFixed", "9")])];
        let got = sets(&all, &named);
        assert_eq!((got.len(), lines(&all, &got[0], &named).len()), (1, 2), "two unknown tokens are two lines, each with its own amount");
    }
}
