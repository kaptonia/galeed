use crate::lang::Key;
use galeed::hexform;
use galeed::json::Value;
use galeed_papers::doc;
use std::path::{Path, PathBuf};

const BOOK_FILE: &str = galeed_store::places::fixed::PASSES;

pub mod key {
    pub const ROWS: &str = "rows";
    pub const NOTE_HASH: &str = "noteHash";
    pub const PASS: &str = "pass";
    pub const CARD: &str = "card";
    pub const PAIR: &str = "pair";
}

pub const R_PROTOCOL_UNKNOWN: &str = "pass-protocol-unknown";
pub const R_CARD_LEAK: &str = "pass-card-leak";
pub const R_UNPRINTABLE: &str = "pass-unprintable";
pub const R_ABANDONED: &str = "pass-task-abandoned";
pub const R_PAIR_CROSS: &str = "pass-pair-cross-reference";

pub mod card {
    pub const HEAD: &str = "跑腿执行卡";
    pub const LEAD: &str = "照下面逐项做,做完把东西交回给你的委托人:";
    pub const TAIL: &str = "只做卡上写的,别的一概不问、不说、不留。";
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issued {
    pub pass: Vec<u8>,
    pub card: Vec<String>,
}

impl Issued {
    pub fn hash(&self) -> String {
        crate::inbox::tally();
        hexform::encode(&doc::doc_id(&self.pass))
    }
}

pub fn digest(b: &[u8]) -> String {
    hexform::encode(&galeed::cryptox::sha256(b))
}

pub fn terms(pass: &[u8]) -> Option<(u64, u64, String)> {
    crate::inbox::tally();
    doc::pass_terms(pass)
}

pub fn signer(pass: &[u8]) -> Option<String> {
    crate::inbox::tally();
    galeed::json::read_open(pass).and_then(|v| v.get(galeed_cli::names::D_VERIFIER).and_then(galeed::json::Value::as_str).map(str::to_ascii_lowercase))
}

pub fn card_lines(items: &[String], note: &crate::inbox::Note) -> Vec<String> {
    let _ = note;
    let mut out = vec![card::HEAD.to_string(), card::LEAD.to_string()];
    out.extend(items.iter().enumerate().map(|(i, it)| format!("{}. {it}", i + 1)));
    out.push(card::TAIL.to_string());
    out
}


fn card_expected(items: &[String]) -> Vec<String> {
    let mut out = vec![card::HEAD.to_string(), card::LEAD.to_string()];
    for (i, it) in items.iter().enumerate() {
        out.push(format!("{}. {it}", i + 1));
    }
    out.push(card::TAIL.to_string());
    out
}

pub fn stray(lines: &[String], items: &[String]) -> Option<String> {
    let want = card_expected(items);
    let n = lines.len().max(want.len());
    (0..n).find(|i| lines.get(*i) != want.get(*i)).map(|i| format!("line-{}", i + 1))
}

fn book_path(data: &Path, verifier: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, verifier).map(|p| p.join(BOOK_FILE))
}

fn rows(data: &Path, verifier: &str) -> Result<Vec<Value>, String> {
    Ok(match crate::kept::load(book_path(data, verifier).as_deref())? {
        Some(v) => match v.get(key::ROWS) {
            Some(Value::Arr(a)) => a.clone(),
            _ => Vec::new(),
        },
        None => Vec::new(),
    })
}

pub fn issued_for(data: &Path, verifier: &str, note_hash: &str) -> Result<Vec<Vec<u8>>, String> {
    Ok(rows(data, verifier)?
        .iter()
        .filter(|r| r.get(key::NOTE_HASH).and_then(Value::as_str).is_some_and(|h| h.eq_ignore_ascii_case(note_hash)))
        .filter_map(|r| r.get(key::PASS).and_then(Value::as_str).map(hexform::decode_form))
        .collect())
}

pub fn all(data: &Path, verifier: &str) -> Result<Vec<(String, Issued, String)>, String> {
    Ok(rows(data, verifier)?
        .iter()
        .filter_map(|r| {
            let note = r.get(key::NOTE_HASH).and_then(Value::as_str)?.to_string();
            let pass = hexform::decode_form(r.get(key::PASS).and_then(Value::as_str)?);
            let card = match r.get(key::CARD) {
                Some(Value::Arr(a)) => a.iter().filter_map(Value::as_str).map(str::to_string).collect(),
                _ => Vec::new(),
            };
            Some((note, Issued { pass, card }, r.get(key::PAIR).and_then(Value::as_str).unwrap_or_default().to_string()))
        })
        .collect())
}

fn append(data: &Path, verifier: &str, note_hash: &str, got: &[Issued], pair: &str) -> Result<(), String> {
    let turn = crate::kept::changing();
    let path = book_path(data, verifier).ok_or_else(|| verifier.to_string())?;
    let mut list = rows(data, verifier)?;
    for i in got {
        list.push(Value::Obj(vec![
            (key::CARD.to_string(), Value::Arr(i.card.iter().map(|l| Value::Str(l.clone())).collect())),
            (key::NOTE_HASH.to_string(), Value::Str(note_hash.to_string())),
            (key::PAIR.to_string(), Value::Str(pair.to_string())),
            (key::PASS.to_string(), Value::Str(hexform::encode(&i.pass))),
        ]));
    }
    crate::kept::rewrite(&turn, &path, &Value::Obj(vec![(key::ROWS.to_string(), Value::Arr(list))]))
}

fn named(r: &str, extra: Option<(&str, String)>) -> Value {
    let mut m = vec![("ok".to_string(), Value::Bool(false)), ("refused".to_string(), Value::Str(r.to_string()))];
    if let Some((k, v)) = extra {
        m.push((k.to_string(), Value::Str(v)));
    }
    Value::Obj(m)
}

fn sign_one(data: &Path, verifier: &str, key: &galeed::cryptox::Privkey, note: &crate::inbox::Note, from: u64, to: u64, order: &str) -> Result<Issued, Value> {
    let protocol = crate::protocols::find(data, verifier, &note.protocol).map_err(|r| if r == crate::protocols::R_UNKNOWN { named(R_PROTOCOL_UNKNOWN, Some(("protocol", note.protocol.clone()))) } else { named(&r, None) })?;
    let card = card_lines(&protocol.items, note);
    if let Some(line) = stray(&card, &protocol.items) {
        return Err(named(R_CARD_LEAK, Some(("member", line))));
    }
    let pass = galeed_cli::papers::pass_doc(key, &hexform::encode(&key.address()), &note.bytes, from, to, order)?;
    let got = Issued { pass, card };
    for l in Layout::ALL {
        if let Err(why) = render(&got, note, l, crate::clock::Zone::Utc) {
            return Err(named(R_UNPRINTABLE, Some(("why", why.to_string()))));
        }
    }
    Ok(got)
}

pub fn issue(data: &Path, verifier: &str, key: &galeed::cryptox::Privkey, note_hash: &str, from: u64, to: u64, order: &str) -> Result<Issued, Value> {
    let note = crate::inbox::find(data, verifier, note_hash).map_err(|r| named(&r, None))?;
    if note.abandoned {
        return Err(named(R_ABANDONED, None));
    }
    let got = sign_one(data, verifier, key, &note, from, to, order)?;
    append(data, verifier, &note.hash, std::slice::from_ref(&got), "").map_err(|r| named(&r, None))?;
    galeed::marks::mark(galeed::marks::Feature::R3);
    Ok(got)
}

pub fn issue_pair(data: &Path, verifier: &str, key: &galeed::cryptox::Privkey, note_hash: &str, a: (u64, u64, &str), b: (u64, u64, &str)) -> Result<[Issued; 2], Value> {
    let note = crate::inbox::find(data, verifier, note_hash).map_err(|r| named(&r, None))?;
    if note.abandoned {
        return Err(named(R_ABANDONED, None));
    }
    let first = sign_one(data, verifier, key, &note, a.0, a.1, a.2)?;
    let second_order = second_ref(&first, b.2);
    let second = sign_one(data, verifier, key, &note, b.0, b.1, &second_order)?;
    if let Some(which) = cross_ref(&first, &second) {
        return Err(named(R_PAIR_CROSS, Some(("member", which))));
    }
    let pair = hexform::encode(&galeed::cryptox::sha256(&[first.pass.as_slice(), second.pass.as_slice()].concat()));
    append(data, verifier, &note.hash, &[first.clone(), second.clone()], &pair).map_err(|r| named(&r, None))?;
    galeed::marks::mark(galeed::marks::Feature::R3);
    Ok([first, second])
}

fn second_ref(first: &Issued, given: &str) -> String {
    let _ = first;
    given.to_string()
}


pub fn cross_ref(a: &Issued, b: &Issued) -> Option<String> {
    let order = |i: &Issued| galeed::json::read_open(&i.pass).and_then(|v| v.get("orderRef").and_then(Value::as_str).map(str::to_string)).unwrap_or_default();
    let has = |hay: &[u8], needle: &str| !needle.is_empty() && hay.windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle.as_bytes()));
    if has(&b.pass, &a.hash()) || has(&a.pass, &b.hash()) {
        return Some("hash".to_string());
    }
    if !order(a).is_empty() && order(a) == order(b) {
        return Some("orderRef".to_string());
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    A4,
    Phone,
}

impl Layout {
    pub const ALL: [Layout; 2] = [Layout::A4, Layout::Phone];
    pub fn name(self) -> &'static str {
        match self {
            Layout::A4 => "a4",
            Layout::Phone => "phone",
        }
    }
    fn size(self) -> (f32, f32) {
        match self {
            Layout::A4 => (595.0, 842.0),
            Layout::Phone => (360.0, 780.0),
        }
    }
}

pub fn pdf(issued: &Issued, note: &crate::inbox::Note, layout: Layout, zone: crate::clock::Zone) -> Option<Vec<u8>> {
    render(issued, note, layout, zone).ok()
}

pub const WHY_PAYLOAD: &str = "payload-cap";
pub const WHY_CARD_LONG: &str = "card-too-long";

fn wrap(line: &str, size: f32, width: f32) -> Vec<String> {
    let cap = (width / (size * 0.5)).floor().max(2.0) as usize;
    let mut out = Vec::new();
    let (mut cur, mut used) = (String::new(), 0usize);
    for c in line.chars() {
        let w = if c.is_ascii() { 1 } else { 2 };
        if used + w > cap {
            out.push(std::mem::take(&mut cur));
            used = 0;
        }
        cur.push(c);
        used += w;
    }
    out.push(cur);
    out
}

fn render(issued: &Issued, note: &crate::inbox::Note, layout: Layout, zone: crate::clock::Zone) -> Result<Vec<u8>, &'static str> {
    let payload = galeed_papers::payload::encode(&issued.pass, &note.bytes).map_err(|_| WHY_PAYLOAD)?;
    let code = crate::desk_qr::make(payload.as_bytes()).map_err(crate::desk_qr::NotMade::name)?;
    let (w, h) = layout.size();
    let margin = 36.0;
    let mut p1 = crate::pdf::Page::new(w, h);
    let side = (w - 2.0 * margin).min(h * 0.6);
    let cell = side / (code.size as f32 + 8.0);
    let (ox, oy) = (margin + 4.0 * cell, h - margin - side + 4.0 * cell);
    for y in 0..code.size {
        for x in 0..code.size {
            if code.dark(x, y) {
                p1.rect(ox + x as f32 * cell, oy + (code.size - 1 - y) as f32 * cell, cell, cell);
            }
        }
    }
    let window = galeed::json::read_open(&issued.pass).and_then(|v| v.get("window").cloned());
    let at = |k: &str| match window.as_ref().and_then(|w| w.get(k)) {
        Some(Value::Int(i)) => crate::clock::paper_text(*i, zone),
        _ => String::new(),
    };
    let size = if layout == Layout::A4 { 11.0 } else { 9.0 };
    let base = h - margin - side - 24.0;
    p1.text(margin, base, size, &format!("{} {}", crate::lang::t(Key::IdSeatVerifier), note.verifier));
    p1.text(margin, base - size * 1.8, size, &format!("{} {} — {}", crate::lang::t(Key::RosterExpires), at("from"), at("to")));
    let lines: Vec<String> = issued.card.iter().flat_map(|l| wrap(l, size, w - 2.0 * margin)).collect();
    let step = size * 2.0;
    if margin + lines.len() as f32 * step > h - margin {
        return Err(WHY_CARD_LONG);
    }
    let mut p2 = crate::pdf::Page::new(w, h);
    for (i, line) in lines.iter().enumerate() {
        p2.text(margin, h - margin - (i as f32) * step, size, line);
    }
    Ok(crate::pdf::write(&[p1, p2]))
}

pub fn export_pdfs(data: &Path, issued: &Issued, note: &crate::inbox::Note, dir: Option<&Path>, zone: crate::clock::Zone) -> Result<Vec<PathBuf>, String> {
    let base = crate::actions::export_dir(data, dir);
    std::fs::create_dir_all(&base).map_err(|_| galeed_glue::pack::R_UNWRITABLE.to_string())?;
    let mut out = Vec::new();
    for l in Layout::ALL {
        let bytes = pdf(issued, note, l, zone).ok_or_else(|| galeed_papers::token::Token::PayloadCap.name().to_string())?;
        let at = base.join(pdf_name(&issued.hash(), l));
        crate::actions::land_export(&at, &bytes)?;
        out.push(at);
    }
    galeed::marks::mark(galeed::marks::Feature::R3);
    Ok(out)
}

pub fn pdf_name(pass_hash: &str, layout: Layout) -> String {
    format!("pass-{pass_hash}-{}.pdf", layout.name())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_check_is_structural_and_a_chain_id_of_one_is_not_a_leak() {
        let items = vec!["拍货架编号牌".to_string(), "封存样品袋".to_string()];
        let card = card_expected(&items);
        assert!(card.iter().any(|l| l.contains('1')));
        assert_eq!(stray(&card, &items), None);
        let mut more = card.clone();
        more.insert(1, "本单范围:对某仓库货物的交付状态做现场核验。".to_string());
        assert_eq!(stray(&more, &items).as_deref(), Some("line-2"), "多一行即指出那一行");
        assert_eq!(stray(&card[..card.len() - 1], &items).as_deref(), Some("line-5"), "少一行也指出");
    }

    #[test]
    fn long_lines_wrap_to_the_page_width_and_nothing_is_cut() {
        let line = "拍".repeat(100);
        let got = wrap(&line, 9.0, 288.0);
        assert!(got.len() > 1);
        assert_eq!(got.concat(), line, "折开不丢字");
        assert!(got.iter().all(|l| l.chars().count() * 2 <= (288.0 / 4.5) as usize));
    }
}
