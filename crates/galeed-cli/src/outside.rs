use crate::names as n;
use galeed::json::{self, Value};

pub const EVIDENCE: [&str; 11] = [
    galeed_chain::errors::K_BROKE,
    n::K_DETAIL,
    n::K_ERROR,
    "errors",
    n::K_SAID,
    n::K_SAYS,
    n::K_SEND,
    n::K_UNREAD,
    galeed_chain::consensus::K_WHO,
    n::K_WHY,
    galeed_chain::errors::K_WORDS,
];

pub const NAMES_A_NAME: [&str; 3] = ["addrbook.named", "E_IDENTITY_HERE_AS", "E_IDENTITY_NAME_TAKEN"];

const PROSE: &str = "_md";


pub fn spelled(v: Value) -> Value {
    walk(v, false)
}

fn walk(v: Value, outside: bool) -> Value {
    match v {
        Value::Str(s) if outside && !own_place(&s) => Value::Str(ascii(&s)),
        Value::Arr(a) => Value::Arr(a.into_iter().map(|x| walk(x, outside)).collect()),
        Value::Obj(m) => {
            let named = m.iter().any(|(k, x)| (k == n::K_TOKEN || k == n::K_REASON) && x.as_str().is_some_and(|t| NAMES_A_NAME.contains(&t)));
            Value::Obj(
                m.into_iter()
                    .map(|(k, x)| {
                        let x = match x {
                            x if k.ends_with(PROSE) => x,
                            Value::Str(s) if named && k == n::K_DETAIL => Value::Str(s.replace(JOIN, JOIN_ASCII)),
                            x => walk(x, outside || EVIDENCE.contains(&k.as_str())),
                        };
                        (k, x)
                    })
                    .collect(),
            )
        }
        v => v,
    }
}

const SPOKEN: [(&str, &str); 5] = [
    ("节点尚未返回链号", "the node has not said its chain yet"),
    ("节点自称链", "the node says it serves chain"),
    ("列为链", " listed for chain"),
    (galeed_chain::nodes::NOT_AN_ADDRESS, "not a node address "),
    (galeed_chain::nodes::OUTSIDE, " answered outside the law's values"),
];

fn own_place(s: &str) -> bool {
    let p = std::path::Path::new(s);
    p.is_absolute() && p.exists()
}

const JOIN: &str = " \u{b7} ";
const JOIN_ASCII: &str = " - ";

pub fn ascii(s: &str) -> String {
    if json::is_skeleton(s) {
        return s.to_string();
    }
    let s = SPOKEN.iter().fold(s.to_string(), |s, (zh, en)| s.replace(zh, en));
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            ' '..='~' => out.push(c),
            '\u{b7}' | '\u{2010}'..='\u{2015}' => out.push('-'),
            '\u{2018}' | '\u{2019}' => out.push('\''),
            '\u{201c}' | '\u{201d}' => out.push('"'),
            '\u{2026}' => out.push_str("..."),
            '\u{2192}' => out.push_str("->"),
            '\u{a0}' | '\u{3000}' => out.push(' '),
            '\u{ff01}'..='\u{ff5e}' => out.extend(char::from_u32(c as u32 - 0xfee0)),
            c if c.is_control() => out.push('.'),
            c => out.push_str(&format!("\\u{{{:x}}}", c as u32)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_came_from_outside_is_spelled_in_the_characters_of_a_value_and_what_a_user_wrote_is_left() {
        let kept = std::env::temp_dir().join(format!("galeed-outside-{}-甲.json", std::process::id()));
        std::fs::write(&kept, "{}").unwrap();
        let place = json::canonical_text(&Value::Str(kept.display().to_string()));
        let v = json::read_open(
            r#"{"detail":"net.connect · http://a: 拒绝\n","error":{"answers":[{"words":"节点 → b"}],"names":[PLACE]},"file":"/数据/归档.json","label":"甲","note_md":"附言 · 原文","ok":false,"rows":[{"why":"a…","label":"乙"}]}"#.replace("PLACE", &place).as_bytes(),
        )
        .unwrap();
        let got = json::canonical_text(&spelled(v));
        let _ = std::fs::remove_file(&kept);
        assert_eq!(
            got,
            r#"{"detail":"net.connect - http://a: \\u{62d2}\\u{7edd}.","error":{"answers":[{"words":"\\u{8282}\\u{70b9} -> b"}],"names":[PLACE]},"file":"/数据/归档.json","label":"甲","note_md":"附言 · 原文","ok":false,"rows":[{"label":"乙","why":"a..."}]}"#.replace("PLACE", &place)
        );
    }

    #[test]
    fn what_the_desk_itself_says_of_a_node_is_said_in_words_and_not_in_code_points() {
        use galeed_chain::consensus::{chain_pending, wrong_chain};
        let said = |t: galeed_chain::rpc::Trouble| ascii(&galeed_chain::errors::ChainError::of("a", galeed_chain::judge::Missing::Trouble(t)).tail());
        assert_eq!(said(chain_pending()), "the node has not said its chain yet");
        assert_eq!(said(wrong_chain(1, 10)), "the node says it serves chain 10, listed for chain 1");
        for t in [galeed_chain::nodes::address_trouble("ftp://a"), galeed_chain::nodes::outside("eth_call")] {
            let words = said(t);
            assert!(json::is_skeleton(&words) && !words.contains("\\u{"), "victim: a program shown code points for what this desk had to say: {words}");
        }
    }

    #[test]
    fn a_refusal_that_names_a_name_keeps_the_name() {
        let v = json::read_open(r#"{"detail":"0xab · 甲","ok":false,"reason":"E_IDENTITY_HERE_AS"}"#.as_bytes()).unwrap();
        assert_eq!(spelled(v).get(n::K_DETAIL).and_then(Value::as_str), Some("0xab - 甲"));
    }
}
