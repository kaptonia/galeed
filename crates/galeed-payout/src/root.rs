use galeed::envelope;
use galeed::hexform;
use galeed::json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trail {
    pub root: String,
    pub entries: Vec<(String, Vec<u8>)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stopped<E> {
    Missing(String),
    Unread(String, E),
}

pub fn walk<E>(covenant: &str, mut bytes_of: impl FnMut(&str) -> Result<Option<Vec<u8>>, E>) -> Result<Trail, Stopped<E>> {
    let mut at = covenant.to_string();
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    loop {
        let bytes = bytes_of(&at).map_err(|e| Stopped::Unread(at.clone(), e))?.ok_or_else(|| Stopped::Missing(at.clone()))?;
        let read = envelope::accept(&bytes).ok().filter(|e| hexform::encode(&e.entry_id) == at).ok_or_else(|| Stopped::Missing(at.clone()))?;
        entries.push((at.clone(), bytes));
        match read.value.get(envelope::KEYS[4]).and_then(Value::as_str) {
            Some(prev) => at = prev.to_string(),
            None => {
                let root = read.value.get(envelope::KEY_JUDGE).and_then(Value::as_str).unwrap_or_default().to_string();
                return Ok(Trail { root, entries });
            }
        }
    }
}
