#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Chore {
    Audit,
    Remind,
    Duty,
    Draw,
    Post,
}

impl Chore {
    pub const ALL: [Chore; 5] = [Chore::Audit, Chore::Duty, Chore::Remind, Chore::Draw, Chore::Post];

    pub fn name(self) -> &'static str {
        match self {
            Chore::Audit => "self-audit",
            Chore::Remind => "reminders",
            Chore::Duty => "duty-refresh",
            Chore::Draw => "guild-draw",
            Chore::Post => "case-post",
        }
    }
}

pub const REMIND_EVERY: u64 = 60;

pub const POST_EVERY: u64 = 60;

pub const DRAW_EVERY: u64 = galeed_cli::chain::ROWS[0].slot_secs;

pub const DRAW_FLOOR: u64 = 2;

pub const CASES_EVERY: u64 = 30;

pub fn draw_every(chain: u64, kept: Option<galeed_chain::chaintime::Interval>, first: u64, waiting: bool) -> u64 {
    let block = match galeed_cli::chain::row(chain) {
        Some(r) => r.slot_secs.max(DRAW_FLOOR),
        None => kept.filter(|i| !i.fallback && i.secs > 0).map_or_else(|| galeed_cli::chain::slot_secs(first), |i| i.secs),
    };
    if waiting { block } else { block.max(DRAW_EVERY) }
}

pub fn draws_due(chains: &[u64], last: &[(u64, u64)], now: u64, every: impl Fn(u64) -> u64) -> Vec<u64> {
    chains.iter().copied().filter(|c| last.iter().find(|(x, _)| x == c).is_none_or(|(_, at)| *at == 0 || now.saturating_sub(*at) >= every(*c))).collect()
}

pub const WITHDRAW_PREFIX: &str = "withdraw:";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub chain: u64,
    pub at: galeed_venue::read::SeatedAt,
    pub missed: u32,
}

pub const WANTED_TRIES: u32 = 10;

#[derive(Clone, Debug, Default)]
pub struct Background {
    pub held: Vec<Chore>,
    pub caught: Vec<Chore>,
    pub last_remind: u64,
    pub last_draw: u64,
    pub last_post: u64,
    pub last_draws: Vec<(u64, u64)>,
    pub draws_waiting: Vec<u64>,
    pub cases_through: Vec<(u64, u64)>,
    pub last_watch: Option<u64>,
    pub draw_known: Vec<(u64, crate::panel::Known)>,
    pub cases_wanted: Vec<Wanted>,
    pub last_cases: u64,
    pub draw_chains: Option<(u64, Vec<u64>)>,
    pub sent: usize,
    pub pushed: u64,
    pub offers_seen: Option<(u64, usize, usize, usize)>,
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
