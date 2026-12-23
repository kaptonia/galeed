use crate::lang::Key;
use crate::notify::{self, Book, Note};
use crate::quality::{self, Profile};
use crate::roster;
use galeed::json::Value;
use std::path::{Path, PathBuf};

pub const OPTIONS_FILE: &str = galeed_store::places::fixed::ALERT_OPTIONS;
pub const DAYS_DEFAULT: u64 = 14;
pub const NEAR_DAYS_DEFAULT: u64 = quality::NEAR_DEFAULT / crate::dossier::DAY_SECONDS;
pub const KEY_PREFIX: &str = "silence:";

pub mod key {
    pub const DAYS: &str = "days";
    pub const NEAR_DAYS: &str = "nearDays";
    pub const JUDGE: &str = "judge";
    pub const CASE: &str = "case";
    pub const WINDOW_END: &str = galeed_venue::seat::field::WINDOW_END;
    pub const SILENT: &str = "silentDays";
}

fn obj(m: Vec<(&str, Value)>) -> Value {
    Value::Obj(m.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub days: u64,
    pub near_days: u64,
}

impl Default for Options {
    fn default() -> Options {
        Options { days: DAYS_DEFAULT, near_days: NEAR_DAYS_DEFAULT }
    }
}

impl Options {
    pub fn near_secs(&self) -> u64 {
        self.near_days.saturating_mul(crate::dossier::DAY_SECONDS)
    }

    pub fn face(&self) -> Value {
        obj(vec![(key::DAYS, Value::Int(self.days)), (key::NEAR_DAYS, Value::Int(self.near_days))])
    }
}

fn options_path(data: &Path, guild: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, &roster::written_address(guild)).map(|p| p.join(OPTIONS_FILE))
}

pub fn options(data: &Path, guild: &str) -> Result<Options, String> {
    let Some(v) = crate::kept::load(options_path(data, guild).as_deref())? else { return Ok(Options::default()) };
    let get = |k: &str, d: u64| match v.get(k) {
        Some(Value::Int(x)) => *x,
        _ => d,
    };
    Ok(Options { days: get(key::DAYS, DAYS_DEFAULT), near_days: get(key::NEAR_DAYS, NEAR_DAYS_DEFAULT) })
}

pub fn set_options(data: &Path, guild: &str, o: Options) -> Result<(), String> {
    if o.days == 0 || o.near_days == 0 {
        return Err(crate::publish::SHAPE.to_string());
    }
    options(data, guild)?;
    let path = options_path(data, guild).ok_or_else(|| guild.to_string())?;
    crate::kept::rewrite(&crate::kept::changing(), &path, &o.face())?;
    galeed::marks::mark(galeed::marks::Feature::G9);
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    pub judge: String,
    pub case: String,
    pub window_end: u64,
    pub silent_days: Option<u64>,
}

impl Warning {
    pub fn face(&self) -> Value {
        obj(vec![
            (key::CASE, Value::Str(self.case.clone())),
            (key::JUDGE, Value::Str(self.judge.clone())),
            (key::SILENT, self.silent_days.map_or(Value::Null, Value::Int)),
            (key::WINDOW_END, Value::Int(self.window_end)),
        ])
    }
}

fn counting(window_end: u64, now: u64) -> bool {
    window_end != 0 && galeed_chain::chaintime::window_open(now, window_end)
}


pub fn warnings(p: &Profile, o: Options) -> Vec<Warning> {
    let Some(now) = p.now else { return Vec::new() };
    let days = quality::silent_for(p).map(|age| age / crate::dossier::DAY_SECONDS);
    if days.is_some_and(|d| d < o.days) {
        return Vec::new();
    }
    let judge = p.final_addr();
    p.seats
        .iter()
        .filter(|(_, x)| quality::ruling_window(x) && counting(x.window_end, now))
        .map(|(_, x)| Warning { judge: judge.clone(), case: x.case_id.to_ascii_lowercase(), window_end: x.window_end, silent_days: days })
        .collect()
}

pub const CHAIN_TIME_UNREAD: &str = "silence-chain-time-unread";

pub fn all<'a>(profiles: impl Iterator<Item = &'a Profile>, o: Options) -> Result<Vec<Warning>, &'static str> {
    let mut out = Vec::new();
    for p in profiles {
        chain_time_read(p)?;
        out.extend(warnings(p, o));
    }
    Ok(out)
}

fn chain_time_read(p: &Profile) -> Result<(), &'static str> {
    if p.now.is_none() {
        return Err(CHAIN_TIME_UNREAD);
    }
    Ok(())
}


pub fn note_key(w: &Warning) -> String {
    format!("{KEY_PREFIX}{}:{}:{}", w.judge, w.case, w.window_end)
}


pub fn notes(ws: &[Warning]) -> Vec<Note> {
    ws.iter()
        .map(|w| Note {
            key: note_key(w),
            title: crate::lang::t(Key::SilenceNoteTitle).to_string(),
            body: crate::lang::with_detail(crate::lang::t(Key::SilenceNoteBody), &format!("{} · {} · {}", w.judge, w.case, w.silent_days.map_or_else(|| "?".to_string(), |d| d.to_string()))),
            go: notify::Go::Nowhere,
        })
        .collect()
}

pub const SEND_READ: crate::desk_task::Read = crate::desk_task::Read::SilenceDeliver;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    Sent,
    Duplicate,
    Failed,
}

impl Fate {
    pub fn word(self) -> &'static str {
        use galeed_cli::names as n;
        match self {
            Fate::Sent => n::K_SENT,
            Fate::Duplicate => n::DELIVERY_DUPLICATE,
            Fate::Failed => n::DELIVERY_FAILED,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Delivered {
    pub sent: notify::Sent,
    pub fates: Vec<Fate>,
}

impl Delivered {
    pub fn face(&self, ws: &[Warning]) -> Vec<(&'static str, Value)> {
        use galeed_cli::names as n;
        let rows = ws.iter().zip(&self.fates).map(|(w, f)| galeed_cli::cmd::with(w.face(), n::K_DELIVERY, Value::Str(f.word().to_string()))).collect();
        vec![(n::K_WARNINGS, Value::Int(ws.len() as u64)), (n::K_SENT, Value::Int(self.sent.sent as u64)), (n::K_DUPLICATES, Value::Int(self.sent.duplicates as u64)), (n::K_ROWS, Value::Arr(rows))]
    }
}

pub fn deliver(data: &Path, guild: &str, ws: &[Warning], to: &crate::platform::desk::Notifier) -> Result<Delivered, String> {
    let guild = roster::written_address(guild);
    let mut book = Book::read(data, &guild).ok_or_else(|| notify::NOTIFIED_FILE.to_string())?;
    let before = book.notified.clone();
    let said = notes(ws);
    let sent = notify::run_via(&mut book, &said, to);
    book.keep(data, &guild, &before)?;
    galeed::marks::mark(galeed::marks::Feature::G9);
    let mut seen: Vec<&str> = Vec::new();
    let fates = said
        .iter()
        .map(|note| {
            let k = note.key.as_str();
            let fate = if before.iter().any(|b| b == k) || seen.contains(&k) {
                Fate::Duplicate
            } else if book.notified.iter().any(|b| b == k) {
                Fate::Sent
            } else {
                Fate::Failed
            };
            seen.push(k);
            fate
        })
        .collect();
    Ok(Delivered { sent, fates })
}

#[derive(Clone, Debug, Default)]
pub struct Desk {
    pub days: String,
    pub near_days: String,
    pub rows: Vec<Warning>,
    pub last: Option<notify::Sent>,
    pub says: Option<String>,
    pub editing: bool,
}

#[cfg(test)]
mod delivery_tests {
    use super::*;
    use galeed_cli::names as n;

    #[test]
    fn each_warning_says_what_became_of_it_in_the_cards_order() {
        let data = std::env::temp_dir().join(format!("galeed-silence-fates-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let guild = "0x00000000000000000000000000000000000000a1";
        let w = |judge: &str, end: u64, days: Option<u64>| Warning { judge: judge.into(), case: format!("0x{}", "c1".repeat(32)), window_end: end, silent_days: days };
        let (a, b, c) = (w("0x00000000000000000000000000000000000000b1", 100, Some(9)), w("0x00000000000000000000000000000000000000b2", 200, None), w("0x00000000000000000000000000000000000000b3", 300, Some(4)));
        let ok = crate::platform::desk::Notifier::File(data.join("said.txt"));
        std::fs::create_dir_all(&data).unwrap();
        let rows = vec![a.clone(), b.clone(), a.clone()];
        let first = deliver(&data, guild, &rows, &ok).unwrap();
        assert_eq!(first.fates, vec![Fate::Sent, Fate::Sent, Fate::Duplicate], "同一条在一趟里第二行是重复");
        let face = Value::Obj(first.face(&rows).into_iter().map(|(k, v)| (k.to_string(), v)).collect());
        assert_eq!((face.get(n::K_WARNINGS), face.get(n::K_SENT), face.get(n::K_DUPLICATES)), (Some(&Value::Int(3)), Some(&Value::Int(2)), Some(&Value::Int(1))));
        let Some(Value::Arr(listed)) = face.get(n::K_ROWS) else { panic!("逐条:{face:?}") };
        assert_eq!(listed.len(), 3);
        assert_eq!(listed[1], galeed_cli::cmd::with(b.face(), n::K_DELIVERY, Value::Str(n::K_SENT.into())), "每一行即卡上那一行,带发了没有");
        assert_eq!(listed[1].get(key::SILENT), Some(&Value::Null), "沉默天数读不出照列一行");
        let again = deliver(&data, guild, &rows, &ok).unwrap();
        assert_eq!(again.fates, vec![Fate::Duplicate; 3], "说过的不再发");
        let broken = crate::platform::desk::Notifier::File(data.join("said.txt").join("x"));
        let third = deliver(&data, guild, &[a.clone(), c.clone()], &broken).unwrap();
        assert_eq!(third.fates, vec![Fate::Duplicate, Fate::Failed], "发不出去的具名为失败,下一趟再发");
        assert_eq!(third.face(&[a, c])[3].1.clone(), Value::Arr(vec![galeed_cli::cmd::with(w("0x00000000000000000000000000000000000000b1", 100, Some(9)).face(), n::K_DELIVERY, Value::Str(n::DELIVERY_DUPLICATE.into())), galeed_cli::cmd::with(w("0x00000000000000000000000000000000000000b3", 300, Some(4)).face(), n::K_DELIVERY, Value::Str(n::DELIVERY_FAILED.into()))]));
        let _ = std::fs::remove_dir_all(&data);
    }
}
