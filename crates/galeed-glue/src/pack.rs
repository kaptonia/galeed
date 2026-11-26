use crate::landing;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    Io(String, String),
    Occupied(String),
}

impl From<landing::Trouble> for Trouble {
    fn from(t: landing::Trouble) -> Trouble {
        match t {
            landing::Trouble::Occupied(p) => Trouble::Occupied(p),
            landing::Trouble::Io(p, w) => Trouble::Io(p, w),
        }
    }
}

impl Trouble {
    pub fn code(&self) -> &'static str {
        match self {
            Trouble::Io(..) => "E_IO",
            Trouble::Occupied(_) => "E_OCCUPIED",
        }
    }

    pub fn subject(&self) -> &str {
        match self {
            Trouble::Io(p, _) | Trouble::Occupied(p) => p.as_str(),
        }
    }
}

pub const R_OCCUPIED: &str = "export-occupied";
pub const R_UNWRITABLE: &str = "export-unwritable";

impl landing::Trouble {
    pub fn refusal(&self) -> &'static str {
        match self {
            landing::Trouble::Occupied(_) => R_OCCUPIED,
            landing::Trouble::Io(..) => R_UNWRITABLE,
        }
    }
}
