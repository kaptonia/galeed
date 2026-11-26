use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

static ROOTS: Mutex<Option<HashMap<(PathBuf, String), String>>> = Mutex::new(None);

pub fn root_of(data: &Path, key: &str) -> String {
    let k = (data.to_path_buf(), key.to_ascii_lowercase());
    if let Ok(mut g) = ROOTS.lock() {
        if let Some(r) = g.get_or_insert_with(HashMap::new).get(&k) {
            return r.clone();
        }
    }
    let root = galeed_cli::ledger::account_root(data, &k.1);
    if let Ok(mut g) = ROOTS.lock() {
        g.get_or_insert_with(HashMap::new).insert(k, root.clone());
    }
    root
}


pub fn forget() {
    if let Ok(mut g) = ROOTS.lock() {
        *g = None;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signer {
    key: String,
    account: String,
    held: Option<Held>,
}

#[derive(Clone)]
pub struct Held(std::sync::Arc<galeed::cryptox::Privkey>);

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Held(..)")
    }
}

impl PartialEq for Held {
    fn eq(&self, other: &Held) -> bool {
        self.0.address() == other.0.address()
    }
}

impl Eq for Held {}

impl Held {
    pub fn key(&self) -> Option<galeed::cryptox::Privkey> {
        galeed::cryptox::Privkey::from_bytes(self.0.bytes())
    }
}

impl Signer {
    pub fn of(data: &Path, key: &str) -> Signer {
        Signer { key: key.to_ascii_lowercase(), account: root_of(data, key), held: None }
    }

    pub fn held(data: &Path, secret: &[u8; 32]) -> Option<Signer> {
        let key = galeed::cryptox::Privkey::from_bytes(secret)?;
        let address = galeed::hexform::encode(&key.address());
        Some(Signer { held: Some(Held(std::sync::Arc::new(key))), ..Signer::of(data, &address) })
    }

    pub fn again(&self, data: &Path) -> Signer {
        Signer { account: root_of(data, &self.key), ..self.clone() }
    }

    pub fn handed(&self) -> Option<&Held> {
        self.held.as_ref()
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn account(&self) -> &str {
        &self.account
    }
}
