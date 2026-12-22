use crate::lang::Key;

pub fn reader_chains_line(rc: &galeed_cli::v4::ReaderChains) -> Option<String> {
    if rc.unread.is_empty() {
        return None;
    }
    let read: Vec<u64> = rc.read.iter().copied().collect();
    let unread: Vec<u64> = rc.unread.keys().copied().collect();
    let off = crate::lang_own::fill_chain(crate::lang::Key::AuditChainsOff, &crate::moves::chain_names(&unread));
    Some(if read.is_empty() { off } else { format!("{} · {off}", crate::lang_own::fill_chain(crate::lang::Key::AuditChainsRead, &crate::moves::chain_names(&read))) })
}

pub const NEXT_ANY: Key = Key::ToastNext;
