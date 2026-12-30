use super::*;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Item {
    pub chain_id: u64,
    pub contract: String,
    pub code_hash: String,
    pub from_block: u64,
    pub reference: String,
    pub acceptance: Acceptance,
    pub views: Vec<ViewDecl>,
    pub actions: Vec<ActionDecl>,
    pub quote_keys: String,
    pub submitters: Vec<String>,
    pub standard: bool,
}

pub fn canon_addr(a: &str) -> String {
    a.trim().to_ascii_lowercase()
}

impl Item {
    pub fn value(&self) -> Value {
        let s = |x: &str| Value::Str(x.to_string());
        let mut m = vec![
            (member::ACCEPTANCE.to_string(), self.acceptance.value()),
            (member::CHAIN_ID.to_string(), Value::Int(self.chain_id)),
            (member::CODE_HASH.to_string(), s(&canon_addr(&self.code_hash))),
        ];
        if self.standard {
            m.push((member::FROM_BLOCK.to_string(), Value::Int(self.from_block)));
            if !self.reference.is_empty() {
                m.push((member::REFERENCE.to_string(), s(&canon_addr(&self.reference))));
            }
            if !self.actions.is_empty() {
                m.push((member::ACTIONS.to_string(), Value::Arr(self.actions.iter().map(action_value).collect())));
            }
            if !self.quote_keys.trim().is_empty() {
                m.push((member::QUOTE_KEYS.to_string(), s(self.quote_keys.trim())));
            }
        } else {
            m.push((member::CONTRACT.to_string(), s(&canon_addr(&self.contract))));
        }
        if !self.views.is_empty() {
            m.push((member::VIEWS.to_string(), Value::Arr(self.views.iter().map(view_value).collect())));
        }
        if let Some(subs) = self.submitters_value() {
            m.push((member::SUBMITTERS.to_string(), subs));
        }
        m.sort_by(|a, b| a.0.cmp(&b.0));
        Value::Obj(m)
    }

    fn submitters_value(&self) -> Option<Value> {
        let subs: Vec<Value> = self.submitters.iter().map(|a| canon_addr(a)).filter(|a| !a.is_empty()).map(Value::Str).collect();
        (!subs.is_empty()).then_some(Value::Arr(subs))
    }

    pub fn key_part(&self) -> &str {
        if self.standard { &self.code_hash } else { &self.contract }
    }

    pub fn reads_at(&self) -> &str {
        if self.standard { &self.reference } else { &self.contract }
    }
}

pub(crate) fn view_value(v: &ViewDecl) -> Value {
    let s = |x: &str| Value::Str(x.to_string());
    let mut m = vec![
        (member::AT.to_string(), Value::Int(v.at as u64)),
        (galeed_venue::read::view_key::FUNCTION.to_string(), s(&v.function)),
        (galeed_venue::read::view_key::INPUT.to_string(), s(&v.input)),
        (galeed_venue::read::view_key::LABEL.to_string(), s(&v.label)),
        (galeed_venue::read::view_key::RETURNS.to_string(), s(&v.returns)),
        (member::ROLE.to_string(), s(&v.role)),
        (member::TARGET.to_string(), s(&v.target)),
    ];
    m.sort_by(|a, b| a.0.cmp(&b.0));
    Value::Obj(m)
}

pub(super) fn action_value(a: &ActionDecl) -> Value {
    let s = |x: &str| Value::Str(x.to_string());
    let mut m = vec![
        (galeed_venue::read::view_key::FUNCTION.to_string(), s(&a.function)),
        (galeed_venue::read::view_key::INPUT.to_string(), s(&a.inputs)),
        (galeed_venue::read::view_key::LABEL.to_string(), s(&a.label)),
        (member::TARGET.to_string(), s(&a.target)),
    ];
    m.sort_by(|a, b| a.0.cmp(&b.0));
    Value::Obj(m)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    pub version: u64,
    pub text_md: String,
    pub name: String,
    pub items: Vec<Item>,
    pub quotes: Vec<Quote>,
    pub bench: String,
    pub verifiers: Vec<String>,
    pub anchor_chain_id: u64,
    pub one_fee_table: bool,
}

#[must_use]
pub struct ByAcceptance {
    pub draft: Draft,
    pub set: Vec<(String, bool)>,
}

impl Draft {

    pub fn item_of_quote(&self, key: &str) -> Option<&Item> {
        let mut parts = key.split(KEY_SEP);
        let chain = parts.next()?.trim().parse::<u64>().ok()?;
        let part = canon_addr(parts.next()?);
        self.items.iter().find(|it| it.chain_id == chain && canon_addr(it.key_part()) == part)
    }

    pub fn by_acceptance(mut self) -> ByAcceptance {
        let wants: Vec<Option<bool>> = self.quotes.iter().map(|q| self.item_of_quote(&q.key).map(|it| it.acceptance.mode == galeed_cli::names::MODE_VENUE)).collect();
        let mut set = Vec::new();
        for (q, want) in self.quotes.iter_mut().zip(wants) {
            if let Some(on) = want.filter(|on| q.accepts().is_some_and(|c| c != *on)) {
                q.set_accepts(on);
                set.push((q.key.clone(), on));
            }
        }
        ByAcceptance { draft: self, set }
    }

    pub fn with_shipped_views(mut self) -> Draft {
        for it in self.items.iter_mut().filter(|it| it.standard) {
            for v in super::kinds::by_code(&it.code_hash).map(super::kinds::Preset::views).unwrap_or_default() {
                let has = |x: &ViewDecl| x.function == v.function || (x.role == v.role && !galeed_cli::names::ROLE_MANY.contains(&v.role.as_str()));
                if !it.views.iter().any(has) {
                    it.views.push(v);
                }
            }
        }
        self
    }

    pub fn path(data: &Path, addr: &str) -> Option<PathBuf> {
        galeed_store::places::papers_dir(data, addr).map(|p| p.join(DRAFT_FILE))
    }

    pub fn read(data: &Path, addr: &str) -> Option<Draft> {
        Draft::look(data, addr).ok()
    }

    pub fn look(data: &Path, addr: &str) -> Result<Draft, Unread> {
        Draft::look_by(data, addr).map(|b| b.draft)
    }

    pub fn look_by(data: &Path, addr: &str) -> Result<ByAcceptance, Unread> {
        let path = Draft::path(data, addr).ok_or(Unread::NoHome)?;
        let home_here = path.parent().and_then(Path::parent).is_some_and(Path::is_dir);
        let raw = match galeed_store::local::read_opt(&path) {
            Ok(Some(r)) => r,
            Ok(None) => return Ok(ByAcceptance { draft: Draft::defaulted(Draft::default(), data, addr), set: Vec::new() }),
            Err(_) if !home_here => return Err(Unread::NoHome),
            Err(_) => return Err(Unread::Unreadable),
        };
        let v = json::read_open(&raw).ok_or(Unread::Format)?;
        if v.get(galeed_store::places::KEY_FORMAT_VERSION) != Some(&Value::Int(FORMAT_VERSION)) {
            return Err(Unread::Format);
        }
        let by = Draft::of(&v).by_acceptance();
        Ok(ByAcceptance { draft: Draft::defaulted(by.draft, data, addr), set: by.set })
    }

    fn defaulted(mut d: Draft, data: &Path, addr: &str) -> Draft {
        if d.anchor_chain_id == 0 {
            d.anchor_chain_id = crate::endpoints::home_chain(data, addr).unwrap_or(0);
        }
        d
    }

    fn stored(&self) -> Value {
        self.clone().by_acceptance().draft.value()
    }

    pub fn same_stored(&self, other: &Draft) -> bool {
        self == other || same_bytes(&self.stored(), &other.stored())
    }

    pub fn same_said(&self, other: &Draft, templates: &[Clause]) -> bool {
        self == other || super::diff(&self.body_with(templates), &other.body_with(templates)).iter().all(|(k, _, _)| k == member::VERSION)
    }

    pub fn write(&self, data: &Path, addr: &str) -> Result<(), String> {
        if let Some(label) = self.unkept_amount() {
            return Err(crate::lang::with_detail(crate::money::R_UNSAVED, label.name()));
        }
        let path = Draft::path(data, addr).ok_or_else(|| addr.to_string())?;
        if let Some(parent) = path.parent() {
            galeed_store::local::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        galeed_store::local::write(&path, &json::canonical(&self.stored()).map_err(|t| t.name().to_string())?).map_err(|e| e.to_string())
    }

    pub fn settle_amounts(&mut self, decimals: &mut dyn FnMut(u64, &str) -> Result<u8, &'static str>) -> Result<(), (&'static str, crate::lang::Key)> {
        for q in &mut self.quotes {
            let token = q.amount_token().unwrap_or_default().to_string();
            let chain = q.chain();
            let fields = q.fields();
            for (i, (_, name)) in fields.iter().enumerate() {
                if !super::field::ABSOLUTE.iter().any(|f| super::field::is(name, f)) {
                    continue;
                }
                let Some(cell) = q.cells.get_mut(i) else { continue };
                crate::money::settle(cell, &mut || decimals(chain, &token)).map_err(|why| (why, super::field_words(name).unwrap_or(crate::lang::Key::StudioQuoteOthers)))?;
            }
        }
        Ok(())
    }

    pub fn unkept_amount(&self) -> Option<crate::lang::Key> {
        self.quotes.iter().find_map(|q| {
            q.fields().iter().enumerate().find_map(|(i, (_, name))| {
                let amount = super::field::ABSOLUTE.iter().any(|f| super::field::is(name, f));
                (amount && crate::money::kept(q.cells.get(i).map_or("", String::as_str)).is_err()).then(|| super::field_words(name).unwrap_or(crate::lang::Key::StudioQuoteOthers))
            })
        })
    }

    pub fn value(&self) -> Value {
        let s = |x: &str| Value::Str(x.to_string());
        let mut m = vec![
            (galeed_store::places::KEY_FORMAT_VERSION.to_string(), Value::Int(FORMAT_VERSION)),
            (member::ANCHOR_CHAIN.to_string(), Value::Int(self.anchor_chain_id)),
            (member::BENCH.to_string(), s(&self.bench)),
            (member::NAME.to_string(), s(&self.name)),
            (member::ONE_FEE_TABLE.to_string(), Value::Bool(self.one_fee_table)),
            (member::QUOTES.to_string(), Value::Obj(self.quotes.iter().map(|q| (q.key.clone(), quote_draft_value(q))).collect())),
            (member::TEXT_MD.to_string(), s(&self.text_md)),
            (member::VERSION.to_string(), Value::Int(self.version)),
            (member::ITEMS.to_string(), Value::Arr(self.items.iter().map(item_draft_value).collect())),
            (member::VERIFIERS.to_string(), Value::Arr(self.verifiers.iter().map(|v| s(v)).collect())),
        ];
        m.sort_by(|a, b| a.0.cmp(&b.0));
        Value::Obj(m)
    }

    pub(crate) fn of(v: &Value) -> Draft {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        Draft {
            version: int_of(v, member::VERSION).unwrap_or(0),
            text_md: s(member::TEXT_MD),
            name: s(member::NAME),
            items: match v.get(member::ITEMS) {
                Some(Value::Arr(a)) => a.iter().map(item_of).collect(),
                _ => Vec::new(),
            },
            quotes: match v.get(member::QUOTES) {
                Some(Value::Obj(o)) => o.iter().map(|(k, q)| quote_of(k, q)).collect(),
                _ => Vec::new(),
            },
            bench: s(member::BENCH),
            verifiers: match v.get(member::VERIFIERS) {
                Some(Value::Arr(a)) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
                _ => Vec::new(),
            },
            anchor_chain_id: int_of(v, member::ANCHOR_CHAIN).unwrap_or(0),
            one_fee_table: v.get(member::ONE_FEE_TABLE) == Some(&Value::Bool(true)),
        }
    }

    pub fn body(&self) -> Value {
        self.body_with(&[])
    }

    pub fn body_with(&self, templates: &[Clause]) -> Value {
        let refs = clause_refs(&self.text_md, templates);
        let (venues, standards): (Vec<&Item>, Vec<&Item>) = self.items.iter().partition(|i| !i.standard);
        let mut m = vec![
            (member::TEXT_MD.to_string(), Value::Str(self.text_md.clone())),
            (member::TEXT_SHA256.to_string(), Value::Str(text_sha256(&self.text_md))),
            (member::VERSION.to_string(), Value::Int(self.version)),
            (member::TRACK.to_string(), Value::Obj(vec![(member::KIND.to_string(), Value::Str(galeed_cli::names::TRACK_PERSONAL.to_string()))])),
        ];
        if !venues.is_empty() {
            m.push((member::VENUES.to_string(), Value::Arr(venues.iter().map(|i| i.value()).collect())));
        }
        if !standards.is_empty() {
            m.push((member::STANDARDS.to_string(), Value::Arr(standards.iter().map(|i| i.value()).collect())));
        }
        if !self.quotes.is_empty() {
            m.push((member::QUOTES.to_string(), Value::Obj(quote_rows(&self.clone().by_acceptance().draft.quotes))));
        }
        if !self.bench.trim().is_empty() {
            m.push((member::BENCH.to_string(), Value::Str(self.bench.clone())));
        } else if !self.verifiers.is_empty() {
            m.push((member::BENCH.to_string(), Value::Arr(self.verifiers.iter().map(|v| Value::Str(v.clone())).collect())));
        }
        if self.anchor_chain_id != 0 {
            m.push((member::ANCHOR_CHAIN.to_string(), Value::Int(self.anchor_chain_id)));
        }
        if !refs.is_empty() {
            m.push((member::CLAUSE_REFS.to_string(), Value::Arr(refs.into_iter().map(Value::Str).collect())));
        }
        m.sort_by(|a, b| a.0.cmp(&b.0));
        Value::Obj(m)
    }

    pub fn scroll(&self, judge: &str, heads: &ScrollHeads<'_>) -> Vec<(String, String)> {
        let body = self.body();
        let at = |k: &str| body.get(k).map(preview_text).unwrap_or_default();
        vec![
            (heads.judge.to_string(), judge.to_string()),
            (heads.venues.to_string(), crate::lang::two_lines(at(member::VENUES), at(member::STANDARDS))),
            (heads.fees.to_string(), self.quotes.iter().filter_map(|q| q.lapse().map(|c| format!("{} · {}", q.key, super::lapse_words(c)))).fold(at(member::QUOTES), |acc, l| crate::lang::two_lines(acc, l))),
            (heads.data.to_string(), crate::lang::two_lines(collect_member(&body, member::VIEWS), collect_member(&body, member::ACTIONS))),
            (heads.verifiers.to_string(), at(member::BENCH)),
            (heads.text.to_string(), self.text_md.clone()),
            (heads.digest.to_string(), at(member::TEXT_SHA256)),
        ]
    }

}

pub fn same_bytes(a: &Value, b: &Value) -> bool {
    match (json::canonical(a), json::canonical(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

pub fn preview_text(v: &Value) -> String {
    match v {
        Value::Str(s) => s.clone(),
        other => json::canonical_text(other),
    }
}

pub struct ScrollHeads<'a> {
    pub judge: &'a str,
    pub venues: &'a str,
    pub fees: &'a str,
    pub data: &'a str,
    pub verifiers: &'a str,
    pub text: &'a str,
    pub digest: &'a str,
}

pub(super) fn collect_member(body: &Value, k: &str) -> String {
    let Some(Value::Arr(items)) = body.get(member::STANDARDS) else { return String::new() };
    let mut out = Vec::new();
    for it in items {
        if let Some(v) = it.get(k) {
            out.push(json::canonical_text(v));
        }
    }
    out.join("\n")
}

pub fn quote_rows(quotes: &[Quote]) -> Vec<(String, Value)> {
    let mut rows: Vec<(String, Value)> = quotes.iter().map(|q| (q.key.clone(), Value::Str(q.encode().map(|b| galeed::hexform::encode(&b)).unwrap_or_default()))).collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows
}

pub fn accept_apart(body: &Value, type_of: &dyn Fn(&str) -> Option<String>) -> bool {
    let list = |k: &str, standard: bool| match body.get(k) {
        Some(Value::Arr(a)) => a.iter().map(|v| Item { standard, ..item_of(v) }).collect(),
        _ => Vec::new(),
    };
    let quotes = match body.get(member::QUOTES) {
        Some(Value::Obj(rows)) => rows
            .iter()
            .filter_map(|(key, v)| {
                let bytes = galeed::hexform::decode_digits(v.as_str()?.strip_prefix("0x")?.as_bytes())?;
                let type_string = type_of(key)?;
                let cells = galeed_venue::quote::cells_of(&type_string, &bytes)?;
                Some(Quote { key: key.clone(), type_string, cells })
            })
            .collect(),
        _ => Vec::new(),
    };
    let items: Vec<Item> = list(member::VENUES, false).into_iter().chain(list(member::STANDARDS, true)).collect();
    let written = Draft { items, quotes, ..Draft::default() };
    !written.by_acceptance().set.is_empty()
}

pub(super) fn quote_draft_value(q: &Quote) -> Value {
    Value::Obj(vec![
        (member::CELLS.to_string(), Value::Arr(q.cells.iter().map(|c| Value::Str(c.clone())).collect())),
        (member::TYPE_STRING.to_string(), Value::Str(q.type_string.clone())),
    ])
}

pub(super) fn quote_of(key: &str, v: &Value) -> Quote {
    let mut q = Quote::blank(key, v.get(member::TYPE_STRING).and_then(Value::as_str).unwrap_or_default());
    if let Some(Value::Arr(a)) = v.get(member::CELLS) {
        for (i, x) in a.iter().enumerate() {
            let cell = x.as_str().unwrap_or_default().to_string();
            match q.cells.get_mut(i) {
                Some(c) => *c = cell,
                None => q.cells.push(cell),
            }
        }
    }
    q
}

pub(super) fn item_draft_value(i: &Item) -> Value {
    let mut m = match i.value() {
        Value::Obj(m) => m,
        _ => Vec::new(),
    };
    m.push((member::STANDARD.to_string(), Value::Bool(i.standard)));
    if i.standard {
        m.push((member::CONTRACT.to_string(), Value::Str(i.contract.clone())));
    }
    m.sort_by(|a, b| a.0.cmp(&b.0));
    Value::Obj(m)
}

pub(super) fn item_of(v: &Value) -> Item {
    let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let acc = v.get(member::ACCEPTANCE);
    Item {
        chain_id: int_of(v, member::CHAIN_ID).unwrap_or(0),
        contract: s(member::CONTRACT),
        code_hash: s(member::CODE_HASH),
        from_block: int_of(v, member::FROM_BLOCK).unwrap_or(0),
        reference: s(member::REFERENCE),
        quote_keys: s(member::QUOTE_KEYS),
        submitters: submitters_of(v),
        acceptance: Acceptance {
            mode: acc.and_then(|a| a.get(member::MODE)).and_then(Value::as_str).unwrap_or(galeed_cli::names::MODE_MANUAL).to_string(),
            max_open: acc.and_then(|a| int_of(a, member::MAX_OPEN)),
        },
        views: match v.get(member::VIEWS) {
            Some(Value::Arr(a)) => a.iter().map(view_of).collect(),
            _ => Vec::new(),
        },
        actions: match v.get(member::ACTIONS) {
            Some(Value::Arr(a)) => a.iter().map(action_of).collect(),
            _ => Vec::new(),
        },
        standard: v.get(member::STANDARD) == Some(&Value::Bool(true)),
    }
}

pub fn submitters_typed(text: &str) -> Vec<String> {
    text.split([',', ' ', '\t', '\n']).map(str::trim).filter(|x| !x.is_empty()).map(str::to_string).collect()
}

pub fn declared_submitters(body: &Value, chain_id: u64, venue: &str, code_hash: &str, standard: bool) -> Vec<String> {
    let key = if standard { member::STANDARDS } else { member::VENUES };
    let Some(Value::Arr(items)) = body.get(key) else { return Vec::new() };
    let mut out: Vec<String> = Vec::new();
    for it in items {
        let s = |k: &str| it.get(k).and_then(Value::as_str).map(canon_addr).unwrap_or_default();
        let same = int_of(it, member::CHAIN_ID) == Some(chain_id) && if standard { s(member::CODE_HASH) == canon_addr(code_hash) } else { s(member::CONTRACT) == canon_addr(venue) };
        if same {
            out.extend(submitters_of(it).into_iter().filter(|a| !out.contains(a)).collect::<Vec<_>>());
        }
    }
    out
}

pub fn submitters_of(item: &Value) -> Vec<String> {
    match item.get(member::SUBMITTERS) {
        Some(Value::Arr(a)) => a.iter().filter_map(Value::as_str).map(canon_addr).collect(),
        _ => Vec::new(),
    }
}

pub(super) fn view_of(v: &Value) -> ViewDecl {
    let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    ViewDecl {
        function: s(galeed_venue::read::view_key::FUNCTION),
        input: s(galeed_venue::read::view_key::INPUT),
        returns: s(galeed_venue::read::view_key::RETURNS),
        label: s(galeed_venue::read::view_key::LABEL),
        role: s(member::ROLE),
        at: int_of(v, member::AT).unwrap_or(0) as usize,
        target: s(member::TARGET),
    }
}

pub(super) fn action_of(v: &Value) -> ActionDecl {
    let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    ActionDecl {
        function: s(galeed_venue::read::view_key::FUNCTION),
        inputs: s(galeed_venue::read::view_key::INPUT),
        target: s(member::TARGET),
        label: s(galeed_venue::read::view_key::LABEL),
    }
}

#[cfg(test)]
mod preview_tests {
    use super::preview_text;
    use galeed::json::Value;

    #[test]
    fn a_text_value_is_shown_without_quotes() {
        assert_eq!(preview_text(&Value::Str("0xe3b0".into())), "0xe3b0");
        assert_eq!(preview_text(&Value::Arr(vec![Value::Str("a".into())])), "[\"a\"]");
        assert_eq!(preview_text(&Value::Int(7)), "7");
    }
}

#[cfg(test)]
mod stored_form_tests {
    use super::*;

    fn quote(key: &str) -> Quote {
        Quote::blank(key, "(address token, uint256 fee)")
    }

    fn back(d: &Draft) -> Draft {
        Draft::of(&json::read_open(&json::canonical(&d.stored()).expect("a stored form")).expect("read back"))
    }

    #[test]
    fn a_draft_saved_and_read_back_is_the_same_draft_whatever_order_its_venues_were_added_in() {
        let item = |chain: u64, contract: &str| super::super::Item { chain_id: chain, contract: contract.to_string(), submitters: vec!["0xB0".into(), "0xa0".into()], ..Default::default() };
        let hand = Draft { items: vec![item(11_155_111, "0xBb"), item(10, "0xAa")], quotes: vec![quote("eip155:11155111/0xbb"), quote("eip155:10/0xaa")], ..Draft::default() };
        assert!(hand.same_stored(&back(&hand)), "a venue added after one whose key sorts later: saved, then read back from the disk");
        let other = Draft { quotes: vec![quote("eip155:10/0xaa")], ..hand.clone() };
        assert!(!other.same_stored(&back(&hand)), "a fee table taken away is a change");

        let (mut now, mut kept) = (Some(hand.clone()), Some(hand.clone()));
        now.as_mut().unwrap().text_md = "one more line".into();
        let moved = crate::state::nav::follow_disk(&mut now, &mut kept, Some(back(&hand)), Draft::same_stored);
        assert!(!moved, "the disk holds what this window saved; victim: a judge told the draft changed elsewhere, who reads it again and loses the line");
        assert_eq!(now.unwrap().text_md, "one more line");
    }
}
