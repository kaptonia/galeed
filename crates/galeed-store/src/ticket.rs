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
}
