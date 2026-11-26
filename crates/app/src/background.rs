#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Chore {
    Audit,
    Remind,
    Duty,
    Draw,
}

impl Chore {
    pub const ALL: [Chore; 4] = [Chore::Audit, Chore::Duty, Chore::Remind, Chore::Draw];

    pub fn name(self) -> &'static str {
        match self {
            Chore::Audit => "self-audit",
            Chore::Remind => "reminders",
            Chore::Duty => "duty-refresh",
            Chore::Draw => "guild-draw",
        }
    }
}

pub const REMIND_EVERY: u64 = 60;

pub const DRAW_EVERY: u64 = galeed_cli::chain::ROWS[0].slot_secs;

pub const WITHDRAW_PREFIX: &str = "withdraw:";

#[derive(Clone, Debug, Default)]
pub struct Background {
    pub held: Vec<Chore>,
    pub caught: Vec<Chore>,
    pub last_remind: u64,
    pub last_draw: u64,
    pub sent: usize,
}

impl Background {
    pub fn hold_all(&mut self) {
        for c in Chore::ALL {
            if !self.held.contains(&c) {
                self.held.push(c);
            }
        }
    }
}

pub fn names(list: &[Chore]) -> Vec<&'static str> {
    list.iter().map(|c| c.name()).collect()
}
