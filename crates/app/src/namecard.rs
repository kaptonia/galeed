use galeed_roster as ro;

pub const R_STRANGER: &str = "stranger-card";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reading {
    Card { at: String, name: Option<String>, home: Option<String>, note_md: Option<String>, word: String, block: u64 },
    None,
    Unread(String),
}

pub fn of(logs: &ro::Logs, listed: &str) -> Reading {
    let listed = listed.trim().to_ascii_lowercase();
    let at = ro::resolve_identity(logs, &listed).final_addr;
    card_at(logs, at)
}

fn card_at(logs: &ro::Logs, at: String) -> Reading {
    if matches!(ro::judge_of(logs, &at), ro::JudgeReading::Judge { .. }) && galeed_cli::v4::bound_document(logs, &at).is_none() {
        return Reading::Unread(R_STRANGER.to_string());
    }
    match ro::judge_of(logs, &at) {
        ro::JudgeReading::Judge { word, block_number, document } => Reading::Card { at, name: document.name.clone(), home: document.home.clone(), note_md: document.note_md.clone(), word, block: block_number },
        ro::JudgeReading::None => Reading::None,
        ro::JudgeReading::Unread(token) => Reading::Unread(token.to_string()),
        ro::JudgeReading::Mismatch => Reading::Unread(ro::JUDGE_MISMATCH.to_string()),
    }
}


pub fn read(w: &crate::publish::Wire, listed: &str) -> Result<Reading, String> {
    let (net, eps) = crate::publish::net_with_wire(w)?;
    let (logs, _) = galeed_cli::v4::identity_logs(&net, &eps, w.chain_id, &w.registry.trim().to_lowercase(), 0, &[listed.trim().to_ascii_lowercase()]).map_err(|face| crate::roster::reason_of(&face))?;
    Ok(of(&logs, listed))
}

pub fn guild_of(logs: &ro::Logs, guild: &str) -> Reading {
    let at = ro::resolve_identity(logs, &guild.trim().to_ascii_lowercase()).final_addr;
    guild_card_at(logs, at)
}

pub fn standing_card(logs: &ro::Logs, guild: &str) -> Reading {
    match crate::roster::record_standing(logs, guild, ro::Kind::Guildcard) {
        Some(p) => guild_card_at(&ro::Logs { publications: vec![p.clone()], ..ro::Logs::default() }, p.emitter.clone()),
        None => Reading::None,
    }
}

fn guild_card_at(logs: &ro::Logs, at: String) -> Reading {
    match ro::guild_card_of(logs, &at) {
        ro::CardReading::Card { word, block_number, document } => Reading::Card { at, name: document.name.clone(), home: document.home.clone(), note_md: document.note_md.clone(), word, block: block_number },
        ro::CardReading::None => Reading::None,
        ro::CardReading::Unread(token) => Reading::Unread(token.to_string()),
        ro::CardReading::Mismatch => Reading::Unread(ro::CARD_MISMATCH.to_string()),
    }
}

pub fn read_guild(w: &crate::publish::Wire, guild: &str) -> Result<Reading, String> {
    read_guild_and_standing(w, guild).map(|(now, _)| now)
}

pub fn read_guild_and_standing(w: &crate::publish::Wire, guild: &str) -> Result<(Reading, Reading), String> {
    let (net, eps) = crate::publish::net_with_wire(w)?;
    let (logs, _) = galeed_cli::v4::identity_logs(&net, &eps, w.chain_id, &w.registry.trim().to_lowercase(), 0, &[guild.trim().to_ascii_lowercase()]).map_err(|face| crate::roster::reason_of(&face))?;
    Ok((guild_of(&logs, guild), standing_card(&logs, guild)))
}

pub fn face(r: &Reading, who: &'static str) -> Vec<(&'static str, galeed::json::Value)> {
    use galeed::json::Value;
    use galeed_cli::names as n;
    let opt = |v: &Option<String>| v.clone().map_or(Value::Null, Value::Str);
    match r {
        Reading::Card { at, name, home, note_md, word, block } => vec![
            (n::L_BLOCK_NUMBER, Value::Int(*block)),
            (n::J_HOME, opt(home)),
            (who, Value::Str(at.clone())),
            (n::J_NAME, opt(name)),
            (n::J_NOTE_MD, opt(note_md)),
            (n::K_STATE, Value::Str(STATE_CARD.into())),
            (n::K_WORD, Value::Str(word.clone())),
        ],
        Reading::None => vec![(n::K_STATE, Value::Str(STATE_NONE.into()))],
        Reading::Unread(token) => vec![(n::K_STATE, Value::Str(token.clone()))],
    }
}

pub const STATE_CARD: &str = "card";
pub const STATE_NONE: &str = "none";

impl Reading {
    pub fn block(&self) -> Option<u64> {
        match self {
            Reading::Card { block, .. } => Some(*block),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_shows_the_latest_judge_document_as_written() {
        let judge = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";
        let registry = "0x00000000000000000000000000000000000000aa";
        let basis = galeed_cli::basisgen::merge(&[galeed_cli::basisgen::reader_window(1, registry, &[judge.to_string()], 0)], &std::collections::BTreeMap::from([(1u64, 100u64)]));
        let card = crate::amanah::Card { name: "陈判官".into(), home: String::new(), note_md: "联络:signal @chen".into() };
        let bytes = crate::amanah::judge_doc(judge, 1_790_000_000, &format!("0x{}", "ab".repeat(32)), judge, basis, &card).unwrap();
        let logs = ro::Logs { publications: vec![ro::Publication::of(judge, 42, 0, &bytes)], ..ro::Logs::default() };
        match of(&logs, judge) {
            Reading::Card { name, home, note_md, block, at, .. } => {
                assert_eq!((name.as_deref(), home, note_md.as_deref(), block, at.as_str()), (Some("陈判官"), None, Some("联络:signal @chen"), 42, judge));
            }
            other => panic!("the latest judge document reads as the card: {other:?}"),
        }
        assert_eq!(of(&ro::Logs::default(), judge), Reading::None);
    }
}

#[cfg(test)]
mod guild_tests {
    use super::*;

    #[test]
    fn the_guild_card_is_the_latest_card_of_the_guild() {
        let g = "0x1eff47bc3a10a45d4b230b5d10e37751fe6aa718";
        let card = galeed_cli::v3::Card { name: Some("知产行会".into()), home: Some("https://ip-guild.example".into()), note_md: None };
        let ours = galeed_cli::v4::guild_card_doc(g, 1_790_000_000, &card).unwrap();
        let roster = format!(r#"{{"chainId":1,"guild":"{g}","issued":1,"judges":[],"kind":"{}"}}"#, ro::KIND_ROSTER);
        let logs = ro::Logs { publications: vec![ro::Publication::of(g, 7, 0, &ours), ro::Publication::of(g, 9, 0, roster.as_bytes())], ..ro::Logs::default() };
        match guild_of(&logs, g) {
            Reading::Card { name, home, note_md, block, at, .. } => assert_eq!((name.as_deref(), home.as_deref(), note_md, block, at.as_str()), (Some("知产行会"), Some("https://ip-guild.example"), None, 7, g)),
            other => panic!("the guild's latest card reads: {other:?}"),
        }
        let stranger = galeed_cli::v4::guild_card_doc("0x00000000000000000000000000000000000000a1", 1, &card).unwrap();
        let logs = ro::Logs { publications: vec![ro::Publication::of(g, 7, 0, &stranger)], ..ro::Logs::default() };
        assert_eq!(guild_of(&logs, g), Reading::Unread(ro::CARD_MISMATCH.to_string()));
        assert_eq!(guild_of(&ro::Logs::default(), g), Reading::None);
    }
}
