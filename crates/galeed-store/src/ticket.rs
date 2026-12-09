use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

std::thread_local! {
    static TICKET: std::cell::RefCell<Option<(u64, Arc<AtomicU64>)>> = const { std::cell::RefCell::new(None) };
}

pub const R_TICKET_VOID: &str = "ticket-void";

pub fn hold(ticket: Option<(u64, Arc<AtomicU64>)>) {
    TICKET.with(|t| *t.borrow_mut() = ticket);
}

pub fn is_void() -> bool {
    TICKET.with(|t| t.borrow().as_ref().map(|(at, now)| *at != now.load(Ordering::SeqCst)).unwrap_or(false))
}

pub fn aside<T>(f: impl FnOnce() -> T) -> T {
    struct Back(Option<(u64, Arc<AtomicU64>)>);
    impl Drop for Back {
        fn drop(&mut self) {
            let held = self.0.take();
            TICKET.with(|t| *t.borrow_mut() = held);
        }
    }
    let _back = Back(TICKET.with(|t| t.borrow_mut().take()));
    f()
}

pub fn void_error(at: &std::path::Path) -> std::io::Error {
    std::io::Error::other(format!("{R_TICKET_VOID}: {}", at.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ticket_is_void_only_once_its_epoch_has_moved() {
        assert!(!is_void(), "没有票的线程从不作废");
        let now = Arc::new(AtomicU64::new(3));
        hold(Some((3, now.clone())));
        assert!(!is_void());
        now.store(4, Ordering::SeqCst);
        assert!(is_void());
        hold(None);
        assert!(!is_void());
    }

    #[test]
    fn a_ticket_set_aside_holds_again_after_and_after_a_panic() {
        let now = Arc::new(AtomicU64::new(3));
        hold(Some((3, now.clone())));
        now.store(4, Ordering::SeqCst);
        assert!(aside(|| !is_void()), "set aside, nothing is void");
        assert!(is_void(), "held again after");
        assert!(std::panic::catch_unwind(|| aside(|| -> () { panic!("inside") })).is_err());
        assert!(is_void(), "held again after a panic inside");
        hold(None);
    }
}
