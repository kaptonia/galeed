use galeed::json::{self, Value};

pub const SCHEME: &str = "evidence:sha256:0x";
pub const LABEL_SEP: &str = " · ";
pub const BLOCK_MARK: &str = "块 ";
pub const CLASSES: [&str; 2] = ["验证人报告", "场所证据"];
pub const HASH_DIGITS: usize = 64;

pub mod body {
    pub const SUBJECT_REF: &str = "subjectRef";
    pub const AMANAH: &str = "amanah";
    pub const VERDICT_MD: &str = "verdict_md";
    pub const DECISION: &str = "decision";
    pub const EVIDENCE: &str = "evidence";
    pub const RUNG: &str = "rung";
    pub const EXTRA_HASH: &str = "extraHash";
    pub const MANIFEST: &str = "manifest";
    pub const PRODUCED: &str = "produced";
    pub const COMMITTED_BY: &str = "committedBy";
    pub const COMMITTED_REF: &str = "committedRef";
    pub const VERIFIER: &str = "verifier";
    pub const NOTE_HASH: &str = "noteHash";
    pub const ID: &str = "id";
    pub const SEAT: &str = "seat";
    pub const KIND: &str = "kind";
    pub const CHAIN_ID: &str = "chainId";
    pub const CONTRACT: &str = "contract";
    pub const CODE_HASH: &str = "codeHash";
}

pub fn subject_ref(chain_id: u64, contract: &str, code_hash: &str, case_id: &str, seat: u64) -> Value {
    let s = |x: &str| Value::Str(x.to_string());
    let c = |x: &str| s(&crate::amanah::canon_addr(x));
    Value::Obj(vec![
        (body::CHAIN_ID.to_string(), Value::Int(chain_id)),
        (body::CODE_HASH.to_string(), c(code_hash)),
        (body::CONTRACT.to_string(), c(contract)),
        (body::ID.to_string(), c(case_id)),
        (body::KIND.to_string(), s(galeed::body::KIND_EVM)),
        (body::SEAT.to_string(), Value::Int(seat)),
    ])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cite {
    pub class: String,
    pub by: String,
    pub short_addr: String,
    pub block: u64,
    pub manifest: String,
}

impl Cite {
    pub fn render(&self) -> String {
        format!("[{}{LABEL_SEP}{} {}{LABEL_SEP}{BLOCK_MARK}{}]({SCHEME}{})", self.class, self.by, self.short_addr, self.block, self.manifest.trim_start_matches("0x"))
    }

    pub fn value(&self) -> Value {
        Value::Obj(vec![
            ("block".to_string(), Value::Int(self.block)),
            ("by".to_string(), Value::Str(self.by.clone())),
            ("class".to_string(), Value::Str(self.class.clone())),
            ("manifest".to_string(), Value::Str(self.manifest.clone())),
            ("shortAddr".to_string(), Value::Str(self.short_addr.clone())),
        ])
    }

    pub fn of_value(v: &Value) -> Option<Cite> {
        Some(Cite {
            class: v.get("class")?.as_str()?.to_string(),
            by: v.get("by")?.as_str()?.to_string(),
            short_addr: v.get("shortAddr")?.as_str()?.to_string(),
            block: match v.get("block")? {
                Value::Int(n) => *n,
                _ => return None,
            },
            manifest: v.get("manifest")?.as_str()?.to_string(),
        })
    }

    pub fn is_report(&self) -> bool {
        self.class == CLASSES[0]
    }
}

pub fn cites_in(body: &str) -> Vec<Cite> {
    let b: Vec<char> = body.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] != '[' {
            i += 1;
            continue;
        }
        let Some(close) = (i + 1..b.len()).find(|j| b[*j] == ']') else { break };
        if close + 1 >= b.len() || b[close + 1] != '(' {
            i += 1;
            continue;
        }
        let Some(end) = (close + 2..b.len()).find(|j| b[*j] == ')') else { break };
        let label: String = b[i + 1..close].iter().collect();
        let link: String = b[close + 2..end].iter().collect();
        match parse_one(&label, &link) {
            Some(c) => {
                out.push(c);
                i = end + 1;
            }
            None => i += 1,
        }
    }
    out
}


fn parse_one(label: &str, link: &str) -> Option<Cite> {
    let rest = link.strip_prefix(SCHEME)?;
    if rest.chars().count() != HASH_DIGITS || !rest.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)) {
        return None;
    }
    if chip(label) {
        return Some(Cite { class: String::new(), by: String::new(), short_addr: String::new(), block: 0, manifest: format!("0x{rest}") });
    }
    labelled(label, rest)
}

pub const CHIP_OPEN: char = '〔';
pub const CHIP_CLOSE: char = '〕';

pub fn chip(label: &str) -> bool {
    label.starts_with(CHIP_OPEN) && label.ends_with(CHIP_CLOSE) && label.chars().count() > 2
}


fn labelled(label: &str, rest: &str) -> Option<Cite> {
    let segs: Vec<&str> = label.split(LABEL_SEP).collect();
    if segs.len() != 3 {
        return None;
    }
    let class = segs[0].to_string();
    if !CLASSES.contains(&class.as_str()) {
        return None;
    }
    let mid: Vec<&str> = segs[1].rsplitn(2, ' ').collect();
    if mid.len() != 2 {
        return None;
    }
    let (short_addr, by) = (mid[0].to_string(), mid[1].to_string());
    if short_addr.is_empty() || by.is_empty() {
        return None;
    }
    let block: u64 = galeed_roster::int_spelling(segs[2].strip_prefix(BLOCK_MARK)?)?;
    Some(Cite { class, by, short_addr, block, manifest: format!("0x{rest}") })
}

pub fn cited_manifests(cites: &[Cite]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in cites {
        if !out.contains(&c.manifest) {
            out.push(c.manifest.clone());
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Committed {
    pub chain: u64,
    pub case_id: String,
    pub at: String,
    pub manifest: String,
    pub by: String,
    pub block: u64,
    pub log_index: u64,
    pub verifier: Option<String>,
    pub note_hash: Option<String>,
    pub produced: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ByGroup {
    Parties,
    Verifiers,
    Seat,
    Declared,
    Others,
}

impl ByGroup {
    pub const ALL: [ByGroup; 5] = [ByGroup::Parties, ByGroup::Verifiers, ByGroup::Seat, ByGroup::Declared, ByGroup::Others];
    pub fn key(self) -> &'static str {
        match self {
            ByGroup::Parties => "verdict.by.parties",
            ByGroup::Verifiers => "verdict.by.verifiers",
            ByGroup::Seat => "verdict.by.seat",
            ByGroup::Declared => "verdict.by.declared",
            ByGroup::Others => "verdict.by.others",
        }
    }

    pub fn sentence(self) -> crate::lang::Key {
        match self {
            ByGroup::Parties => crate::lang::Key::ColParties,
            ByGroup::Verifiers => crate::lang::Key::IdSeatVerifier,
            ByGroup::Seat => crate::lang::Key::VerdictBySelf,
            ByGroup::Declared => crate::lang::Key::VerdictByDeclared,
            ByGroup::Others => crate::lang::Key::VerdictByOthers,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            ByGroup::Parties => galeed_venue::seat::field::PARTIES,
            ByGroup::Verifiers => "verifiers",
            ByGroup::Seat => "seat",
            ByGroup::Declared => "declared",
            ByGroup::Others => "others",
        }
    }
    pub fn open(self) -> bool {
        self != ByGroup::Others
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Submitters {
    pub parties: Vec<String>,
    pub verifiers: Vec<String>,
    pub declared: Vec<String>,
    pub selves: Vec<String>,
}

impl Submitters {
    pub fn union(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for a in self.parties.iter().chain(&self.verifiers).chain(&self.selves).chain(&self.declared) {
            let a = crate::amanah::canon_addr(a);
            if galeed::hexform::is_hex20(&a) && !out.contains(&a) {
                out.push(a);
            }
        }
        out
    }

    pub fn group_of(&self, by: &str) -> ByGroup {
        let by = crate::amanah::canon_addr(by);
        let has = |list: &[String]| list.iter().any(|a| crate::amanah::canon_addr(a) == by);
        if has(&self.parties) {
            ByGroup::Parties
        } else if has(&self.verifiers) {
            ByGroup::Verifiers
        } else if has(&self.selves) {
            ByGroup::Seat
        } else if has(&self.declared) {
            ByGroup::Declared
        } else {
            ByGroup::Others
        }
    }
}

pub fn default_set(parties: &[String], verifiers: &[String], declared: &[String], selves: &[String]) -> Submitters {
    Submitters { parties: parties.to_vec(), verifiers: verifiers.to_vec(), declared: declared.to_vec(), selves: selves.to_vec() }
}


pub fn submitters_for(data: &std::path::Path, addr: &str, rows: &[crate::ledger::Row], seat: &crate::watch::Seat, item: &crate::watch::Item, record_keys: &dyn Fn(&str) -> Vec<String>) -> Submitters {
    let mut verifiers: Vec<String> = Vec::new();
    for v in crate::dossier::case_verifiers(data, addr, rows, &seat.case_id) {
        for k in std::iter::once(v.clone()).chain(record_keys(&v)) {
            let k = k.to_ascii_lowercase();
            if !verifiers.contains(&k) {
                verifiers.push(k);
            }
        }
    }
    let versions = crate::amanah::personal(&crate::amanah::versions(rows));
    let declared = versions.last().map(|v| crate::amanah::declared_submitters(&v.body, item.chain_id, seat.venue_at(item), &item.code_hash, item.standard)).unwrap_or_default();
    default_set(&seat.parties, &verifiers, &declared, &crate::exhibits::selves_of(data, addr))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CaseCommitted {
    pub chain: u64,
    pub at: String,
    pub case_id: String,
    pub set: Submitters,
    pub sourcing: &'static str,
    pub all: Option<Result<usize, crate::publish::CommittedRefused>>,
    pub all_sourcing: &'static str,
    pub says: Option<crate::publish::CommittedRefused>,
    pub strays: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ByAddr {
    pub by: String,
    pub rows: Vec<Committed>,
}

pub fn grouped(set: &Submitters, rows: &[Committed]) -> Vec<(ByGroup, Vec<ByAddr>)> {
    let order: Vec<String> = set.union();
    let mut out: Vec<(ByGroup, Vec<ByAddr>)> = Vec::new();
    for g in ByGroup::ALL {
        let mut addrs: Vec<String> = rows.iter().filter(|c| set.group_of(&c.by) == g).map(|c| crate::amanah::canon_addr(&c.by)).collect();
        addrs.sort_by_key(|a| (order.iter().position(|x| x == a).unwrap_or(usize::MAX), a.clone()));
        addrs.dedup();
        let groups: Vec<ByAddr> = addrs
            .into_iter()
            .map(|by| {
                let mut mine: Vec<Committed> = rows.iter().filter(|c| crate::amanah::canon_addr(&c.by) == by).cloned().collect();
                mine.sort_by(|a, b| a.block.cmp(&b.block).then_with(|| a.manifest.cmp(&b.manifest)));
                ByAddr { by, rows: mine }
            })
            .collect();
        if !groups.is_empty() {
            out.push((g, groups));
        }
    }
    out
}

pub fn cite_set(cites: &[Cite], default: &[Committed], all: impl FnOnce() -> Result<Vec<Committed>, &'static str>) -> Result<Vec<Committed>, &'static str> {
    let wanted = cited_manifests(cites);
    if wanted.iter().all(|m| default.iter().any(|c| c.manifest.eq_ignore_ascii_case(m))) {
        return Ok(default.to_vec());
    }
    all()
}


pub fn evidence_of(cites: &[Cite], committed: &[Committed]) -> Vec<Value> {
    cited_manifests(cites)
        .into_iter()
        .filter_map(|m| committed.iter().find(|c| c.manifest.eq_ignore_ascii_case(&m)))
        .map(evidence_value)
        .collect()
}


fn evidence_value(c: &Committed) -> Value {
    let mut m = vec![
        (body::COMMITTED_BY.to_string(), Value::Str(c.by.clone())),
        (body::COMMITTED_REF.to_string(), Value::Str(format!("0x{:064x}", c.block))),
        (body::MANIFEST.to_string(), Value::Str(c.manifest.clone())),
        (body::PRODUCED.to_string(), Value::Bool(c.produced)),
    ];
    if let (Some(v), Some(n)) = (&c.verifier, &c.note_hash) {
        m.push((body::NOTE_HASH.to_string(), Value::Str(n.clone())));
        m.push((body::VERIFIER.to_string(), Value::Str(v.clone())));
    }
    m.sort_by(|a, b| a.0.cmp(&b.0));
    Value::Obj(m)
}

pub fn unresolved(cites: &[Cite], stored: &[String]) -> Vec<String> {
    cited_manifests(cites).into_iter().filter(|m| !stored.iter().any(|s| s.eq_ignore_ascii_case(m))).collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rungs {
    pub rungs: u64,
    pub min: u64,
    pub max: u64,
}

impl Rungs {
    pub fn has_ladder(&self) -> bool {
        self.rungs > 0
    }
}

pub fn rung_ok(r: Rungs, rung: u64) -> bool {
    if !r.has_ladder() {
        return rung == 0;
    }
    rung >= r.min && rung <= r.max && rung < r.rungs
}



pub const EXTRA_UNWANTED: &str = "extra-unwanted";
pub const EXTRA_SHAPE: &str = "extra-shape";
pub const EXTRA_WANTED: &str = "extra-wanted";

pub fn extra_fits(extra_type: &str, extra: &[u8]) -> Result<(), &'static str> {
    let ty = extra_type.trim();
    if ty.is_empty() {
        return if extra.is_empty() { Ok(()) } else { Err(EXTRA_UNWANTED) };
    }
    let cells = galeed_venue::abi::shape(ty).map_err(|_| EXTRA_SHAPE)?;
    if cells.is_empty() || extra.len() != cells.len() * 32 {
        return Err(EXTRA_SHAPE);
    }
    let decodes = cells.iter().zip(extra.chunks_exact(32)).all(|((leaf, _), w)| <&[u8; 32]>::try_from(w).ok().and_then(|w| galeed_venue::abi::decode_word(leaf, w)).is_some());
    if decodes {
        Ok(())
    } else {
        Err(EXTRA_SHAPE)
    }
}

pub const CHECKS: [&str; 9] = [
    "verdict.check.cited",
    "verdict.check.submitted",
    "verdict.check.rung",
    "verdict.check.rules",
    "verdict.check.signers",
    "verdict.check.subject",
    "verdict.check.table",
    "verdict.check.sentences",
    "verdict.check.governing",
];

pub const WARNS: [bool; 9] = [true, false, false, false, true, false, true, true, true];

pub const UNMET: [Option<crate::lang::Key>; 9] = {
    use crate::lang::Key;
    [Some(Key::VerdictUnmetCited), None, None, None, Some(Key::VerdictUnmetSigners), None, Some(Key::VerdictUnmetTable), Some(Key::VerdictUnmetSentences), Some(Key::VerdictUnmetGoverning)]
};

pub fn unmet(check: &str) -> Option<crate::lang::Key> {
    CHECKS.iter().position(|k| *k == check).and_then(|i| UNMET[i])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checkout {
    pub passed: [bool; 9],
    pub missing: Vec<&'static str>,
    pub warnings: Vec<&'static str>,
}

impl Checkout {
    pub fn of(passed: [bool; 9]) -> Checkout {
        let failed = |warn: bool| CHECKS.iter().zip(passed).enumerate().filter(|(i, (_, ok))| !*ok && warns(*i) == warn).map(|(_, (k, _))| *k).collect();
        Checkout { passed, missing: failed(false), warnings: failed(true) }
    }

    pub fn ok(&self) -> bool {
        self.missing.is_empty()
    }
}

pub fn warns(i: usize) -> bool {
    WARNS[i]
}


pub struct Draft<'a> {
    pub verdict_md: &'a str,
    pub committed: &'a [Committed],
    pub stored: &'a [String],
    pub rungs: Rungs,
    pub rung: u64,
    pub amanah: &'a str,
    pub signers_checked: bool,
    pub subject_id: &'a str,
    pub subject_seat: u64,
    pub case_id: &'a str,
    pub seat: u64,
    pub chain_id: u64,
    pub contract: &'a str,
    pub code_hash: &'a str,
    pub governed: bool,
}

pub fn checkout(d: &Draft<'_>) -> Checkout {
    let cites = cites_in(d.verdict_md);
    let passed = [
        !cites.is_empty(),
        unresolved(&cites, d.stored).is_empty(),
        rung_ok(d.rungs, d.rung),
        galeed::hexform::is_hex32(d.amanah.trim()),
        d.signers_checked,
        d.subject_id.eq_ignore_ascii_case(d.case_id) && d.subject_seat == d.seat,
        has_table(d.verdict_md),
        every_cited_line_stands_alone(d.verdict_md),
        d.governed,
    ];
    Checkout::of(passed)
}


pub fn has_table(md: &str) -> bool {
    let lines: Vec<&str> = md.lines().map(str::trim).collect();
    lines.windows(2).any(|w| {
        w[0].starts_with('|')
            && w[1].starts_with('|')
            && w[1].chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
            && w[1].contains('-')
    })
}

pub const SENTENCE_MIN: usize = 6;

pub fn every_cited_line_stands_alone(md: &str) -> bool {
    md.lines().filter(|l| !cites_in(l).is_empty()).all(|l| {
        let rest = without_cites(l);
        let words = rest.chars().filter(|c| c.is_alphanumeric()).count();
        words >= SENTENCE_MIN
    })
}

pub fn cite_spans(line: &str) -> Vec<(usize, usize, String)> {
    let b: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] != '[' {
            i += 1;
            continue;
        }
        let Some(close) = (i + 1..b.len()).find(|j| b[*j] == ']') else { break };
        if close + 1 >= b.len() || b[close + 1] != '(' {
            i += 1;
            continue;
        }
        let Some(end) = (close + 2..b.len()).find(|j| b[*j] == ')') else { break };
        let label: String = b[i + 1..close].iter().collect();
        let link: String = b[close + 2..end].iter().collect();
        match parse_one(&label, &link) {
            Some(c) => {
                out.push((i, end + 1, c.manifest));
                i = end + 1;
            }
            None => i += 1,
        }
    }
    out
}

pub fn without_cites(line: &str) -> String {
    let b: Vec<char> = line.chars().collect();
    let mut out = String::new();
    let mut at = 0;
    for (a, z, _) in cite_spans(line) {
        out.extend(&b[at..a]);
        at = z;
    }
    out.extend(&b[at..]);
    out
}

pub fn cite_text(name: &str, manifest: &str) -> String {
    format!("[{CHIP_OPEN}{}{CHIP_CLOSE}]({SCHEME}{})", crate::lang::fill1(crate::lang::Key::CiteChip, name), manifest.trim_start_matches("0x").to_ascii_lowercase())
}

pub fn lines_after(md: &mut String, at: usize, lines: &[String]) {
    if lines.is_empty() {
        return;
    }
    let eol = md.chars().skip(at).position(|c| c == '\n').map_or_else(|| md.chars().count(), |k| at + k);
    let byte = md.char_indices().nth(eol).map_or(md.len(), |(b, _)| b);
    md.insert_str(byte, &format!("\n{}", lines.join("\n")));
}

pub fn relabel(md: &str, name_of: &dyn Fn(&str) -> Option<String>) -> String {
    md.split('\n')
        .map(|line| {
            let b: Vec<char> = line.chars().collect();
            let mut out = String::new();
            let mut at = 0;
            for (a, z, m) in cite_spans(line) {
                out.extend(&b[at..a]);
                match name_of(&m).filter(|_| b.get(a + 1) == Some(&CHIP_OPEN)) {
                    Some(n) => out.push_str(&cite_text(&n, &m)),
                    None => out.extend(&b[a..z]),
                }
                at = z;
            }
            out.extend(&b[at..]);
            out
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn named(md: &str, names: &[(String, String)]) -> String {
    relabel(md, &|m| names.iter().find(|(x, _)| x.eq_ignore_ascii_case(m)).map(|(_, n)| n.clone()))
}

pub fn verdict_body(d: &Draft<'_>, cites: &[Cite], extra: Option<&[u8]>, dossier_hash: Option<&str>) -> Value {
    let mut decision = vec![(body::RUNG.to_string(), Value::Int(if d.rungs.has_ladder() { d.rung } else { 0 }))];
    if let Some(x) = extra.filter(|x| !x.is_empty()) {
        decision.push((body::EXTRA_HASH.to_string(), Value::Str(galeed::hexform::encode(&galeed::cryptox::keccak256(x)))));
    }
    decision.sort_by(|a, b| a.0.cmp(&b.0));
    let mut m = vec![
        (body::AMANAH.to_string(), Value::Str(d.amanah.to_string())),
        (body::DECISION.to_string(), Value::Obj(decision)),
        (body::EVIDENCE.to_string(), Value::Arr(evidence_of(cites, d.committed))),
        (body::SUBJECT_REF.to_string(), subject_ref(d.chain_id, d.contract, d.code_hash, d.case_id, d.seat)),
        (body::VERDICT_MD.to_string(), Value::Str(d.verdict_md.to_string())),
    ];
    if let Some(h) = dossier_hash {
        m.push((crate::dossier::BODY_DOSSIER.to_string(), Value::Str(h.to_string())));
    }
    m.sort_by(|a, b| a.0.cmp(&b.0));
    Value::Obj(m)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    Final { state: String },
    ValueRule { why: String },
    NotLanded { why: String },
}

impl Refused {
    pub fn says(&self) -> &'static str {
        match self {
            Refused::Final { .. } => SAYS_FINAL,
            Refused::ValueRule { .. } => SAYS_VALUE_RULE,
            Refused::NotLanded { .. } => SAYS_NOT_LANDED,
        }
    }
    pub fn red(&self) -> bool {
        !matches!(self, Refused::Final { .. })
    }
    pub fn resendable(&self) -> bool {
        matches!(self, Refused::ValueRule { .. })
    }
}

pub fn unsent_said(got: &Refused) -> String {
    use galeed_cli::names as n;
    match got {
        Refused::NotLanded { why } if [n::R_RECEIPT, n::R_REFUSED_TX, n::R_TX_VOID, n::R_QUEUE].contains(&why.split(crate::lang::DETAIL_JOIN).next().unwrap_or_default()) => why.clone(),
        Refused::NotLanded { why } => crate::lang::with_detail(SAYS_NOT_LANDED, why),
        other => other.says().to_string(),
    }
}

pub const SAYS_FINAL: &str = "verdict.refused.final";
pub const SAYS_VALUE_RULE: &str = "verdict.refused.value-rule";
pub const SAYS_NOT_LANDED: &str = "verdict.refused.not-landed";

pub fn classify(state_name: &str, why: &str, value_rule: bool) -> Refused {
    let s = galeed_venue::seat::STATES;
    if state_name != s[4] && galeed_venue::seat::STATES.contains(&state_name) && galeed_venue::seat::is_final(state_name) {
        return Refused::Final { state: state_name.to_string() };
    }
    if value_rule && state_name == galeed_venue::seat::STATES[1] {
        return Refused::ValueRule { why: why.to_string() };
    }
    Refused::NotLanded { why: why.to_string() }
}


pub struct Pack {
    pub rows: Vec<crate::dossier::FileCheck>,
    pub says: &'static str,
    pub unpacked: bool,
}

pub const PACK_OK: &str = "verdict.pack.ok";
pub const PACK_HASH_DIFFERS: &str = "verdict.pack.hash-differs";
pub const PACK_FILE_DIFFERS: &str = "verdict.pack.file-differs";
pub const PACK_UNREADABLE: &str = "verdict.pack.unreadable";
pub const PACK_NOT_CANONICAL: &str = "verdict.pack.not-canonical";
pub const PACK_NAME_MALFORMED: &str = "verdict.pack.name-malformed";
pub const PACK_UNREGISTERED: &str = "verdict.pack.unregistered";

pub const PACK_STAGES: [&str; 4] = ["verdict.pack.stage.digest", "verdict.pack.stage.onchain", "verdict.pack.stage.files", "verdict.pack.stage.unpack"];

pub fn pack_reached(says: &str, has_rows: bool, unpacked: bool) -> (usize, bool) {
    match says {
        _ if unpacked => (4, false),
        x if x == PACK_UNREADABLE && has_rows => (3, true),
        x if x == PACK_UNREADABLE || x == PACK_NOT_CANONICAL => (0, true),
        x if x == PACK_HASH_DIFFERS => (1, true),
        x if x == PACK_FILE_DIFFERS || x == PACK_NAME_MALFORMED => (2, true),
        _ => (0, false),
    }
}

pub fn pack_dir(data: &std::path::Path, addr: &str, case_id: &str, manifest: &str) -> Option<std::path::PathBuf> {
    galeed_store::places::papers_dir(data, addr).map(|p| p.join(DOSSIER_DIR).join(case_id).join(manifest))
}

pub const DOSSIER_DIR: &str = galeed_store::places::DOSSIER;
pub use galeed_store::places::BUNDLE_MANIFEST as MANIFEST_FILE;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pick {
    pub at: String,
    pub case_id: String,
    pub seat: u64,
    pub chain: u64,
}

impl Pick {
    pub fn of(seat: &crate::watch::Seat, item: Option<&crate::watch::Item>) -> Pick {
        let at = match item {
            Some(it) => seat.venue_at(it).to_ascii_lowercase(),
            None => seat.at.to_ascii_lowercase(),
        };
        Pick { at, case_id: seat.case_id.clone(), seat: seat.seat, chain: item.map_or(0, |it| it.chain_id) }
    }

    pub fn is_empty(&self) -> bool {
        self.case_id.is_empty()
    }

    pub fn key(&self) -> String {
        if self.chain == 0 {
            format!("{}{PICK_JOIN}{}{PICK_JOIN}{}", self.at, self.case_id, self.seat)
        } else {
            format!("{}{PICK_JOIN}{}{PICK_JOIN}{}{PICK_JOIN}{}", self.at, self.case_id, self.seat, self.chain)
        }
    }

    pub fn of_key(key: &str) -> Option<Pick> {
        let parts: Vec<&str> = key.split(PICK_JOIN).collect();
        match parts.as_slice() {
            [at, case_id, seat] => Some(Pick { at: (*at).to_string(), case_id: (*case_id).to_string(), seat: seat.parse().ok()?, chain: 0 }),
            [at, case_id, seat, chain] => Some(Pick { at: (*at).to_string(), case_id: (*case_id).to_string(), seat: seat.parse().ok()?, chain: chain.parse().ok()? }),
            _ => None,
        }
    }

    pub fn case_in(key: &str) -> &str {
        let parts: Vec<&str> = key.split(PICK_JOIN).collect();
        if parts.len() == 3 || parts.len() == 4 { parts[1] } else { key }
    }
}

pub fn submission_key(c: &Committed) -> String {
    format!("{}{PICK_JOIN}{}{PICK_JOIN}{}", c.at.to_ascii_lowercase(), c.case_id, c.manifest)
}

pub const PICK_JOIN: &str = "/";

pub fn pick_seat(seats: &[crate::watch::Seat], items: &[crate::watch::Item], pick: &Pick) -> Option<usize> {
    if pick.is_empty() {
        return None;
    }
    seats.iter().enumerate().position(|(i, x)| Pick::of(x, items.get(i)) == *pick)
}


pub fn unpacked(data: &std::path::Path, addr: &str, case_id: &str, manifest: &str) -> bool {
    pack_dir(data, addr, case_id, manifest).is_some_and(|d| galeed_store::local::is_file(&d.join(MANIFEST_FILE)))
}

pub fn take_pack(data: &std::path::Path, addr: &str, case_id: &str, onchain: &str, at: &std::path::Path, now: u64) -> Pack {
    let no = |says: &'static str| Pack { rows: Vec::new(), says, unpacked: false };
    let Ok(raw) = std::fs::read(at.join(MANIFEST_FILE)) else { return no(PACK_UNREADABLE) };
    let Ok(m) = galeed_evidence::check(&raw) else { return no(PACK_NOT_CANONICAL) };
    if committed_in(at, crate::dossier::Layout::Pack, &raw, &m, onchain).is_none() {
        return no(PACK_HASH_DIFFERS);
    }
    let rows = crate::dossier::files_produced(&m.files, at, crate::dossier::Layout::Pack);
    if m.files.iter().any(|f| crate::dossier::disk_path(f.name()).is_none()) {
        return Pack { rows, says: PACK_NAME_MALFORMED, unpacked: false };
    }
    if !crate::dossier::all_produced(&rows) {
        return Pack { rows, says: PACK_FILE_DIFFERS, unpacked: false };
    }
    let Some(dest) = pack_dir(data, addr, case_id, onchain) else { return Pack { rows, says: PACK_UNREADABLE, unpacked: false } };
    match copy_in(at, &dest, &m.files) {
        Ok(()) => match crate::dossier::landed(data, addr, case_id, onchain, None, now).and_then(|()| crate::dossier::record_source(data, addr, case_id, onchain, at)) {
            Ok(()) => Pack { rows, says: PACK_OK, unpacked: true },
            Err(_) => Pack { rows, says: PACK_UNREGISTERED, unpacked: true },
        },
        Err(_) => Pack { rows, says: PACK_UNREADABLE, unpacked: false },
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Committing {
    Itself,
    Evidence(galeed_evidence::Manifest),
}

pub fn pack_submission<'a>(at: &std::path::Path, subs: &'a [Committed]) -> Option<&'a Committed> {
    let raw = std::fs::read(at.join(MANIFEST_FILE)).ok()?;
    let m = galeed_evidence::check(&raw).ok()?;
    subs.iter().find(|c| committed_in(at, crate::dossier::Layout::Pack, &raw, &m, &c.manifest).is_some())
}

pub fn committed_in(at: &std::path::Path, layout: crate::dossier::Layout, raw: &[u8], pack: &galeed_evidence::Manifest, onchain: &str) -> Option<Committing> {
    if galeed::hexform::encode(&galeed::cryptox::sha256(raw)).eq_ignore_ascii_case(onchain) {
        return Some(Committing::Itself);
    }
    let f = pack.files.iter().find(|f| f.sha256().eq_ignore_ascii_case(onchain))?;
    let bytes = galeed_store::local::read(&at.join(layout.place(f.name())?)).ok()?;
    let digest = galeed_evidence::digest(&bytes).ok()?;
    galeed::hexform::encode(&digest).eq_ignore_ascii_case(onchain).then(|| galeed_evidence::check(&bytes).ok().map(Committing::Evidence))?
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Standing {
    pub produced: bool,
    pub verifier: Option<String>,
    pub note_hash: Option<String>,
    pub missing: Vec<String>,
}

pub fn standing(data: &std::path::Path, addr: &str, case_id: &str, manifest: &str) -> Standing {
    let Some(dir) = crate::dossier::unpacked_at(data, addr, case_id, manifest) else { return Standing::default() };
    let Some(raw) = galeed_store::local::read(&dir.join(MANIFEST_FILE)).ok() else { return Standing::default() };
    let Ok(pack) = galeed_evidence::check(&raw) else { return Standing::default() };
    match committed_in(&dir, crate::dossier::Layout::Dossier, &raw, &pack, manifest) {
        None => Standing::default(),
        Some(Committing::Itself) => {
            let rows = crate::dossier::files_produced(&pack.files, &dir, crate::dossier::Layout::Dossier);
            Standing { produced: crate::dossier::all_produced(&rows), missing: rows.into_iter().filter(|r| !r.produced).map(|r| r.name).collect(), ..Standing::default() }
        }
        Some(Committing::Evidence(ev)) => {
            let rows = crate::dossier::files_produced(&ev.files, &dir, crate::dossier::Layout::Dossier);
            let (verifier, note_hash) = report_in(data, addr, case_id, &dir, &pack, manifest).unzip();
            Standing { produced: crate::dossier::all_produced(&rows), verifier, note_hash, missing: rows.into_iter().filter(|r| !r.produced).map(|r| r.name).collect() }
        }
    }
}

fn report_in(data: &std::path::Path, addr: &str, case_id: &str, dir: &std::path::Path, pack: &galeed_evidence::Manifest, manifest: &str) -> Option<(String, String)> {
    pack.files.iter().find_map(|f| {
        let bytes = galeed_store::local::read(&dir.join(crate::dossier::dossier_name(f.name())?)).ok()?;
        let (v, _) = galeed_papers::doc::accept(galeed_papers::doc::Kind::Report, &bytes).ok()?;
        let said = v.get(galeed_cli::names::D_MANIFEST).and_then(galeed::json::Value::as_str)?;
        said.eq_ignore_ascii_case(manifest).then_some(())?;
        let note_hash = v.get(galeed_cli::names::D_NOTE_HASH).and_then(galeed::json::Value::as_str)?.to_ascii_lowercase();
        let note = crate::dossier::note_bytes(data, addr, &note_hash)?;
        let current = crate::dossier::current_kept(data, addr, case_id, manifest, &note_hash).and_then(|c| galeed_papers::current::Current::parse(&c)).unwrap_or(galeed_papers::current::Current::Unresolved);
        (galeed_papers::pair::pair(&note, &bytes, &current) == galeed_papers::pair::Verdict::Paired).then_some(())?;
        Some((v.get(galeed_cli::names::D_VERIFIER).and_then(galeed::json::Value::as_str)?.to_ascii_lowercase(), note_hash))
    })
}

fn pack_reports(at: &std::path::Path) -> Vec<(galeed::json::Value, String)> {
    let Some(m) = std::fs::read(at.join(MANIFEST_FILE)).ok().and_then(|raw| galeed_evidence::check(&raw).ok()) else { return Vec::new() };
    m.files
        .iter()
        .filter_map(|f| {
            let bytes = galeed_store::local::read(&at.join(crate::dossier::disk_path(f.name())?)).ok()?;
            let (v, _) = galeed_papers::doc::accept(galeed_papers::doc::Kind::Report, &bytes).ok()?;
            let note_hash = v.get(galeed_cli::names::D_NOTE_HASH).and_then(galeed::json::Value::as_str)?.to_ascii_lowercase();
            Some((v, note_hash))
        })
        .collect()
}

pub fn pack_notes(at: &std::path::Path) -> Vec<String> {
    let mut notes: Vec<String> = pack_reports(at).into_iter().map(|(_, n)| n).collect();
    notes.sort();
    notes.dedup();
    notes
}

pub fn pack_current(data: &std::path::Path, addr: &str, line: &crate::publish::Line, chain: u64, at: &std::path::Path) -> Vec<(String, String)> {
    let notes = pack_notes(at);
    if notes.is_empty() {
        return Vec::new();
    }
    let Ok((net, eps)) = line.open(chain) else { return Vec::new() };
    notes
        .into_iter()
        .filter_map(|note_hash| {
            let (note, _) = galeed_papers::doc::accept(galeed_papers::doc::Kind::Note, &crate::dossier::note_bytes(data, addr, &note_hash)?).ok()?;
            let verifier = note.get(galeed_cli::names::D_VERIFIER).and_then(galeed::json::Value::as_str)?.to_ascii_lowercase();
            galeed_cli::v4::current_of(&net, &eps, chain, &verifier).ok().map(|c| (note_hash, c))
        })
        .collect()
}


pub fn backfill(data: &std::path::Path, addr: &str, c: &mut Committed) {
    let st = standing(data, addr, &c.case_id, &c.manifest);
    c.produced = st.produced;
    c.verifier = st.verifier;
    c.note_hash = st.note_hash;
}

pub const SEALED_NOT_UNPACKED: &str = "sealed.not-unpacked";
pub const SEALED_NONE: &str = "sealed.none";
pub const SEALED_NOT_FOUND: &str = "sealed.not-found";
pub const SEALED_UNDECRYPTABLE: &str = "sealed.undecryptable";
pub const SEALED_DIFFERS: &str = "sealed.differs";
pub const SEALED_UNDELIVERED: &str = "sealed.undelivered";
pub const SEALED_UNWRITTEN: &str = "sealed.unwritten";
pub const SEALED_RECORD: &str = "delivery.json";

pub fn open_sealed(data: &std::path::Path, addr: &str, case_id: &str, manifest: &str, ids: &[galeed::cryptox::AgeIdentity], from: Option<&std::path::Path>) -> Result<Vec<(String, Result<(), &'static str>)>, &'static str> {
    let dir = match crate::dossier::unpacked_at(data, addr, case_id, manifest) {
        Some(d) => d,
        None => unseal_manifest(data, addr, case_id, manifest, ids, from)?,
    };
    let raw = galeed_store::local::read(&dir.join(MANIFEST_FILE)).map_err(|_| SEALED_NOT_UNPACKED)?;
    let pack = galeed_evidence::check(&raw).map_err(|_| SEALED_NOT_UNPACKED)?;
    let files = committed_items(&dir, &raw, &pack, manifest).ok_or(SEALED_NONE)?;
    let rows: Vec<(String, Result<(), &'static str>)> = files.iter().map(|item| (item.name().to_string(), open_one(item, &dir, ids, from))).collect();
    let record = galeed::json::Value::Arr(
        rows.iter()
            .map(|(n, r)| galeed::json::Value::Obj(vec![("name".to_string(), galeed::json::Value::Str(n.clone())), ("why".to_string(), r.err().map_or(galeed::json::Value::Null, |w| galeed::json::Value::Str(w.to_string())))]))
            .collect(),
    );
    let _ = galeed::json::canonical(&record).map(|b| galeed_store::local::write(&dir.join(SEALED_RECORD), &b));
    if rows.iter().all(|(_, r)| r.is_ok()) {
        crate::dossier::landed(data, addr, case_id, manifest, None, crate::deskcore::now()).map_err(|_| SEALED_UNWRITTEN)?;
    }
    galeed::marks::mark(galeed::marks::Feature::J8);
    Ok(rows)
}

fn committed_items(dir: &std::path::Path, raw: &[u8], pack: &galeed_evidence::Manifest, manifest: &str) -> Option<Vec<galeed_evidence::FileItem>> {
    match committed_in(dir, crate::dossier::Layout::Dossier, raw, pack, manifest)? {
        Committing::Itself => Some(pack.files.clone()),
        Committing::Evidence(ev) => Some(ev.files),
    }
}

pub fn committed_files(data: &std::path::Path, addr: &str, case_id: &str, manifest: &str) -> Vec<crate::dossier::FileCheck> {
    let Some(dir) = crate::dossier::unpacked_at(data, addr, case_id, manifest) else { return Vec::new() };
    let Ok(raw) = galeed_store::local::read(&dir.join(MANIFEST_FILE)) else { return Vec::new() };
    let Ok(pack) = galeed_evidence::check(&raw) else { return Vec::new() };
    committed_items(&dir, &raw, &pack, manifest).map(|files| crate::dossier::files_produced(&files, &dir, crate::dossier::Layout::Dossier)).unwrap_or_default()
}

pub const SEALED_DIR: &str = "sealed";

pub fn only_sealed(pack: &std::path::Path) -> Option<std::path::PathBuf> {
    sealed_place(pack).filter(|_| !galeed_store::local::is_file(&pack.join(MANIFEST_FILE)))
}

pub fn sealed_place(pack: &std::path::Path) -> Option<std::path::PathBuf> {
    let holds = |dir: &std::path::Path| {
        std::fs::read_dir(dir).ok().is_some_and(|rd| rd.flatten().any(|e| e.file_name().to_string_lossy().ends_with(crate::reports::CIPHER_SUFFIX) || e.file_name() == std::ffi::OsStr::new(SEALED_RECORD)))
    };
    let inner = pack.join(SEALED_DIR);
    if holds(&inner) {
        return Some(inner);
    }
    holds(pack).then(|| pack.to_path_buf())
}

pub const SEALED_MANIFEST: &str = MANIFEST_FILE;

fn unseal_manifest(data: &std::path::Path, addr: &str, case_id: &str, manifest: &str, ids: &[galeed::cryptox::AgeIdentity], from: Option<&std::path::Path>) -> Result<std::path::PathBuf, &'static str> {
    let dir = pack_dir(data, addr, case_id, manifest).ok_or(SEALED_NOT_UNPACKED)?;
    let sealed_name = format!("{SEALED_MANIFEST}{}", crate::reports::CIPHER_SUFFIX);
    let at = match from {
        Some(f) if galeed_store::local::is_dir(f) => f.join(&sealed_name),
        Some(f) if f.file_name().is_some_and(|n| n == std::ffi::OsStr::new(&sealed_name)) => f.to_path_buf(),
        _ => return Err(SEALED_NOT_UNPACKED),
    };
    let ct = std::fs::read(&at).map_err(|_| SEALED_NOT_UNPACKED)?;
    let opened: Vec<Vec<u8>> = ids.iter().filter_map(|id| galeed_evidence::decrypt(id, &ct)).collect();
    if opened.is_empty() {
        return Err(SEALED_UNDECRYPTABLE);
    }
    let is_committed = |b: &&Vec<u8>| galeed_evidence::check(b).is_ok() && galeed::hexform::encode(&galeed::cryptox::sha256(b)).eq_ignore_ascii_case(manifest);
    let raw = opened.iter().find(is_committed).ok_or(SEALED_DIFFERS)?;
    galeed_store::local::create_dir_all(&dir).map_err(|_| SEALED_UNWRITTEN)?;
    galeed_store::local::write(&dir.join(MANIFEST_FILE), raw).map_err(|_| SEALED_UNWRITTEN)?;
    Ok(dir)
}

fn open_one(item: &galeed_evidence::FileItem, dir: &std::path::Path, ids: &[galeed::cryptox::AgeIdentity], from: Option<&std::path::Path>) -> Result<(), &'static str> {
    let to = crate::dossier::dossier_name(item.name()).ok_or(SEALED_NOT_FOUND)?;
    let matches = |b: &[u8]| b.len() as u64 == item.bytes() && galeed::hexform::encode(&galeed::cryptox::sha256(b)).eq_ignore_ascii_case(item.sha256());
    if galeed_store::local::read(&dir.join(&to)).ok().is_some_and(|b| matches(&b)) {
        return Ok(());
    }
    let sealed_name = format!("{}{}", item.name(), crate::reports::CIPHER_SUFFIX);
    let file_name = std::path::Path::new(&sealed_name).file_name().map(std::ffi::OsStr::to_os_string);
    let mut places: Vec<std::path::PathBuf> = Vec::new();
    match from {
        Some(f) if galeed_store::local::is_dir(f) => {
            places.extend(crate::dossier::disk_path(&sealed_name).map(|rel| f.join(rel)));
            places.extend(file_name.as_ref().map(|n| f.join(n)));
        }
        Some(f) if f.file_name().map(std::ffi::OsStr::to_os_string) == file_name => places.push(f.to_path_buf()),
        _ => {}
    }
    let mut found: Vec<Vec<u8>> = places.iter().filter_map(|p| std::fs::read(p).ok()).collect();
    found.extend(crate::dossier::dossier_name(&sealed_name).and_then(|n| galeed_store::local::read(&dir.join(n)).ok()));
    if found.is_empty() {
        return Err(SEALED_NOT_FOUND);
    }
    let opened: Vec<Vec<u8>> = found.iter().flat_map(|ct| ids.iter().filter_map(move |id| galeed_evidence::decrypt(id, ct))).collect();
    let landed = opened.iter().find(|p| matches(p));
    match landed {
        Some(p) => galeed_store::local::write(&dir.join(&to), p).map_err(|_| SEALED_UNWRITTEN),
        None if opened.is_empty() => Err(SEALED_UNDECRYPTABLE),
        None => Err(SEALED_DIFFERS),
    }
}

#[cfg(test)]
mod sealed_tests {
    use super::*;

    #[test]
    fn each_sealed_file_lands_only_as_its_listed_bytes() {
        let d = std::env::temp_dir().join(format!("gl-sealed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (dossier, inbox) = (d.join("dossier"), d.join("in"));
        std::fs::create_dir_all(&dossier).unwrap();
        std::fs::create_dir_all(&inbox).unwrap();
        let (me, old, other) = (galeed::cryptox::AgeIdentity::generate(), galeed::cryptox::AgeIdentity::generate(), galeed::cryptox::AgeIdentity::generate());
        let a = galeed_evidence::FileItem::listed("photo-a.jpg", b"aaaa", "image/jpeg").unwrap();
        let b = galeed_evidence::FileItem::listed("photo-b.jpg", b"bbbb", "image/jpeg").unwrap();
        let seal = |id: &galeed::cryptox::AgeIdentity, name: &str, bytes: &[u8]| std::fs::write(inbox.join(format!("{name}{}", crate::reports::CIPHER_SUFFIX)), galeed::cryptox::age_encrypt(&id.recipient(), bytes).unwrap()).unwrap();
        seal(&other, "photo-a.jpg", b"aaaa");
        assert_eq!(open_one(&a, &dossier, std::slice::from_ref(&me), Some(&inbox)), Err(SEALED_UNDECRYPTABLE));
        seal(&me, "photo-a.jpg", b"aaab");
        assert_eq!(open_one(&a, &dossier, std::slice::from_ref(&me), Some(&inbox)), Err(SEALED_DIFFERS));
        assert_eq!(open_one(&b, &dossier, std::slice::from_ref(&me), Some(&inbox)), Err(SEALED_NOT_FOUND));
        seal(&me, "photo-a.jpg", b"aaaa");
        let one = inbox.join(format!("photo-a.jpg{}", crate::reports::CIPHER_SUFFIX));
        assert_eq!(open_one(&b, &dossier, std::slice::from_ref(&me), Some(&one)), Err(SEALED_NOT_FOUND), "a file chosen for a counts nothing for b");
        assert_eq!(open_one(&a, &dossier, std::slice::from_ref(&me), Some(&one)), Ok(()));
        assert_eq!(std::fs::read(dossier.join(crate::dossier::dossier_name("photo-a.jpg").unwrap())).unwrap(), b"aaaa");
        seal(&old, "photo-b.jpg", b"bbbb");
        assert_eq!(open_one(&b, &dossier, std::slice::from_ref(&me), Some(&inbox)), Err(SEALED_UNDECRYPTABLE));
        assert_eq!(open_one(&b, &dossier, &[me, old], Some(&inbox)), Ok(()), "an old key's identity held here opens it");
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackSigner {
    Unpacked,
    NoReport,
    Signed(String),
    Refused(String),
}

pub const SIGNER_UNREADABLE: &str = "unreadable";
pub const SIGNER_NO_REPORT: &str = "no-report";

pub fn pack_signer(data: &std::path::Path, addr: &str, case_id: &str, manifest: &str, must_report: bool) -> PackSigner {
    let Some(dir) = crate::dossier::unpacked_at(data, addr, case_id, manifest) else { return PackSigner::Unpacked };
    let Some(m) = galeed_store::local::read(&dir.join(MANIFEST_FILE)).ok().and_then(|raw| galeed_evidence::check(&raw).ok()) else { return PackSigner::Unpacked };
    let mut signed: Option<String> = None;
    for f in &m.files {
        let Some(Ok(bytes)) = crate::dossier::dossier_name(f.name()).map(|rel| galeed_store::local::read(&dir.join(rel))) else {
            return PackSigner::Refused(format!("{SIGNER_UNREADABLE}:{}", f.name()));
        };
        let is_report = galeed::json::read_open(&bytes).is_some_and(|v| v.get(crate::panel::key::KIND).and_then(galeed::json::Value::as_str) == Some(galeed_papers::literals::REPORT));
        if !is_report {
            continue;
        }
        match report_signer(&bytes) {
            Ok(v) => signed = v,
            Err(r) => return PackSigner::Refused(r),
        }
    }
    let signed = signed.and_then(|_| report_in(data, addr, case_id, &dir, &m, manifest).map(|(v, _)| v));
    match signed {
        Some(v) => PackSigner::Signed(v),
        None if must_report => PackSigner::Refused(SIGNER_NO_REPORT.to_string()),
        None => PackSigner::NoReport,
    }
}

fn report_signer(bytes: &[u8]) -> Result<Option<String>, String> {
    match galeed_papers::doc::accept(galeed_papers::doc::Kind::Report, bytes) {
        Ok((v, _)) => Ok(v.get(crate::panel::key::VERIFIER).and_then(galeed::json::Value::as_str).map(str::to_string)),
        Err(r) => Err(r.token.name().to_string()),
    }
}


pub fn signers_verified(rows: &[PackSigner]) -> bool {
    rows.iter().all(|r| matches!(r, PackSigner::NoReport | PackSigner::Signed(_)))
}

pub fn cites_report(c: &Cite) -> bool {
    c.class == CLASSES[0]
}

pub fn cited_signers(data: &std::path::Path, addr: &str, case_id: &str, md: &str) -> bool {
    let mut seen: Vec<(String, bool)> = Vec::new();
    for c in cites_in(md) {
        let m = c.manifest.to_ascii_lowercase();
        let report = cites_report(&c) || (c.class.is_empty() && standing(data, addr, case_id, &m).verifier.is_some());
        match seen.iter_mut().find(|(x, _)| *x == m) {
            Some((_, r)) => *r |= report,
            None => seen.push((m, report)),
        }
    }
    let rows: Vec<PackSigner> = seen.iter().map(|(m, r)| pack_signer(data, addr, case_id, m, *r)).collect();
    signers_verified(&rows)
}


fn copy_in(at: &std::path::Path, dest: &std::path::Path, files: &[galeed_evidence::FileItem]) -> std::io::Result<()> {
    galeed_store::local::create_dir_all(dest)?;
    match galeed_store::local::remove_file(&dest.join(MANIFEST_FILE)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    for f in files {
        let bad = || std::io::Error::new(std::io::ErrorKind::InvalidInput, galeed_store::places::R_PACKAGE_PATH);
        let (from, to) = (crate::dossier::disk_path(f.name()).ok_or_else(bad)?, crate::dossier::dossier_name(f.name()).ok_or_else(bad)?);
        galeed_store::local::write(&dest.join(&to), &std::fs::read(at.join(&from))?)?;
    }
    galeed_store::local::write(&dest.join(MANIFEST_FILE), &std::fs::read(at.join(MANIFEST_FILE))?)?;
    Ok(())
}

pub fn cite_of(c: &Committed, short_addr: &str) -> Cite {
    Cite {
        class: if c.verifier.is_some() { CLASSES[0].to_string() } else { CLASSES[1].to_string() },
        by: c.by.clone(),
        short_addr: short_addr.to_string(),
        block: c.block,
        manifest: c.manifest.clone(),
    }
}

pub fn draft_path(data: &std::path::Path, addr: &str, case_id: &str, seat: Option<u64>) -> Option<std::path::PathBuf> {
    let id = case_id.to_ascii_lowercase();
    let word = id.len() == 66 && id.starts_with("0x") && id[2..].bytes().all(|b| b.is_ascii_hexdigit());
    word.then(|| galeed_store::places::papers_dir(data, addr).map(|p| p.join(DRAFTS_DIR).join(match seat {
        Some(n) => format!("{id}-{n}.{DRAFT_EXT}"),
        None => format!("{id}.{DRAFT_EXT}"),
    })))?
}

pub fn drafted_seats(data: &std::path::Path, addr: &str, case_id: &str) -> Vec<u64> {
    let Some(whole) = draft_path(data, addr, case_id, None) else { return Vec::new() };
    let id = format!("{}-", case_id.to_ascii_lowercase());
    let of = |e: std::io::Result<std::fs::DirEntry>| e.ok()?.file_name().to_str()?.strip_prefix(&id)?.strip_suffix(&format!(".{DRAFT_EXT}"))?.parse::<u64>().ok();
    let mut seats: Vec<u64> = whole.parent().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().filter_map(of).collect();
    seats.sort_unstable();
    seats
}

pub const DRAFTS_DIR: &str = galeed_store::places::fixed::VERDICT_DRAFTS;
const DRAFT_EXT: &str = "md";

pub fn save_draft(data: &std::path::Path, addr: &str, case_id: &str, seat: Option<u64>, md: &str) -> Result<Option<std::path::PathBuf>, String> {
    let path = draft_path(data, addr, case_id, seat).ok_or_else(|| crate::lang::with_detail(R_DRAFT_CASE, case_id))?;
    let beside = || {
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        (1u32..).map(|n| path.with_file_name(format!("{stem}.unread-{n}.{DRAFT_EXT}"))).find(|at| !at.exists()).unwrap_or_default()
    };
    let aside = match galeed_store::local::read(&path) {
        Ok(b) if std::str::from_utf8(&b).is_ok() => None,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Ok(b) => {
            let at = beside();
            galeed_store::local::write(&at, &b).map_err(|e| crate::lang::with_detail(R_DRAFT_UNREADABLE, e))?;
            Some(at)
        }
        Err(e) if galeed_store::local::unread_of(&e).is_some() => {
            let at = beside();
            std::fs::rename(&path, &at).map_err(|e| crate::lang::with_detail(R_DRAFT_UNREADABLE, e))?;
            Some(at)
        }
        Err(e) => return Err(crate::lang::with_detail(R_DRAFT_UNREADABLE, e)),
    };
    if let Some(dir) = path.parent() {
        galeed_store::local::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    galeed_store::local::write(&path, md.as_bytes()).map_err(|e| e.to_string())?;
    Ok(aside)
}

pub fn read_draft(data: &std::path::Path, addr: &str, case_id: &str, seat: Option<u64>) -> Result<String, String> {
    let Some(path) = draft_path(data, addr, case_id, seat) else { return Err(crate::lang::with_detail(R_DRAFT_CASE, case_id)) };
    match galeed_store::local::read(&path) {
        Ok(b) => String::from_utf8(b).map_err(|_| crate::lang::with_detail(R_DRAFT_UNREADABLE, "utf-8")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && seat.is_some() => read_draft(data, addr, case_id, None),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(crate::lang::with_detail(R_DRAFT_UNREADABLE, e)),
    }
}

pub const R_DRAFT_CASE: &str = "verdict.draft-case";

pub const R_DRAFT_UNREADABLE: &str = "verdict.draft-unreadable";

pub fn import_text(at: &std::path::Path) -> Result<String, String> {
    std::fs::read_to_string(at).map_err(|e| e.to_string())
}

pub fn parse_face(md: &str, committed: &[Committed]) -> Value {
    let cites = cites_in(md);
    Value::Obj(vec![
        ("citations".to_string(), Value::Arr(cites.iter().map(Cite::value).collect())),
        ("evidence".to_string(), Value::Arr(evidence_of(&cites, committed))),
    ])
}

pub fn render_face(input: &Value) -> Value {
    let list = match input.get("citations") {
        Some(Value::Arr(a)) => a.clone(),
        _ => Vec::new(),
    };
    Value::Obj(vec![(
        "sources".to_string(),
        Value::Arr(list.iter().filter_map(Cite::of_value).map(|c| Value::Str(c.render())).collect()),
    )])
}

pub fn read_stdin() -> Result<String, String> {
    use std::io::Read;
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).map_err(|e| e.to_string())?;
    Ok(s)
}

pub fn line(v: &Value) -> String {
    json::canonical_text(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ruling_never_sent_says_so_with_its_reason_and_one_that_was_sent_is_not_called_unsent() {
        use galeed_cli::names as n;
        let said = |why: &str| crate::deskcore::refusal_details(&crate::actions::Refusal::named(unsent_said(&classify("Disputed", why, false)))) + &crate::deskcore::refusal_sentence(&crate::actions::Refusal::named(unsent_said(&classify("Disputed", why, false))));
        let own = |why: &str| crate::deskcore::refusal_sentence(&crate::actions::Refusal::named(why.to_string()));
        let unread = said(crate::publish::CHAIN_UNREAD);
        assert!(unread.contains(crate::lang::t(crate::lang::Key::VerdictRefusedNotLanded)) && unread.contains(&own(crate::publish::CHAIN_UNREAD)), "victim: a judge whose node did not answer, told the ruling went through the registry when nothing was sent: {unread}");
        assert!(!unread.contains("登记簿") && !unread.contains("registry"), "{unread}");
        for sent in [n::R_RECEIPT, n::R_REFUSED_TX, n::R_TX_VOID, n::R_QUEUE] {
            let got = said(&crate::lang::with_detail(sent, format!("0x{}", "ab".repeat(32))));
            assert!(!got.contains(crate::lang::t(crate::lang::Key::VerdictRefusedNotLanded)) && got.contains(&own(sent)), "victim: a judge who signs again a ruling already on its way: {sent}: {got}");
        }
        assert_eq!(unsent_said(&classify(galeed_venue::seat::STATES[2], "x", false)), SAYS_FINAL);
    }

    #[test]
    fn extra_fits_the_venues_type_or_is_refused_by_name() {
        assert_eq!(extra_fits("", b""), Ok(()));
        assert_eq!(extra_fits("", b"x"), Err(EXTRA_UNWANTED), "ERAVON: extraType 空,任何字节都拒");
        assert_eq!(extra_fits("(uint16 bps)", &[0u8; 32]), Ok(()));
        assert_eq!(extra_fits("(uint16 bps)", b""), Err(EXTRA_SHAPE), "有类型而空即错形");
        assert_eq!(extra_fits("(uint16 bps)", &[0u8; 31]), Err(EXTRA_SHAPE));
        assert_eq!(extra_fits("(uint16 bps,bytes32 digest,bool yes)", &[0u8; 96]), Ok(()));
        assert_eq!(extra_fits("(uint256[2] split,(bool a,address b) c)", &[0u8; 128]), Ok(()));
        assert_eq!(extra_fits("(bytes blob)", &[0u8; 64]), Err(EXTRA_SHAPE), "动态成员无静态编码");
        assert_eq!(extra_fits("(uint7 x)", &[0u8; 32]), Err(EXTRA_SHAPE), "读不懂的类型");
        let word = |i: usize, b: u8| {
            let mut w = [0u8; 32];
            w[i] = b;
            w
        };
        assert_eq!(extra_fits("(uint16 bps)", &word(30, 0xff)), Ok(()), "uint16 的最大值");
        assert_eq!(extra_fits("(uint16 bps)", &word(29, 1)), Err(EXTRA_SHAPE), "uint16 高位非零");
        assert_eq!(extra_fits("(bool yes)", &word(31, 1)), Ok(()));
        assert_eq!(extra_fits("(bool yes)", &word(31, 2)), Err(EXTRA_SHAPE), "bool 只收 0 与 1");
        assert_eq!(extra_fits("(address to)", &word(12, 0xff)), Ok(()));
        assert_eq!(extra_fits("(address to)", &word(11, 1)), Err(EXTRA_SHAPE), "address 高十二字节非零");
        assert_eq!(extra_fits("(int8 d)", &[0xff; 32]), Ok(()), "int8 的 −1 照符号扩展");
        assert_eq!(extra_fits("(int8 d)", &word(30, 0x80)), Err(EXTRA_SHAPE), "int8 高位不是符号扩展");
        assert_eq!(extra_fits("(bytes4 tag)", &word(4, 1)), Err(EXTRA_SHAPE), "bytes4 第四字节之后须为零");
        let mut two = [0u8; 64];
        two[63] = 2;
        assert_eq!(extra_fits("(uint16 bps,bool yes)", &two), Err(EXTRA_SHAPE), "第二个值不合也拒");
    }

    #[test]
    fn the_pack_stages_follow_where_take_pack_stopped() {
        assert_eq!(pack_reached(PACK_NOT_CANONICAL, false, false), (0, true));
        assert_eq!(pack_reached(PACK_NAME_MALFORMED, true, false), (2, true), "名不合形停在逐文件那一关");
        assert_eq!(pack_reached(PACK_UNREADABLE, false, false), (0, true), "清单读不成:第一段败");
        assert_eq!(pack_reached(PACK_HASH_DIFFERS, false, false), (1, true));
        assert_eq!(pack_reached(PACK_FILE_DIFFERS, true, false), (2, true));
        assert_eq!(pack_reached(PACK_UNREADABLE, true, false), (3, true), "逐文件都对而落不进案卷目录:第四段败");
        assert_eq!(pack_reached(PACK_OK, true, true), (4, false));
    }

    #[test]
    fn the_signing_book_keeps_one_row_per_entry_and_answers_its_moment() {
        let d = std::env::temp_dir().join(format!("gst-vbook-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let addr = "0x1111111111111111111111111111111111111111";
        std::fs::create_dir_all(d.join("identities").join(addr).join("papers")).unwrap();
        assert!(signed_at(&d, addr, "0xentry").is_none(), "没记过即空,不猜");
        record_signed(&d, addr, "0xcase", "0xentry", 1_790_000_000).unwrap();
        record_signed(&d, addr, "0xcase", "0xentry", 1_790_000_999).unwrap();
        assert_eq!(signed_at(&d, addr, "0xentry"), Some(1_790_000_000), "同一条目只记一次");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_pack_with_a_deep_kit_lies_in_the_case_file_one_level_deep_and_reads_back_whole() {
        let d = std::env::temp_dir().join(format!("gst-vflat-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (src, dest) = (d.join("src"), d.join("papers").join(DOSSIER_DIR).join("0xc").join("0xm"));
        let prefix = crate::dossier::kit_prefix().expect("the kit prefix is in the registry");
        let names = [format!("{prefix}case-42/deep/a/b.zip"), format!("{prefix}MANIFEST.json"), "photo.jpg".to_string(), "50%/x.txt".to_string(), format!("{prefix}{}/x.bin", ["on-site-photographs-2026-10"; 12].join("/"))];
        let mut items = Vec::new();
        for (i, n) in names.iter().enumerate() {
            let bytes = format!("bytes-{i}").into_bytes();
            std::fs::create_dir_all(src.join(n).parent().unwrap()).unwrap();
            std::fs::write(src.join(n), &bytes).unwrap();
            items.push(galeed_evidence::FileItem::listed(n, &bytes, "application/octet-stream").unwrap());
        }
        std::fs::write(src.join(MANIFEST_FILE), b"pack-manifest").unwrap();
        copy_in(&src, &dest, &items).unwrap();
        let listed: Vec<_> = std::fs::read_dir(&dest).unwrap().flatten().collect();
        assert_eq!(listed.len(), names.len() + 1, "every file and the manifest, nothing else");
        assert!(listed.iter().all(|e| e.file_type().unwrap().is_file()), "no folder under the pack's folder");
        assert!(crate::dossier::all_produced(&crate::dossier::files_produced(&items, &dest, crate::dossier::Layout::Dossier)), "each file reads back the pack's bytes");
        assert_ne!(crate::dossier::dossier_name("a%2Fb"), crate::dossier::dossier_name("a/b"), "the escape is one to one");
        let _ = std::fs::remove_dir_all(&d);
    }

    const ENTRY: &str = "0xe1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1";
    const CASE: &str = "0xcacacacacacacacacacacacacacacacacacacacacacacacacacacacacacacaca";

    fn cite(class: &str, seed: u8, block: u64) -> Cite {
        Cite {
            class: class.to_string(),
            by: "验证人甲".to_string(),
            short_addr: "0x1f2e…9a".to_string(),
            block,
            manifest: format!("0x{}", std::iter::repeat(format!("{seed:02x}")).take(32).collect::<String>()),
        }
    }

    #[test]
    fn a_citation_round_trips_and_each_malformed_shape_is_not_one() {
        let c = cite(CLASSES[0], 0x11, 8_100_200);
        let src = c.render();
        assert_eq!(cites_in(&src), vec![c.clone()], "源码态认回同一条");
        let bad = [
            src.replace(&c.manifest[2..], &c.manifest[3..]),
            src.replace(&c.manifest[2..], &format!("{}1", &c.manifest[2..])),
            src.replace("0x", "0X"),
            src.replace(&c.manifest[2..4], "1g"),
            src.replace(CLASSES[0], "鉴定意见"),
            src.replace(&format!("{LABEL_SEP}{BLOCK_MARK}{}", c.block), ""),
            format!("[{}{LABEL_SEP}{BLOCK_MARK}{}]({SCHEME}{})", CLASSES[0], c.block, &c.manifest[2..]),
            src.replace(&format!("{BLOCK_MARK}{}", c.block), &format!("{BLOCK_MARK}+{}", c.block)),
            src.replace(&format!("{BLOCK_MARK}{}", c.block), &format!("{BLOCK_MARK}0{}", c.block)),
        ];
        for (i, s) in bad.iter().enumerate() {
            assert!(cites_in(s).is_empty(), "坏形第 {} 条不该认作引用:{s}", i + 1);
        }
    }

    #[test]
    fn one_pack_cited_twice_is_two_in_the_text_and_one_in_the_array() {
        let c = cite(CLASSES[1], 0x22, 7);
        let md = format!("首见 {};再见 {}。", c.render(), c.render());
        let cites = cites_in(&md);
        assert_eq!(cites.len(), 2);
        assert_eq!(cited_manifests(&cites).len(), 1);
        let committed = vec![Committed { chain: 0, case_id: String::new(), at: String::new(), manifest: c.manifest.clone(), by: "买方".into(), block: 7, log_index: 0, verifier: None, note_hash: None, produced: true }];
        assert_eq!(evidence_of(&cites, &committed).len(), 1, "数组只一员");
    }

    #[test]
    fn the_two_evidence_shapes_carry_exactly_what_contract_twelve_says() {
        let report = cite(CLASSES[0], 0x11, 5);
        let venue = cite(CLASSES[1], 0x22, 6);
        let committed = vec![
            Committed { chain: 0, case_id: String::new(), at: String::new(), manifest: report.manifest.clone(), by: "验证人甲".into(), block: 5, log_index: 0, verifier: Some("验证人甲".into()), note_hash: Some("0xnote".into()), produced: true },
            Committed { chain: 0, case_id: String::new(), at: String::new(), manifest: venue.manifest.clone(), by: "买方".into(), block: 6, log_index: 0, verifier: None, note_hash: None, produced: true },
        ];
        let got = evidence_of(&[report, venue], &committed);
        let keys = |v: &Value| match v {
            Value::Obj(m) => m.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>(),
            _ => vec![],
        };
        assert_eq!(keys(&got[0]), vec![body::COMMITTED_BY, body::COMMITTED_REF, body::MANIFEST, body::NOTE_HASH, body::PRODUCED, body::VERIFIER]);
        assert_eq!(keys(&got[1]), vec![body::COMMITTED_BY, body::COMMITTED_REF, body::MANIFEST, body::PRODUCED]);
    }

    #[test]
    fn a_rung_outside_what_the_venue_can_take_is_never_signed_out() {
        let r = Rungs { rungs: 5, min: 1, max: 3 };
        assert!(rung_ok(r, 1) && rung_ok(r, 3));
        assert!(!rung_ok(r, 0) && !rung_ok(r, 4), "范围外不收");
        let none = Rungs { rungs: 0, min: 0, max: 0 };
        assert!(rung_ok(none, 0) && !rung_ok(none, 1));
    }

    #[test]
    fn the_checkout_list_names_what_is_missing() {
        let c = cite(CLASSES[0], 0x11, 5);
        let committed = vec![Committed { chain: 0, case_id: String::new(), at: String::new(), manifest: c.manifest.clone(), by: "验证人甲".into(), block: 5, log_index: 0, verifier: Some("验证人甲".into()), note_hash: Some("0xn".into()), produced: true }];
        let good = format!("本案交付一节,见 {}。\n\n| 项 | 结果 |\n|---|---|\n| 交付 | 成立 |\n", c.render());
        let stored = vec![c.manifest.clone()];
        let d = Draft {
            verdict_md: &good,
            committed: &committed,
            stored: &stored,
            rungs: Rungs { rungs: 3, min: 0, max: 2 },
            rung: 1,
            amanah: ENTRY,
            signers_checked: true,
            subject_id: CASE,
            subject_seat: 0,
            case_id: CASE,
            seat: 0,
            chain_id: 31337,
            contract: "0x1111111111111111111111111111111111111111",
            code_hash: "0x2222222222222222222222222222222222222222222222222222222222222222",
            governed: true,
        };
        assert!(checkout(&d).ok() && checkout(&d).warnings.is_empty(), "九项全过:{:?}", checkout(&d).missing);
        let ungoverned = checkout(&Draft { governed: false, ..d });
        assert_eq!((ungoverned.ok(), ungoverned.warnings.clone()), (true, vec![CHECKS[8]]), "victim: a judge signing out on terms never received; told, not stopped");
        let no_table = format!("本案交付一节,见 {}。\n", c.render());
        let warned = checkout(&Draft { verdict_md: &no_table, ..d });
        assert_eq!((warned.ok(), warned.warnings.clone()), (true, vec![CHECKS[6]]));
        let bare = format!("{}\n\n| 项 | 结果 |\n|---|---|\n| 交付 | 成立 |\n", c.render());
        let warned = checkout(&Draft { verdict_md: &bare, ..d });
        assert_eq!((warned.ok(), warned.warnings.clone()), (true, vec![CHECKS[7]]));
        let got = checkout(&Draft { verdict_md: &good, stored: &[], ..d });
        assert_eq!(got.missing, vec![CHECKS[1]]);
        assert!(!got.ok());
        assert_eq!(checkout(&Draft { verdict_md: &good, subject_seat: 1, ..d }).missing, vec![CHECKS[5]]);
    }

    #[test]
    fn the_body_writes_the_rung_as_an_object_and_omits_an_empty_extra() {
        let c = cite(CLASSES[0], 0x11, 5);
        let committed = vec![Committed { chain: 0, case_id: String::new(), at: String::new(), manifest: c.manifest.clone(), by: "验证人甲".into(), block: 5, log_index: 0, verifier: None, note_hash: None, produced: true }];
        let md = format!("见 {}。", c.render());
        let d = Draft { verdict_md: &md, committed: &committed, stored: &[], rungs: Rungs { rungs: 3, min: 0, max: 2 }, rung: 2, amanah: ENTRY, signers_checked: true, subject_id: CASE, subject_seat: 0, case_id: CASE, seat: 0,
            chain_id: 31337, contract: "0x1111111111111111111111111111111111111111", code_hash: "0x2222222222222222222222222222222222222222222222222222222222222222", governed: true };
        let body = verdict_body(&d, &cites_in(&md), None, Some("0xdossier"));
        let decision = body.get(body::DECISION).expect("decision 是一个对象");
        assert_eq!(decision.get(body::RUNG), Some(&Value::Int(2)));
        assert!(decision.get(body::EXTRA_HASH).is_none(), "extra 空即省略那一成员");
        assert_eq!(body.get(crate::dossier::BODY_DOSSIER).and_then(Value::as_str), Some("0xdossier"));
        let with = verdict_body(&d, &cites_in(&md), Some(b"extra-bytes"), None);
        assert!(with.get(body::DECISION).and_then(|x| x.get(body::EXTRA_HASH)).is_some());
        let mixed = Draft { contract: "0xDc64a140Aa3E981100a9becA4E685f962f0cF6C9", ..d };
        assert!(galeed::body::check(galeed::body::JUDGMENT, &verdict_body(&mixed, &cites_in(&md), None, None)), "EIP-55 那一形归一之后过得了");
        assert!(galeed::body::check(galeed::body::JUDGMENT, &body), "判词体过 K1 的表");
        let flat = Draft { rungs: Rungs { rungs: 0, min: 0, max: 0 }, rung: 7, ..d };
        assert_eq!(verdict_body(&flat, &[], None, None).get(body::DECISION).and_then(|x| x.get(body::RUNG)), Some(&Value::Int(0)));
    }

    const P1: &str = "0x1111111111111111111111111111111111111111";
    const W: &str = "0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const D: &str = "0xbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const S: &str = "0xdddddddddddddddddddddddddddddddddddddddd";

    fn row(by: &str, seed: u8, block: u64) -> Committed {
        Committed { chain: 0, case_id: CASE.into(), at: String::new(), manifest: format!("0x{}", format!("{seed:02x}").repeat(32)), by: by.into(), block, log_index: 0, verifier: None, note_hash: None, produced: true }
    }

    #[test]
    fn the_default_set_is_the_union_of_three_sources_and_each_by_falls_in_one_group() {
        let set = default_set(&[P1.to_ascii_uppercase().replace("0X", "0x")], &[W.into(), P1.into()], &[D.into(), "0x12".into()], &[]);
        assert_eq!(set.union(), vec![P1.to_string(), W.to_string(), D.to_string()]);
        assert_eq!(set.group_of(P1), ByGroup::Parties, "当事方先于验证人");
        assert_eq!(set.group_of(W), ByGroup::Verifiers);
        assert_eq!(set.group_of(D), ByGroup::Declared);
        assert_eq!(set.group_of(S), ByGroup::Others);
        assert!(Submitters::default().union().is_empty(), "三源都空即空集(默认那一问因此一问也不发)");
    }

    #[test]
    fn grouping_orders_groups_then_addresses_then_blocks() {
        let set = default_set(&[P1.into()], &[W.into()], &[], &[]);
        let rows = vec![row(S, 1, 9), row(W, 2, 5), row(P1, 3, 7), row(P1, 4, 2)];
        let g = grouped(&set, &rows);
        assert_eq!(g.iter().map(|(x, _)| *x).collect::<Vec<_>>(), vec![ByGroup::Parties, ByGroup::Verifiers, ByGroup::Others]);
        assert_eq!(g[0].1[0].rows.iter().map(|c| c.block).collect::<Vec<_>>(), vec![2, 7], "组内按块号");
        assert!(ByGroup::Parties.open() && !ByGroup::Others.open(), "前三组展开,其他地址折叠");
    }

    #[test]
    fn a_citation_outside_the_default_set_resolves_against_the_full_set() {
        let default = vec![row(P1, 3, 7)];
        let full = vec![row(P1, 3, 7), row(S, 9, 8)];
        let cite = |r: &Committed| cite_of(r, "0x1111…11");
        let mut asked = false;
        let got = cite_set(&[cite(&default[0])], &default, || {
            asked = true;
            Ok(full.clone())
        });
        assert_eq!(got.unwrap(), default);
        assert!(!asked, "都在默认那一份里即不起全量那一问");
        let got = cite_set(&[cite(&full[1])], &default, || Ok(full.clone())).unwrap();
        assert_eq!(got, full, "默认那一份里没有即起全量那一问");
        assert_eq!(cite_set(&[cite(&full[1])], &default, || Err("x")), Err("x"), "全集起不成即答拒名,不拿默认那一份凑");
        let stray = Cite { manifest: format!("0x{}", "ee".repeat(32)), ..cite(&default[0]) };
        let got = cite_set(std::slice::from_ref(&stray), &default, || Ok(full.clone())).unwrap();
        assert_eq!(got, full);
        assert_eq!(unresolved(&[stray.clone(), cite(&full[1])], &[full[1].manifest.clone()]), vec![stray.manifest], "签出只认存放处里已落卷的那一集");
    }

    #[test]
    fn a_refused_transaction_falls_into_exactly_one_of_three_classes() {
        let ruled = classify(galeed_venue::seat::STATES[2], "any", false);
        assert!(!ruled.red(), "终局不标红");
        let value = classify(galeed_venue::seat::STATES[1], "share-above-total", true);
        assert!(value.resendable() && value.red(), "值规则许同一 entry_id 改值重发");
        let lapsed = classify(galeed_venue::seat::STATES[4], "lapsed", true);
        assert!(matches!(lapsed, Refused::NotLanded { .. }) && lapsed.red(), "lapsed 即裁决未落链");
        for st in [galeed_venue::seat::STATES[3], galeed_venue::seat::STATES[5]] {
            assert!(!classify(st, "any", false).red(), "{st} 终局不标红");
        }
        let gone = classify(galeed_venue::seat::STATES[1], "reverted", false);
        assert!(matches!(gone, Refused::NotLanded { .. }) && !gone.resendable());
    }
}

const SIGNED_BOOK: &str = galeed_store::places::fixed::VERDICTS;
pub const SIGNED_BOOK_UNWRITTEN: &str = "verdict-book-unwritten:";

mod signed_key {
    pub const ROWS: &str = "rows";
    pub const AT: &str = "at";
    pub const CASE_ID: &str = "caseId";
    pub const ENTRY_ID: &str = "entryId";
}

fn signed_book(data: &std::path::Path, addr: &str) -> Option<std::path::PathBuf> {
    galeed_store::places::papers_dir(data, addr).map(|p| p.join(SIGNED_BOOK))
}

fn signed_rows(data: &std::path::Path, addr: &str) -> Result<Vec<galeed::json::Value>, String> {
    Ok(match crate::kept::load(signed_book(data, addr).as_deref())? {
        Some(v) => match v.get(signed_key::ROWS) {
            Some(galeed::json::Value::Arr(a)) => a.clone(),
            _ => Vec::new(),
        },
        None => Vec::new(),
    })
}

pub fn signed_at(data: &std::path::Path, addr: &str, entry_id: &str) -> Option<u64> {
    signed_rows(data, addr).ok()?.iter().find(|r| r.get(signed_key::ENTRY_ID).and_then(galeed::json::Value::as_str) == Some(entry_id)).and_then(|r| match r.get(signed_key::AT) {
        Some(galeed::json::Value::Int(i)) => Some(*i),
        _ => None,
    })
}

pub fn record_signed(data: &std::path::Path, addr: &str, case_id: &str, entry_id: &str, at: u64) -> Result<(), String> {
    let turn = crate::kept::changing();
    use galeed::json::Value;
    let path = signed_book(data, addr).ok_or_else(|| addr.to_string())?;
    let mut rows = signed_rows(data, addr)?;
    if rows.iter().any(|r| r.get(signed_key::ENTRY_ID).and_then(Value::as_str) == Some(entry_id)) {
        return Ok(());
    }
    rows.push(Value::Obj(vec![
        (signed_key::AT.to_string(), Value::Int(at)),
        (signed_key::CASE_ID.to_string(), Value::Str(case_id.to_string())),
        (signed_key::ENTRY_ID.to_string(), Value::Str(entry_id.to_string())),
    ]));
    crate::kept::rewrite(&turn, &path, &Value::Obj(vec![(signed_key::ROWS.to_string(), Value::Arr(rows))]))
}

pub fn export_ruling(data: &std::path::Path, me: &str, wire: &crate::publish::Wire, entry_id: &str, name: &str) -> Result<std::path::PathBuf, String> {
    let (_, dir) = crate::publish::ledger_at(data, me).ok_or_else(|| galeed_cli::names::R_NO_KEY.to_string())?;
    let pile = galeed_cli::ledger::pile(&dir).map_err(|f| crate::publish::says_of(&f))?;
    let want = entry_id.trim().to_ascii_lowercase();
    let bytes = pile.entries.into_iter().find(|b| galeed::hexform::encode(&galeed::cryptox::sha256(b)).eq_ignore_ascii_case(&want)).ok_or_else(|| crate::kept::UNREADABLE.to_string())?;
    let local = || Ok(());
    crate::exit::gate(data, me, crate::exit::Act::VerdictExport, &crate::exit::of(wire), &local).map_err(|r| r.name())?;
    let at = crate::actions::export_dir(data, None).join(name);
    crate::actions::land_export(&at, &bytes)?;
    Ok(at)
}

#[cfg(test)]
mod chip_tests {
    use super::*;

    #[test]
    fn a_chip_citation_is_known_by_its_hash_whatever_its_words() {
        let m = format!("0x{}", "ab".repeat(32));
        let text = format!("据此认定交付有瑕疵 {}。", cite_text("买家-1", &m));
        assert_eq!(cites_in(&text).iter().map(|c| c.manifest.clone()).collect::<Vec<_>>(), vec![m.clone()]);
        let edited = text.replace("买家-1", "买家一号");
        assert_eq!(cites_in(&edited).iter().map(|c| c.manifest.clone()).collect::<Vec<_>>(), vec![m.clone()], "victim: a judge who retypes a citation's words and loses the evidence it names");
        let old_bad = format!("[场所证据 ·  · 块 7]({SCHEME}{})", "ab".repeat(32));
        assert!(cites_in(&old_bad).is_empty(), "the sealed form stays: a label missing its submitter is no citation");
        let renamed = relabel(&edited, &|x: &str| x.eq_ignore_ascii_case(&m).then(|| "买家-2".to_string()));
        assert!(renamed.contains(&cite_text("买家-2", &m)) && !renamed.contains("买家一号"), "signed out under the name the store gives now: {renamed}");
        assert_eq!(without_cites(&edited), "据此认定交付有瑕疵 。");
    }
}
