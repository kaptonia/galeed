use crate::doorcheck::{self, Checked, Owned};

pub const R_KITS_UNREADABLE: &str = "picked-folder-unreadable";

#[derive(Clone, Debug)]
pub struct Form {
    pub open: bool,
    pub intake: usize,
    pub payload: String,
    pub file: String,
    pub said: Option<&'static str>,
    pub judge: String,
    pub judge_from: &'static str,
    pub contract: String,
    pub kits: String,
    pub kits_unread: bool,
    pub candidates: Vec<String>,
    pub endpoint: String,
    pub registry: String,
    pub start: String,
    pub bench: bool,
    pub own_clock: bool,
    pub record: Option<(String, Vec<u8>)>,
    pub sent: Option<Owned>,
    pub checked: Option<Checked>,
    pub home: Vec<(u64, String, String, String)>,
}

impl Default for Form {
    fn default() -> Form {
        let row = &crate::deploy::KNOWN[0];
        Form {
            open: false,
            intake: INTAKE_PASTE,
            payload: String::new(),
            file: String::new(),
            said: None,
            judge: String::new(),
            judge_from: doorcheck::FROM_TYPED,
            contract: String::new(),
            kits: String::new(),
            kits_unread: false,
            candidates: Vec::new(),
            endpoint: row.nodes.join(crate::endpoints::SEP),
            registry: row.registry.to_string(),
            start: row.from_block.to_string(),
            bench: false,
            own_clock: false,
            record: None,
            sent: None,
            checked: None,
            home: Vec::new(),
        }
    }
}

pub const INTAKE_PASTE: usize = 0;
