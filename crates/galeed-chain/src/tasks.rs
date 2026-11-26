use crate::errors::ChainError;
use galeed::json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Started { round: u64 },
    Done { round: u64, reading: String },
    Skipped { round: u64, why: &'static str },
    StatusLine { key: String, tail: String },
}

pub const IN_FLIGHT: &str = "round-in-flight";

impl Outcome {
    pub fn status_line(e: &ChainError) -> Outcome {
        Outcome::StatusLine { key: e.said().0.to_string(), tail: e.tail() }
    }

    pub fn face(&self) -> Value {
        let m = match self {
            Outcome::Started { round } => vec![("outcome".to_string(), Value::Str("started".into())), ("round".to_string(), Value::Int(*round))],
            Outcome::Done { round, reading } => vec![
                ("outcome".to_string(), Value::Str("done".into())),
                ("round".to_string(), Value::Int(*round)),
                ("reading".to_string(), Value::Str(reading.clone())),
            ],
            Outcome::Skipped { round, why } => vec![
                ("outcome".to_string(), Value::Str("skipped".into())),
                ("round".to_string(), Value::Int(*round)),
                ("why".to_string(), Value::Str((*why).to_string())),
            ],
            Outcome::StatusLine { key, tail } => vec![
                ("outcome".to_string(), Value::Str("status-line".into())),
                ("key".to_string(), Value::Str(key.clone())),
                ("tail".to_string(), Value::Str(tail.clone())),
            ],
        };
        Value::Obj(m)
    }
}

pub enum Round {
    Started(JoinHandle<()>),
    Skipped,
}

impl Round {
    pub fn started(&self) -> bool {
        matches!(self, Round::Started(_))
    }
}

pub struct Tasks {
    tx: Sender<Outcome>,
    rx: Receiver<Outcome>,
    in_flight: Arc<AtomicBool>,
    next: u64,
}

impl Default for Tasks {
    fn default() -> Tasks {
        Tasks::new()
    }
}

impl Tasks {
    pub fn new() -> Tasks {
        let (tx, rx) = mpsc::channel();
        Tasks { tx, rx, in_flight: Arc::new(AtomicBool::new(false)), next: 0 }
    }

    pub fn poll_round<F>(&mut self, work: F) -> Round
    where
        F: FnOnce(u64) -> Outcome + Send + 'static,
    {
        self.next += 1;
        let round = self.next;
        if self.in_flight.swap(true, Ordering::SeqCst) {
            let _ = self.tx.send(Outcome::Skipped { round, why: IN_FLIGHT });
            return Round::Skipped;
        }
        self.spawn(round, work)
    }


    fn spawn<F>(&self, round: u64, work: F) -> Round
    where
        F: FnOnce(u64) -> Outcome + Send + 'static,
    {
        let _ = self.tx.send(Outcome::Started { round });
        let tx = self.tx.clone();
        let flag = Arc::clone(&self.in_flight);
        let h = std::thread::spawn(move || {
            let out = work(round);
            let _ = tx.send(out);
            flag.store(false, Ordering::SeqCst);
        });
        Round::Started(h)
    }

    pub fn drain(&self) -> Vec<Outcome> {
        let mut out = Vec::new();
        while let Ok(o) = self.rx.try_recv() {
            out.push(o);
        }
        out
    }

    pub fn in_flight(&self) -> bool {
        self.in_flight.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_round_is_turned_away_while_the_first_is_in_flight() {
        let mut t = Tasks::new();
        let (gate_tx, gate_rx) = mpsc::channel::<()>();
        let first = t.poll_round(move |round| {
            let _ = gate_rx.recv();
            Outcome::Done { round, reading: "agreed".into() }
        });
        assert!(first.started());
        assert!(!t.poll_round(|round| Outcome::Done { round, reading: "agreed".into() }).started(), "在飞时不起第二轮");
        let _ = gate_tx.send(());
        if let Round::Started(h) = first {
            h.join().unwrap();
        }
        assert!(!t.in_flight());
        let outs = t.drain();
        assert_eq!(outs[0], Outcome::Started { round: 1 });
        assert_eq!(outs[1], Outcome::Skipped { round: 2, why: IN_FLIGHT });
        assert_eq!(outs[2], Outcome::Done { round: 1, reading: "agreed".into() });
    }

    #[test]
    fn drain_never_waits() {
        let t = Tasks::new();
        assert!(t.drain().is_empty(), "没消息就是空,不阻塞");
    }
}
