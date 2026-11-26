use app::desk_task::{hold_ticket, new_epoch, start_named, ticket};

#[test]
fn a_ticket_is_void_once_the_epoch_moves() {
    let (home, other) = (std::path::PathBuf::from("/ticket-home"), std::path::PathBuf::from("/ticket-other"));
    let (t, o) = (ticket(&home), ticket(&other));
    let h = start_named("ticket", move || {
        hold_ticket(Some(t));
        let before = galeed_store::ticket::is_void();
        new_epoch(&other);
        let after_other = galeed_store::ticket::is_void();
        new_epoch(&home);
        (before, after_other, galeed_store::ticket::is_void())
    });
    assert_eq!(h.unwrap().join().unwrap(), (false, false, true), "只有本家换代才作废;别家换代不碰");
    drop(o);
}

#[test]
fn only_work_that_follows_the_source_holds_a_ticket() {
    use app::desk_task::{Kind, Read};
    assert!(!Kind::Signed.follows_source() && !Kind::Desk.follows_source());
    for r in [Read::NotifySend, Read::SilenceDeliver, Read::ArchiveRestore] {
        assert!(r.writes() && !Kind::Read(r).follows_source(), "{r:?}");
    }
    assert!(Kind::Read(Read::CaseChain).follows_source());
    let home = std::path::PathBuf::from("/ticket-sending");
    let h = start_named("sending", move || {
        hold_ticket(Kind::Signed.follows_source().then(|| ticket(&home)));
        new_epoch(&home);
        galeed_store::ticket::is_void()
    });
    assert!(!h.unwrap().join().unwrap(), "发送类作业换代后照写");
}
