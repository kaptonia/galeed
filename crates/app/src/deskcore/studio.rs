use crate::amanah::{self, Draft, Quote};

pub fn quotes_across(data: &std::path::Path, draft: &mut Draft, set: &[u64]) -> Across {
    let Some(first) = set.first().copied() else { return Across::default() };
    let mut wrote = 0;
    let mut left = Vec::new();
    let firsts: Vec<amanah::Quote> = draft.quotes.iter().filter(|q| q.chain() == first).cloned().collect();
    for q in firsts {
        let Some(id) = q.key.split(amanah::KEY_SEP).nth(1).map(str::to_string) else { continue };
        for to in set.iter().copied().filter(|c| *c != first) {
            if !draft.items.iter().any(|it| it.chain_id == to && it.key_part().eq_ignore_ascii_case(&id)) {
                continue;
            }
            let copy = match amanah::carry_quote(&q, to, &id, &|from, t| crate::tokens::same_on(data, from, t, to)) {
                Some(Ok(c)) => c,
                Some(Err(l)) => {
                    left.push(l);
                    continue;
                }
                None => continue,
            };
            match draft.quotes.iter_mut().find(|x| x.key == copy.key) {
                Some(x) if *x == copy => {}
                Some(x) => {
                    *x = copy;
                    wrote += 1;
                }
                None => {
                    draft.quotes.push(copy);
                    wrote += 1;
                }
            }
        }
    }
    blanks_dropped(draft);
    Across { wrote, left }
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
