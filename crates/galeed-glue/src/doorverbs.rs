#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flag {
    Value,
    File,
    Out,
    Place,
}

impl Flag {
    pub fn is_path(self) -> bool {
        !matches!(self, Flag::Value)
    }
}

use Flag::{File, Value};

pub const HOME: [(&str, &[(&str, Flag)]); 3] = [("init", &[("statement", File)]), ("annotation", &[("subject", Value), ("note-md", File)]), ("anchor", &[])];

pub fn names(row: &[(&'static str, Flag)]) -> Vec<&'static str> {
    row.iter().map(|(f, _)| *f).collect()
}

pub fn kind(verb: &str, flag: &str) -> Option<Flag> {
    HOME.iter().find(|(v, _)| *v == verb).and_then(|(_, fl)| fl.iter().find(|(f, _)| *f == flag)).map(|(_, k)| *k)
}

pub fn takes_address(_verb: &str, _flag: &str, _value: &str) -> bool {
    false
}

pub fn is_address(typed: &str) -> bool {
    match typed.trim().split_once("://") {
        Some((scheme, _)) => {
            let mut c = scheme.chars();
            c.next().is_some_and(|f| f.is_ascii_alphabetic()) && c.all(|x| x.is_ascii_alphanumeric() || matches!(x, '+' | '-' | '.'))
        }
        None => false,
    }
}
