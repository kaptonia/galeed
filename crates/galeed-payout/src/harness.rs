use crate::answer;
use crate::doc::{self, m, Share};
use crate::law::{self, Seat, Split, Verdict};
use crate::num;
use crate::publisher::{Dated, Publisher};
use galeed::audit;
use galeed::hexform;
use galeed::json::{self, Value};
use galeed_roster::harness as roster;
use std::ffi::OsString;
use std::io::Read;

pub const CMD_READ_DOC: &str = "read-doc";
pub const CMD_READ_BODY: &str = "read-body";
pub const CMD_VERDICT: &str = "verdict";
pub const CMD_OVERALL: &str = "overall";

pub const F_CHAIN: &str = "chain";
pub const F_PUBLISHER: &str = "publisher";
pub const F_JUDGE: &str = "judge";
pub const F_LOGS: &str = "logs";
pub const F_SEAT: &str = "seat";
pub const F_SPLIT: &str = "split";
pub const F_BLOCK_TIMESTAMP: &str = "blockTimestamp";
pub const F_CONTRACT: &str = "contract";
pub const F_CODE_HASH: &str = "codeHash";
pub const F_AMANAH_HASH: &str = "amanahHash";
pub const F_PARTIES: &str = "parties";
pub const F_STANDBY: &str = "standbyCredited";
pub const F_RULING: &str = "rulingCredited";
pub const F_ACCEPTED: &str = "accepted";
pub const F_OTHERS: &str = "others";
pub const F_TERMS: &str = "terms";
pub const F_FIXED: &str = "fixed";

#[derive(Debug, PartialEq, Eq)]
pub struct Misuse(pub String);

fn misuse<T>(why: impl Into<String>) -> Result<T, Misuse> {
    Err(Misuse(why.into()))
}

fn read_value(a: &OsString) -> Result<Value, Misuse> {
    let name = a.to_string_lossy();
    let mut b = Vec::new();
    std::fs::File::open(a).and_then(|f| f.take(roster::FILE_BOUND + 1).read_to_end(&mut b)).map_err(|e| Misuse(format!("cannot read {name}: {e}")))?;
    if b.len() as u64 > roster::FILE_BOUND {
        return misuse(format!("{name} is above the sixteen-mebibyte bound"));
    }
    json::read_open(&b).ok_or_else(|| Misuse(format!("{name} is not readable by the reader")))
}

fn text(v: &Value, k: &str, form: fn(&str) -> bool) -> Option<String> {
    v.get(k)?.as_str().filter(|s| form(s)).map(str::to_string)
}

fn or_null<T>(v: &Value, k: &str, read: impl Fn(&Value) -> Option<T>) -> Option<Option<T>> {
    match v.get(k)? {
        Value::Null => Some(None),
        x => read(x).map(Some),
    }
}

fn logs(v: &Value) -> Option<Dated> {
    let logs = roster::logs_of(v)?;
    let times = v.get(roster::F_PUBLICATIONS)?.as_arr()?.iter().map(|p| Some(((p.get(roster::F_BLOCK_NUMBER)?.as_int()?, p.get(roster::F_LOG_INDEX)?.as_int()?), p.get(F_BLOCK_TIMESTAMP)?.as_int()?))).collect::<Option<_>>()?;
    Some(Dated { logs, times })
}

pub fn seat(v: &Value) -> Option<Seat> {
    let ints = |k: &str| v.get(k)?.as_arr()?.iter().map(Value::as_int).collect::<Option<Vec<u64>>>();
    let hex20 = |x: &Value| x.as_str().filter(|s| hexform::is_hex20(s)).map(str::to_string);
    Some(Seat {
        contract: text(v, F_CONTRACT, hexform::is_hex20)?,
        code_hash: text(v, F_CODE_HASH, hexform::is_hex32)?,
        judge: text(v, F_JUDGE, hexform::is_hex20)?,
        amanah_hash: text(v, F_AMANAH_HASH, hexform::is_hex32)?,
        parties: v.get(F_PARTIES)?.as_arr()?.iter().map(hex20).collect::<Option<_>>()?,
        standby_credited: text(v, F_STANDBY, num::is_uint)?,
        ruling_credited: text(v, F_RULING, num::is_uint)?,
        block_number: v.get(roster::F_BLOCK_NUMBER)?.as_int()?,
        block_timestamp: v.get(F_BLOCK_TIMESTAMP)?.as_int()?,
        accepted: v.get(F_ACCEPTED)?.as_int()?,
        payout: or_null(v, m::PAYOUT, hex20)?,
        others: ints(F_OTHERS)?,
    })
}

pub fn split(v: &Value) -> Option<Split> {
    let row = |r: &Value| Some(Share { payee: text(r, m::PAYEE, hexform::is_hex20)?, bps: r.get(m::BPS)?.as_int()? });
    Some(Split {
        code_hash: or_null(v, F_CODE_HASH, |x| x.as_str().filter(|s| hexform::is_hex32(s)).map(str::to_string))?,
        fixed: or_null(v, F_TERMS, |t| t.get(F_FIXED)?.as_arr()?.iter().map(row).collect())?,
    })
}

pub fn verdict(input: &Value) -> Option<Value> {
    input.as_obj()?;
    let chain = input.get(F_CHAIN)?.as_int()?;
    let publisher = input.get(F_PUBLISHER)?;
    let logs = logs(input.get(F_LOGS)?)?;
    let seat = seat(input.get(F_SEAT)?)?;
    let split = split(input.get(F_SPLIT)?)?;
    let publisher = match (publisher.get(m::GUILD), publisher.get(F_JUDGE)) {
        (Some(_), None) => Publisher::guild(&logs, &text(publisher, m::GUILD, hexform::is_hex20)?, chain),
        (None, Some(judge)) => match audit::read_input(judge) {
            Some(i) => Publisher::judge(&logs, &i, chain),
            None => return Some(audit::no_label()),
        },
        _ => return None,
    };
    Some(answer::verdict(&law::verdict(&publisher, &seat, &split)))
}

pub fn run(args: &[OsString]) -> Result<Value, Misuse> {
    let cmd = args.first().and_then(|a| a.to_str());
    match (cmd, args.get(1..).unwrap_or_default()) {
        (Some(CMD_READ_DOC), [file]) => {
            let p = roster::publication_of(&read_value(file)?).ok_or_else(|| Misuse("the publication is outside its form".into()))?;
            Ok(answer::document(&doc::read_document(&p)))
        }
        (Some(CMD_READ_BODY), [file]) => {
            let v = read_value(file)?;
            if v.is_obj() { Ok(answer::body(&doc::read_body(&v))) } else { misuse("the body's root is not an object") }
        }
        (Some(CMD_VERDICT), [file]) => verdict(&read_value(file)?).ok_or_else(|| Misuse("the input is no payout input".into())),
        (Some(CMD_OVERALL), [file]) => {
            let v = read_value(file)?;
            let words: Option<Vec<Verdict>> = v.as_arr().and_then(|a| a.iter().map(|w| w.as_str().and_then(Verdict::of_word)).collect());
            words.map(|w| answer::overall(law::overall(w))).ok_or_else(|| Misuse("the file is not an array of verdict words".into()))
        }
        _ => misuse("usage: gpo {read-doc|read-body|verdict|overall} <file>"),
    }
}
