use galeed_ui::toast::{Act, Toasts, Tone};
use std::collections::VecDeque;
use std::path::PathBuf;

pub const READ_MIN: f64 = 2.0;

#[derive(Default)]
pub struct Toast {
    pub text: String,
    pub bad: bool,
    pub next: String,
    pub raw: String,
    pub landed: Option<PathBuf>,
    pub tone: Option<Tone>,
    said: VecDeque<(String, String, String, Tone, Vec<(String, Act)>)>,
    handed_at: Option<f64>,
}

impl Toast {
    pub fn say(&mut self, s: impl Into<String>) {
        self.put(s.into(), String::new(), String::new(), Tone::Note);
    }

    pub fn say_bad(&mut self, s: impl Into<String>, next: impl Into<String>, raw: impl Into<String>) {
        self.put(s.into(), next.into(), raw.into(), Tone::Bad);
    }

    pub fn say_alert(&mut self, s: impl Into<String>, next: impl Into<String>) {
        self.put(s.into(), next.into(), String::new(), Tone::Alert);
    }

    pub fn say_wait(&mut self, s: impl Into<String>, next: impl Into<String>, raw: impl Into<String>) {
        self.put(s.into(), next.into(), raw.into(), Tone::Alert);
    }

    pub fn say_landed(&mut self, head: &str, files: &[PathBuf]) {
        let Some(first) = files.first() else {
            return self.say(head.to_string());
        };
        let (text, raw) = crate::actions::landed_words(head, files);
        let key = (crate::lang::t(crate::lang::Key::LandedCopyPath).to_string(), Act::Copy(first.display().to_string()));
        self.put_keys(text, String::new(), raw, Tone::Note, vec![key]);
        self.landed = Some(first.clone());
    }

    fn put(&mut self, s: String, next: String, raw: String, tone: Tone) {
        self.put_keys(s, next, raw, tone, Vec::new());
        self.landed = None;
    }

    fn put_keys(&mut self, s: String, next: String, raw: String, tone: Tone, keys: Vec<(String, Act)>) {
        self.text = s.clone();
        self.bad = tone == Tone::Bad;
        self.next = next.clone();
        self.raw = raw.clone();
        self.tone = Some(tone);
        self.said.push_back((s, next, raw, tone, keys));
    }

    pub fn hand(&mut self, slot: &mut Toasts, now: f64) -> Option<f64> {
        if self.said.is_empty() {
            return None;
        }
        let stood = self.handed_at.map_or(f64::INFINITY, |at| now - at);
        if slot.live() > 0 && stood < READ_MIN {
            return Some(READ_MIN - stood);
        }
        let (s, next, raw, tone, keys) = self.said.pop_front().expect("checked above");
        slot.say_keys(s, &next, &raw, tone, now, keys);
        self.handed_at = Some(now);
        (!self.said.is_empty()).then_some(READ_MIN)
    }

    pub fn waiting(&self) -> usize {
        self.said.len()
    }
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_toasts.rs"]
mod tests;
