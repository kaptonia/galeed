use std::sync::atomic::{AtomicU64, Ordering};

static TURN: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug)]
pub struct Picked<T> {
    path: String,
    turn: u64,
    said: Option<T>,
}

impl<T> Default for Picked<T> {
    fn default() -> Self {
        Picked { path: String::new(), turn: 0, said: None }
    }
}

impl<T> Picked<T> {
    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn chosen(&self) -> bool {
        !self.path.trim().is_empty()
    }

    pub fn concluded(&self) -> Option<&T> {
        self.said.as_ref()
    }

    pub fn pick(&mut self, path: String) {
        self.path = path;
        self.ask();
    }

    pub fn ask(&mut self) -> u64 {
        self.said = None;
        self.turn = TURN.fetch_add(1, Ordering::Relaxed);
        self.turn
    }

    pub fn land(&mut self, turn: u64, said: T) {
        if self.turn == turn {
            self.said = Some(said);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Picked;

    #[test]
    fn what_was_said_of_a_file_leaves_with_that_file() {
        let mut p: Picked<&str> = Picked::default();
        p.pick("a.json".into());
        let a = p.ask();
        p.land(a, "a holds");
        assert_eq!((p.path(), p.concluded()), ("a.json", Some(&"a holds")));
        p.pick("b.json".into());
        assert_eq!((p.path(), p.concluded()), ("b.json", None), "victim: one who picks another file and reads the last one's conclusion as the new file's");
        p.land(a, "a holds");
        assert_eq!(p.concluded(), None, "a reading that lands after the file was changed is not said of the new one");
        let b = p.ask();
        p.land(b, "b holds");
        p.pick("b.json".into());
        assert_eq!(p.concluded(), None, "the same path picked again may hold other bytes");
        let c = p.ask();
        p.land(c, "c");
        p.pick(String::new());
        assert_eq!((p.chosen(), p.concluded()), (false, None), "cleared with its file");
    }
}
