use crate::settled::{named, Keep};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub use zikaron_anchor::action::*;

const INDEXES: &str = "galeed:log-indexes";
const UNHURRIED: &str = "galeed:unhurried";

pub fn open(keeper: Option<Arc<dyn Keep>>) -> Opened {
    crate::here();
    zikaron_anchor::action::open(keeper.map(named))
}

pub fn open_again() -> Opened {
    crate::here();
    zikaron_anchor::action::open(zikaron_anchor::action::keeper())
}

pub fn open_behind(keeper: Option<Arc<dyn Keep>>) -> Opened {
    crate::here();
    let table = zikaron_anchor::action::heard_from(INDEXES);
    let opened = zikaron_anchor::action::open_behind(keeper.map(named));
    if let Some(t) = table {
        zikaron_anchor::action::heard(INDEXES, &t);
    }
    opened
}

pub fn fresh(keeper: Option<Arc<dyn Keep>>) -> Action {
    crate::here();
    zikaron_anchor::action::fresh(keeper.map(named))
}

pub fn keep_in(keeper: Arc<dyn Keep>) {
    zikaron_anchor::action::keep_in(named(keeper));
}

pub fn keep_judged_in(keeper: Arc<dyn Keep>) {
    zikaron_anchor::action::keep_judged_in(named(keeper));
}

type Row = (u64, String);

fn spelled(nodes: &[Row], seeded: &[Row]) -> String {
    nodes.iter().map(|r| format!("{} {} {}\n", u8::from(seeded.contains(r)), r.0, r.1)).collect()
}

fn read_back(table: &str) -> (Vec<Row>, Vec<Row>) {
    let mut nodes = Vec::new();
    let mut seeded = Vec::new();
    for line in table.lines() {
        let mut cells = line.splitn(3, ' ');
        let (Some(mark), Some(chain), Some(node)) = (cells.next(), cells.next().and_then(|c| c.parse().ok()), cells.next()) else { continue };
        let row = (chain, node.to_string());
        if mark == "1" {
            seeded.push(row.clone());
        }
        nodes.push(row);
    }
    (nodes, seeded)
}

pub fn read_logs_at(x: LogIndexes) {
    zikaron_anchor::action::heard(INDEXES, &spelled(&x.nodes, &x.seeded));
    zikaron_anchor::action::read_logs_at(x);
}

pub fn read_logs_also(x: LogIndexes) {
    let (mut nodes, mut seeded) = zikaron_anchor::action::heard_from(INDEXES).filter(|_| reads_logs_set()).map(|t| read_back(&t)).unwrap_or_default();
    for n in x.nodes {
        if !nodes.contains(&n) {
            if x.seeded.contains(&n) {
                seeded.push(n.clone());
            }
            nodes.push(n);
        }
    }
    read_logs_at(LogIndexes { nodes, seeded, open: x.open });
}

const TO_THE_END: Duration = Duration::from_secs(86_400);

static TURN: Mutex<()> = Mutex::new(());

#[must_use]
pub struct Unhurried(());

fn grace_now() -> Option<Duration> {
    let d = crate::endpoints::grace_after(Duration::ZERO);
    (d != crate::endpoints::GRACE_LEAST).then_some(d)
}

fn within_reads() -> (u32, Option<Duration>) {
    let held = zikaron_anchor::action::heard_from(UNHURRIED).unwrap_or_default();
    let mut cells = held.split(' ');
    let n = cells.next().and_then(|n| n.parse().ok()).unwrap_or(0);
    (n, cells.next().and_then(|m| m.parse().ok()).map(Duration::from_millis))
}

fn note_reads(n: u32, before: Option<Duration>) {
    let before = before.map(|d| d.as_millis().to_string()).unwrap_or_default();
    zikaron_anchor::action::heard(UNHURRIED, &format!("{n} {before}"));
}

thread_local! {
    static OUTSIDE: std::cell::RefCell<Vec<Option<Duration>>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub fn unhurried() -> Unhurried {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    if zikaron_anchor::action::current().is_none() {
        OUTSIDE.with(|o| o.borrow_mut().push(grace_now()));
    } else {
        match within_reads() {
            (0, _) => note_reads(1, grace_now()),
            (n, before) => note_reads(n + 1, before),
        }
    }
    crate::endpoints::set_grace(Some(TO_THE_END));
    Unhurried(())
}

impl Drop for Unhurried {
    fn drop(&mut self) {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        if zikaron_anchor::action::current().is_none() {
            crate::endpoints::set_grace(OUTSIDE.with(|o| o.borrow_mut().pop()).flatten());
            return;
        }
        match within_reads() {
            (n, before) if n <= 1 => {
                note_reads(0, None);
                crate::endpoints::set_grace(before);
            }
            (n, before) => note_reads(n - 1, before),
        }
    }
}
