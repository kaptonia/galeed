use crate::lang::Key;
use crate::quality::Board;
use crate::roster::{self, Sent};
use galeed::json::Value;
use std::path::{Path, PathBuf};

pub const DIR: &str = galeed_store::places::fixed::SEAT_REPORTS;
pub const EXT: &str = "md";

pub mod key {
    pub const HASH: &str = "hash";
    pub const FILE: &str = "file";
    pub const BYTES: &str = "bytes";
    pub const FORM: &str = "form";
}

pub fn compose(guild: &str, at: u64, board: &Board, words: &str) -> String {
    let t = crate::lang::t;
    let mut out = String::new();
    out.push_str(&format!("# {} · {} · {}\n\n", t(Key::SeatreportTitle), roster::written_address(guild), crate::clock::paper_text(at, crate::clock::Zone::Utc)));
    out.push_str(&snapshot(board));
    out.push('\n');
    out.push_str(words.replace("\r\n", "\n").trim_end());
    out.push('\n');
    out
}


fn snapshot(b: &Board) -> String {
    let t = crate::lang::t;
    let labels = b.labels.iter().map(|(l, c)| format!("{} {c}", crate::lang::Key::of_board_label(l).map_or_else(|| l.to_string(), |k| t(k).to_string()))).collect::<Vec<_>>().join(", ");
    let verifiers = b.verifiers.iter().map(|(a, c)| format!("{a} {}", c.map_or_else(|| "—".to_string(), |n| n.to_string()))).collect::<Vec<_>>().join(", ");
    let rows = [
        (t(Key::WizardStepSeat), b.seats.to_string()),
        (t(Key::PageAudit), labels),
        (t(Key::BoardLapses), [b.lapses.to_string(), b.lapses_note()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")),
        (t(Key::BoardNear), b.near.map_or_else(|| "—".to_string(), |n| n.to_string())),
        (t(Key::BoardSuccessions), b.successions.map_or_else(|| "—".to_string(), |n| n.to_string())),
        (t(Key::BoardComplaints), format!("{} / {}", b.complaints.0, b.complaints.1)),
        (t(Key::BoardVerifiers), verifiers),
    ];
    rows.iter().map(|(k, v)| format!("- {k}: {v}\n")).collect()
}

pub fn report_hash(bytes: &[u8]) -> [u8; 32] {
    carried_hash(bytes)
}

fn carried_hash(bytes: &[u8]) -> [u8; 32] {
    galeed_chain::send::hashes_of(&[bytes.to_vec()])[0]
}


fn dir(data: &Path, guild: &str) -> Option<PathBuf> {
    galeed_store::places::papers_dir(data, &roster::written_address(guild)).map(|p| p.join(DIR))
}

pub fn save(data: &Path, guild: &str, text: &str) -> Result<(String, String), String> {
    let bytes = text.as_bytes();
    let hash = galeed::hexform::encode(&report_hash(bytes));
    let d = dir(data, guild).ok_or_else(|| guild.to_string())?;
    galeed_store::local::create_dir_all(&d).map_err(|e| e.to_string())?;
    let leaf = format!("{}.{EXT}", hash.trim_start_matches("0x"));
    galeed_store::local::write(&d.join(&leaf), bytes).map_err(|e| e.to_string())?;
    galeed::marks::mark(galeed::marks::Feature::G12);
    Ok((hash, format!("{DIR}/{leaf}")))
}

pub fn saved_path(data: &Path, guild: &str, file: &str) -> Result<std::path::PathBuf, String> {
    let d = dir(data, guild).ok_or_else(|| guild.to_string())?;
    let leaf = Path::new(file).file_name().ok_or_else(|| crate::publish::SHAPE.to_string())?;
    Ok(d.join(leaf))
}

#[allow(clippy::too_many_arguments)]
pub fn send(data: &Path, guild: &str, key: &galeed::cryptox::Privkey, line: &crate::publish::Line, chain: u64, registry: &str, file: &str) -> Result<Sent, Value> {
    let at = saved_path(data, guild, file).map_err(|why| roster::refused(&why))?;
    let bytes = galeed_store::local::read(&at).map_err(|e| roster::refused(&e.to_string()))?;
    let named = at.file_stem().and_then(|x| x.to_str()).unwrap_or_default().to_string();
    if galeed::hexform::encode(&carried_hash(&bytes)).trim_start_matches("0x") != named {
        return Err(roster::refused(R_REPORT_CHANGED));
    }
    let sent = roster::anchor_carried(data, guild, key, line, chain, registry, carried(bytes))?;
    galeed::marks::mark(galeed::marks::Feature::G12);
    Ok(sent)
}

fn carried(report: Vec<u8>) -> Vec<u8> {
    report
}


pub const R_REPORT_CHANGED: &str = "seat-report-changed";

#[derive(Clone, Debug, Default)]
pub struct Desk {
    pub words: String,
    pub draft: String,
    pub saved: Option<(String, String)>,
    pub confirming: bool,
    pub says: Option<String>,
}
