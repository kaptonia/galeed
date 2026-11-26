#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Main,
    Gate,
    Wizard,
}

impl Face {
    pub fn name(self) -> &'static str {
        match self {
            Face::Main => "main",
            Face::Gate => "gate",
            Face::Wizard => "wizard",
        }
    }

    pub fn of(name: &str) -> Option<Face> {
        [Face::Main, Face::Gate, Face::Wizard].into_iter().find(|f| f.name() == name)
    }

    pub fn interrupts(self) -> bool {
        match self {
            Face::Main => true,
            Face::Gate | Face::Wizard => false,
        }
    }
}
