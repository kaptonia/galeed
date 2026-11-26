use galeed::hexform;
use galeed::json::Value;

pub const UNRESOLVED: &str = "unresolved";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Current {
    Unresolved,
    Key(String),
}

impl Current {
    pub fn parse(s: &str) -> Option<Current> {
        if s == UNRESOLVED {
            Some(Current::Unresolved)
        } else if hexform::is_hex20(s) {
            Some(Current::Key(s.to_string()))
        } else {
            None
        }
    }

    pub fn key(&self) -> Option<&str> {
        match self {
            Current::Unresolved => None,
            Current::Key(k) => Some(k),
        }
    }

    pub fn value(&self) -> Value {
        Value::Str(self.key().unwrap_or(UNRESOLVED).to_string())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Against {
    Unresolved,
    Mismatch,
    Holds,
}

pub fn against(verifier: &str, current: &Current) -> Against {
    match current.key() {
        None => Against::Unresolved,
        Some(k) if verifier == k => Against::Holds,
        Some(_) => Against::Mismatch,
    }
}

