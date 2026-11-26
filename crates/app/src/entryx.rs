use crate::fault::{Fault, Known};
use crate::key::Secret;
use galeed::entry as k1;
use galeed::json::Value;

pub const NOTE_MD: &str = "note_md";

pub const HISTORY: &str = "history";

pub struct Sealed {
    pub bytes: Vec<u8>,
    pub id: String,
}

pub fn seal(
    secret: &Secret,
    entry_type: &str,
    seq: u64,
    prev: Option<&str>,
    body: Value,
) -> Result<Sealed, Fault> {
    let author = secret
        .address()
        .ok_or_else(|| Fault::known(Known::KeyMalformed, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::Tail013).to_string())))?
        .hex();
    let bytes = galeed::envelope::assemble(&author, entry_type, seq, prev, body, |unsigned| crate::sign::sign_entry(secret, unsigned))?.map_err(Fault::entry_refused)?;
    k1::check(&bytes).map_err(Fault::entry_refused)?;
    let id = galeed::hexform::encode(&k1::entry_id(&bytes));
    Ok(Sealed { bytes, id })
}

pub fn genesis(secret: &Secret, statement_md: &str) -> Result<Sealed, Fault> {
    seal(
        secret,
        galeed::tokens::EntryType::Genesis.as_str(),
        0,
        None,
        Value::Obj(vec![("statement_md".to_string(), Value::Str(statement_md.to_string()))]),
    )
}
