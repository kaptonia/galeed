use crate::lang::{fill1, t, Key};
use galeed::json::Value;
use galeed::tokens::EntryType;

const TITLE_CHARS: usize = 60;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Words {
    pub title: String,
    pub text: Option<String>,
}

pub fn of(entry_type: &str, body: &Value) -> Words {
    let kind = EntryType::of(entry_type);
    let said = |k: &str| body.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let short = |k: &str| said(k).map(|s| crate::deskcore::rail::short(&s));
    let version = || match body.get("version") {
        Some(Value::Int(n)) => n.to_string(),
        _ => String::new(),
    };
    let (title, text) = match kind {
        EntryType::Genesis => (Some(fixed(kind, "")), said("statement_md")),
        EntryType::Amanah => (Some(fixed(kind, &version())), said("text_md")),
        EntryType::Judgment => (said("verdict_md").map(|v| first_line(&v)), said("verdict_md").map(|v| unlinked(&v, crate::verdict::SCHEME))),
        EntryType::Resignation => (Some(fixed(kind, &said("category").unwrap_or_default())), said("statement_md").or_else(|| said("clause"))),
        EntryType::Annotation => (said(crate::entryx::NOTE_MD).map(|n| first_line(&n)).or_else(|| left(body)), said(crate::entryx::NOTE_MD)),
        EntryType::Succession => (Some(fixed(kind, "")), Some([said("to"), said("statement_md")].into_iter().flatten().collect::<Vec<_>>().join("\n\n")).filter(|x| !x.is_empty())),
        EntryType::Migration => (said("spec"), said("statement_md")),
        EntryType::Keybinding => (short("recipient"), None),
        EntryType::Other if entry_type == galeed_papers::literals::DISPATCH => (dispatched(body), None),
        EntryType::Other if entry_type == galeed_payout::KIND => (paid_out(body), said(galeed_payout::doc::m::NOTE_MD)),
        EntryType::Other => (None, None),
    };
    Words { title: title.filter(|x| !x.is_empty()).unwrap_or_else(|| "—".to_string()), text }
}

fn left(body: &Value) -> Option<String> {
    let (_, guild) = galeed_roster::pointer(body.get(galeed_cli::v7::B_LEFT_GUILD)?.as_str()?)?;
    Some(format!("{} {}", t(Key::GuildLeaveAsk), crate::deskcore::rail::short(guild)))
}

fn dispatched(body: &Value) -> Option<String> {
    let at = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(crate::deskcore::rail::short);
    match body.get(galeed_cli::names::B_SUBJECT_REF).and_then(|r| at(r, galeed_cli::names::B_ID)) {
        Some(case) => Some(format!("{} {case}", t(Key::ColCase))),
        None => at(body, galeed_cli::names::D_NOTE_HASH),
    }
}

fn paid_out(body: &Value) -> Option<String> {
    use galeed_payout::doc::{m, Act};
    let at = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(crate::deskcore::rail::short);
    let (key, who) = match Act::of_word(body.get(m::ACT)?.as_str()?)? {
        Act::Referral => (Key::SumReferral, at(body, m::BROKER)),
        Act::Client => (Key::SumClientNote, at(body, m::CLIENT)),
        Act::Dues => (Key::SumDues, at(body, m::PAYOUT).or_else(|| at(body.get(m::SPLIT)?, m::PAYEE))),
        Act::Consent => (Key::SumConsent, at(body, m::BY)),
    };
    Some(fill1(key, &who?))
}

pub fn fixed(kind: EntryType, mark: &str) -> String {
    match kind {
        EntryType::Genesis => t(Key::LedgerSummaryGenesis).to_string(),
        EntryType::Amanah if mark.is_empty() => t(Key::GuildTabTerms).to_string(),
        EntryType::Amanah => fill1(Key::LedgerSummaryAmanah, mark),
        EntryType::Succession => t(Key::SumHandedToNewKey).to_string(),
        EntryType::Resignation => t(if mark == galeed::body::CATEGORY_UNLAWFUL { Key::ResignCategoryUnlawfulSubject } else { Key::ResignCategoryOther }).to_string(),
        EntryType::Judgment | EntryType::Annotation | EntryType::Migration | EntryType::Keybinding | EntryType::Other => String::new(),
    }
}

pub fn of_bytes(bytes: &[u8]) -> Option<Words> {
    let v = galeed::json::read_open(bytes)?;
    let [_, k_type, _, _, _, k_body, _] = galeed::envelope::KEYS;
    Some(of(v.get(k_type)?.as_str()?, v.get(k_body)?))
}

pub fn title_of(r: &crate::ledger::Row) -> String {
    let lang = crate::lang::lang();
    crate::kept::held("entry.title", &format!("{}/{lang:?}", r.entry_id), || of_bytes(&r.bytes).unwrap_or_else(|| of(&r.kind, &Value::Null)).title)
}

pub fn again(rows: &mut [crate::ledgerx::Row]) {
    for r in rows.iter_mut() {
        let said = fixed(r.kind, r.facts.mark.as_deref().unwrap_or_default());
        if !said.is_empty() {
            r.summary = said;
        }
    }
}

fn first_line(md: &str) -> String {
    let plain = unlinked(md, "");
    let line = plain.lines().map(bare).find(|l| !l.is_empty()).unwrap_or_default();
    if line.chars().count() <= TITLE_CHARS {
        return line;
    }
    format!("{}…", line.chars().take(TITLE_CHARS).collect::<String>())
}

fn bare(line: &str) -> String {
    let l = line.trim().trim_start_matches(['#', '>']).trim_start();
    let l = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")).unwrap_or(l);
    l.replace("**", "").replace('`', "").trim().to_string()
}

fn unlinked(md: &str, scheme: &str) -> String {
    let mut out = String::new();
    let mut rest = md;
    while let Some(open) = rest.find('[') {
        let (before, tail) = rest.split_at(open);
        out.push_str(before);
        let link = tail.find("](").and_then(|mid| tail[mid..].find(')').map(|end| (mid, mid + end)));
        match link.filter(|(mid, _)| !tail[1..*mid].contains(['[', '\n']) && tail[mid + 2..].starts_with(scheme)) {
            Some((mid, end)) => {
                out.push_str(&tail[1..mid]);
                rest = &tail[end + 1..];
            }
            None => {
                out.push('[');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(j: &str) -> Value {
        galeed::json::read_open(j.as_bytes()).expect("a body")
    }

    #[test]
    fn every_kind_of_entry_has_a_title_a_reader_can_use_and_its_whole_text() {
        let _turn = crate::desk_port::bench::turn();
        crate::lang::set(crate::lang::Lang::Zh);
        let hash = "ab".repeat(32);
        let long = "长".repeat(200);
        let cited = format!("支持退款,见 [〔买家-1〕]({}{hash})。\n\n第二段", crate::verdict::SCHEME);
        let cases = [
            (galeed::body::GENESIS, r#"{"statement_md":""}"#.to_string(), "账本起点".to_string(), None),
            (galeed::body::AMANAH, r##"{"version":3,"text_md":"# 约法"}"##.to_string(), "约法第 3 版".into(), Some("# 约法".to_string())),
            (galeed::body::JUDGMENT, format!(r#"{{"verdict_md":{}}}"#, galeed::json::canonical_text(&Value::Str(cited))), "支持退款,见 〔买家-1〕。".into(), Some("支持退款,见 〔买家-1〕。\n\n第二段".into())),
            (galeed::body::RESIGNATION, r#"{"category":"unlawful-subject","clause":"第二条"}"#.into(), "标的不合法".into(), Some("第二条".into())),
            (galeed::body::ANNOTATION, format!(r#"{{"note_md":"{long}"}}"#), format!("{}…", "长".repeat(60)), Some(long.clone())),
            (galeed::body::SUCCESSION, format!(r#"{{"to":"0x{}","kind":"rotation"}}"#, "c1".repeat(20)), "移交给新密钥".into(), Some(format!("0x{}", "c1".repeat(20)))),
            (galeed::body::MIGRATION, r#"{"spec":"galeed/2","statement_md":"迁走"}"#.into(), "galeed/2".into(), Some("迁走".into())),
            (galeed_papers::literals::DISPATCH, format!(r#"{{"noteHash":"0x{hash}","subjectRef":{{"id":"0x{}"}}}}"#, "0c".repeat(32)), format!("案件 {}", crate::deskcore::rail::short(&format!("0x{}", "0c".repeat(32)))), None),
            (galeed::body::ANNOTATION, format!(r#"{{"leftGuild":"galeed:guild:1:0x{0}","note_md":""}}"#, "61".repeat(20)), format!("退出行会 {}", crate::deskcore::rail::short(&format!("0x{}", "61".repeat(20)))), None),
            (galeed_payout::KIND, format!(r#"{{"act":"referral","broker":"0x{0}","note_md":"首年"}}"#, "b1".repeat(20)), format!("分成声明 · 中间人 {}", crate::deskcore::rail::short(&format!("0x{}", "b1".repeat(20)))), Some("首年".into())),
            (galeed_payout::KIND, format!(r#"{{"act":"client","client":"0x{0}"}}"#, "c2".repeat(20)), format!("添加客户 · {}", crate::deskcore::rail::short(&format!("0x{}", "c2".repeat(20)))), None),
            (galeed_payout::KIND, format!(r#"{{"act":"dues","split":{{"payee":"0x{0}"}}}}"#, "d3".repeat(20)), format!("会费声明 · {}", crate::deskcore::rail::short(&format!("0x{}", "d3".repeat(20)))), None),
            (galeed_payout::KIND, format!(r#"{{"act":"consent","by":"0x{0}"}}"#, "e4".repeat(32)), format!("同意更换为 {}", crate::deskcore::rail::short(&format!("0x{}", "e4".repeat(32)))), None),
            ("galeed.payout/2", r#"{"act":"referral"}"#.into(), "—".into(), None),
            ("someone.else/1", "{}".into(), "—".into(), None),
        ];
        for (kind, j, title, text) in cases {
            assert_eq!(of(kind, &body(&j)), Words { title, text }, "victim: a judge reading {kind} in the list or on its own page");
        }
        assert_eq!(first_line("\n\n> - **据此** `认定`"), "据此 认定");
        assert_eq!(unlinked("a [b](http://x) [c", crate::verdict::SCHEME), "a [b](http://x) [c", "only citations lose their address in the text");
    }

    #[test]
    fn the_words_follow_the_language_without_reading_the_ledger_again() {
        let _turn = crate::desk_port::bench::turn();
        crate::lang::set(crate::lang::Lang::Zh);
        assert_eq!(fixed(EntryType::Amanah, "3"), "约法第 3 版");
        crate::lang::set(crate::lang::Lang::En);
        assert_eq!(fixed(EntryType::Amanah, "3"), "Covenant, version 3");
        crate::lang::set(crate::lang::Lang::Zh);
    }
}
