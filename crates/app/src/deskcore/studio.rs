use crate::amanah::{self, Draft, Quote};

fn part_of(key: &str) -> &str {
    key.split(amanah::KEY_SEP).nth(1).unwrap_or_default()
}

fn at_site(q: &Quote, chain: u64, part: &str) -> bool {
    q.chain() == chain && part_of(&q.key).eq_ignore_ascii_case(part)
}

fn site(quotes: &[Quote], chain: u64, part: &str) -> Vec<Quote> {
    quotes.iter().filter(|q| at_site(q, chain, part)).cloned().collect()
}

fn real(quotes: &[Quote], chain: u64, part: &str) -> Vec<Quote> {
    quotes.iter().filter(|q| at_site(q, chain, part) && !is_blank(q)).cloned().collect()
}

fn brought(data: &std::path::Path, from: &[Quote], chain: u64, part: &str) -> (Vec<Quote>, Vec<amanah::LeftQuote>) {
    let (mut out, mut left) = (Vec::new(), Vec::new());
    for q in from {
        if q.chain() == chain {
            out.push(Quote { key: amanah::quote_key(chain, part, q.key.split(amanah::KEY_SEP).nth(2)), ..q.clone() });
            continue;
        }
        match amanah::carry_quote(q, chain, part, &|f, t| crate::tokens::same_on(data, f, t, chain)) {
            Some(Ok(c)) => out.push(c),
            Some(Err(l)) => left.push(l),
            None => {}
        }
    }
    (out, left)
}

fn alike(a: &Quote, b: &Quote) -> bool {
    let (mut a, mut b) = (a.clone(), b.clone());
    a.set_accepts(true);
    b.set_accepts(true);
    a.key.eq_ignore_ascii_case(&b.key) && a.type_string == b.type_string && a.cells.len() == b.cells.len() && a.cells.iter().zip(&b.cells).all(|(x, y)| x.trim().eq_ignore_ascii_case(y.trim()))
}

fn all_alike(a: &[Quote], b: &[Quote]) -> bool {
    a.len() == b.len() && a.iter().all(|x| b.iter().any(|y| alike(x, y)))
}

fn lead_chain(quotes: &[Quote], part: &str, set: &[u64]) -> Option<u64> {
    let first = |find: fn(&[Quote], u64, &str) -> Vec<Quote>| set.iter().copied().find(|c| !find(quotes, *c, part).is_empty());
    first(real).or_else(|| first(site))
}

pub fn quotes_across(data: &std::path::Path, draft: &mut Draft, set: &[u64]) -> Across {
    let mut out = Across::default();
    for it in draft.items.clone() {
        let (to, part) = (it.chain_id, it.key_part());
        let Some(lead) = lead_chain(&draft.quotes, part, set).filter(|l| *l != to && set.contains(&to)) else { continue };
        if !real(&draft.quotes, to, part).is_empty() {
            continue;
        }
        let (more, left) = brought(data, &real(&draft.quotes, lead, part), to, part);
        out.wrote += more.len();
        out.left.extend(left);
        draft.quotes.extend(more);
    }
    blanks_dropped(draft);
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub chain: u64,
    pub part: String,
    pub idx: Vec<usize>,
    pub on: Vec<(u64, String)>,
    pub left: Vec<amanah::LeftQuote>,
}

fn sites(quotes: &[Quote]) -> Vec<(u64, String)> {
    let mut out: Vec<(u64, String)> = Vec::new();
    for q in quotes {
        let s = (q.chain(), part_of(&q.key).to_ascii_lowercase());
        if !out.contains(&s) {
            out.push(s);
        }
    }
    out
}

fn indices(quotes: &[Quote], chain: u64, part: &str) -> Vec<usize> {
    (0..quotes.len()).filter(|i| at_site(&quotes[*i], chain, part)).collect()
}

pub fn tables(data: &std::path::Path, draft: &Draft, kept: Option<&Draft>, set: &[u64]) -> Vec<Table> {
    let all = sites(&draft.quotes);
    let mut parts: Vec<&String> = Vec::new();
    for (_, p) in &all {
        if !parts.contains(&p) {
            parts.push(p);
        }
    }
    let mut out: Vec<Table> = Vec::new();
    for part in parts {
        let table = |chain: u64| Table { chain, part: part.clone(), idx: indices(&draft.quotes, chain, part), on: Vec::new(), left: Vec::new() };
        let mut apart: Vec<u64> = all.iter().filter(|(_, p)| p == part).map(|(c, _)| *c).collect();
        apart.sort_by_key(|c| set.iter().position(|x| x == c).unwrap_or(set.len()));
        if let Some(lead) = lead_chain(&draft.quotes, part, set) {
            let mut first = table(lead);
            apart.retain(|c| *c != lead);
            for to in apart.clone().into_iter().filter(|c| set.contains(c)) {
                let same = |quotes: &[Quote], settled: bool| {
                    let theirs = real(quotes, to, part);
                    let mine = Some(real(quotes, lead, part)).filter(|m| !m.is_empty()).unwrap_or_else(|| site(quotes, lead, part));
                    let (here, left) = brought(data, &mine, to, part);
                    (if theirs.is_empty() { settled || !here.is_empty() } else { all_alike(&here, &theirs) }, left, theirs.is_empty())
                };
                let (now, left, bare) = same(&draft.quotes, false);
                let together = now && kept.is_none_or(|k| same(&k.quotes, true).0);
                if together {
                    first.on.push((to, part.clone()));
                    apart.retain(|c| *c != to);
                }
                if together || bare {
                    first.left.extend(left);
                }
            }
            out.push(first);
        }
        out.extend(apart.into_iter().map(table));
    }
    out
}

pub fn one_table(data: &std::path::Path, draft: &mut Draft, set: &[u64]) -> Vec<Table> {
    let all = sites(&draft.quotes);
    let priced = |c: u64, p: &str| !real(&draft.quotes, c, p).is_empty();
    let ahead = |found: &dyn Fn(u64, &str) -> bool| set.iter().find_map(|c| all.iter().find(|(x, p)| x == c && found(*c, p))).or_else(|| all.iter().find(|(c, p)| found(*c, p))).cloned();
    let Some((chain, part)) = ahead(&priced).or_else(|| ahead(&|_, _| true)) else { return Vec::new() };
    let mut lead = Some(real(&draft.quotes, chain, &part)).filter(|q| !q.is_empty()).unwrap_or_else(|| site(&draft.quotes, chain, &part));
    let others: Vec<(u64, String)> = all.into_iter().filter(|s| *s != (chain, part.clone())).collect();
    for (c, p) in &others {
        for q in brought(data, &real(&draft.quotes, *c, p), chain, &part).0 {
            if !lead.iter().any(|x| x.key.eq_ignore_ascii_case(&q.key)) {
                draft.quotes.push(q.clone());
                lead.push(q);
            }
        }
    }
    let mut table = Table { chain, part: part.clone(), idx: Vec::new(), on: others.clone(), left: Vec::new() };
    for (c, p) in &others {
        let (here, left) = brought(data, &lead, *c, p);
        table.left.extend(left);
        written(&mut draft.quotes, here);
    }
    blanks_dropped(draft);
    table.idx = indices(&draft.quotes, chain, &part);
    let mut out = vec![table];
    for (c, p) in others {
        let here = brought(data, &lead, c, &p).0;
        let own: Vec<usize> = indices(&draft.quotes, c, &p).into_iter().filter(|i| !here.iter().any(|x| x.key.eq_ignore_ascii_case(&draft.quotes[*i].key))).collect();
        if !own.is_empty() {
            out.push(Table { chain: c, part: p, idx: own, on: Vec::new(), left: Vec::new() });
        }
    }
    out
}

fn written(quotes: &mut Vec<Quote>, more: Vec<Quote>) {
    for mut q in more {
        match quotes.iter_mut().find(|x| x.key.eq_ignore_ascii_case(&q.key)) {
            Some(x) => {
                q.set_accepts(x.accepts() == Some(true));
                *x = q;
            }
            None => quotes.push(q),
        }
    }
}

pub fn mirrored(data: &std::path::Path, draft: &mut Draft, before: &[Quote], table: &Table) {
    let now = site(&draft.quotes, table.chain, &table.part);
    if now == before {
        return;
    }
    for (chain, part) in &table.on {
        let here = brought(data, &now, *chain, part).0;
        if here.is_empty() {
            continue;
        }
        let gone: Vec<String> = brought(data, before, *chain, part).0.into_iter().map(|q| q.key).filter(|k| !here.iter().any(|q| q.key.eq_ignore_ascii_case(k))).collect();
        draft.quotes.retain(|q| !gone.iter().any(|k| k.eq_ignore_ascii_case(&q.key)));
        written(&mut draft.quotes, here);
    }
}

pub fn quotes_of(draft: &Draft, table: &Table) -> Vec<Quote> {
    site(&draft.quotes, table.chain, &table.part)
}

#[derive(Clone, Debug, PartialEq)]
pub struct VenueOn {
    pub adding: Adding,
    pub on: Vec<u64>,
    pub lacking: Vec<(u64, String)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VenueNew {
    pub open: bool,
    pub item: amanah::Item,
    pub quote_type: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VenueEdit {
    pub key: String,
    pub item: amanah::Item,
    pub quote_type: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Need {
    pub to: u64,
    pub to_name: String,
    pub of: NeedFor,
    pub title: String,
    pub src: Src,
    pub seeded: bool,
    pub shown: bool,
    pub venues: Vec<NeedVenue>,
    pub tokens: Vec<NeedToken>,
    pub carried: Vec<(String, usize)>,
    pub refused: Option<String>,
    pub evaluated: crate::align::Given,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Across {
    pub wrote: usize,
    pub left: Vec<amanah::LeftQuote>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NeedFor {
    Carry,
    Draft(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeedVenue {
    pub chain: u64,
    pub part: String,
    pub code: String,
    pub standard: bool,
    pub name: String,
    pub quotes: usize,
    pub typed: String,
    pub fill: Fill,
}

pub fn blanks_dropped(draft: &mut Draft) -> usize {
    let before = draft.quotes.len();
    let real: Vec<String> = draft.quotes.iter().filter(|q| !is_blank(q)).map(|q| venue_of(&q.key).to_ascii_lowercase()).collect();
    draft.quotes.retain(|q| !(is_blank(q) && real.contains(&venue_of(&q.key).to_ascii_lowercase())));
    before - draft.quotes.len()
}

#[derive(Clone, Debug, PartialEq)]
pub enum Src {
    Body(galeed::json::Value),
    Draft(Draft, String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fill {
    Empty,
    Typed,
    Checking,
    Ok,
    Bad(Said),
}

pub fn is_blank(q: &Quote) -> bool {
    let mut blank = Quote::blank(&q.key, &q.type_string);
    blank.set_accepts(q.accepts() == Some(true));
    q.key.split(amanah::KEY_SEP).nth(2).is_none() && *q == blank
}

pub(crate) fn venue_of(key: &str) -> String {
    key.split(amanah::KEY_SEP).take(2).collect::<Vec<_>>().join(amanah::KEY_SEP)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeedToken {
    pub chain: u64,
    pub address: String,
    pub label: String,
    pub decimals: u8,
    pub typed: String,
    pub fill: Fill,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Adding {
    Preset(&'static amanah::kinds::Preset),
    Custom(amanah::Item, Option<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    Form,
    NoCode,
    OtherCode,
    Decimals(u8),
    Unread(String),
    Read(crate::tokens::Reading),
    Unfound(String),
}
