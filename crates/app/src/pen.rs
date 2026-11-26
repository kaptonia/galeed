use crate::actions::Refusal;
use galeed_store::places;
use std::path::{Path, PathBuf};

pub use crate::lock::Mode;

pub const WRITERS_DIR: &str = places::WRITERS;

pub fn hold(data: &Path, addr: &str) -> Result<(Mode, Option<crate::lock::Lock>), Refusal> {
    match galeed_store::local::seat_dir(data, addr) {
        Some(Some(home)) => {
            let l = crate::lock::take(&crate::home::Home::bare(home)).map_err(|f| Refusal::named(f.said().to_string()))?;
            Ok((l.mode(), Some(l)))
        }
        _ => Ok((Mode::Writer, None)),
    }
}

pub const R_MACHINE_UNREADABLE: &str = "machine-unreadable";
pub const RANDOM_UNAVAILABLE: &str = "random-unavailable";

pub fn is_mark(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn this_machine(home: &Path) -> Result<String, Refusal> {
    let _ = home;
    crate::lock::this_machine().map_err(|f| Refusal::named(crate::lang::with_detail(R_MACHINE_UNREADABLE, f.said())))
}

pub fn machine_unsaved() -> Option<String> {
    this_machine(&crate::platform::desk::app_data_place()).err().map(|r| match r {
        Refusal::Fault(f) => f.tail().to_string(),
        other => format!("{other:?}"),
    })
}

fn home_of(data: &Path, addr: &str) -> Option<crate::home::Home> {
    if !places::is_addr(addr) {
        return None;
    }
    Some(match galeed_store::local::seat_dir(data, addr) {
        Some(Some(home)) => crate::home::Home::bare(home),
        _ => crate::home::Home::bare(data.join(WRITERS_DIR).join(addr)),
    })
}

pub fn mark_path(data: &Path, addr: &str) -> Option<PathBuf> {
    home_of(data, addr).map(|h| crate::lock::mark_path(&h))
}

pub use crate::lock::Mark;

pub fn mark_read(data: &Path, addr: &str) -> Mark {
    match home_of(data, addr) {
        Some(h) => crate::lock::mark_read(&h),
        None => Mark::Unread(crate::fault::Fault::unknown("no-key")),
    }
}

pub fn mark_of(data: &Path, addr: &str) -> Option<String> {
    match mark_read(data, addr) {
        Mark::Machine(m) => Some(m),
        Mark::None | Mark::Unread(_) => None,
    }
}

pub fn write_mark(data: &Path, addr: &str, machine: &str) -> Result<(), Refusal> {
    let Some(path) = mark_path(data, addr) else { return Err(Refusal::named("no-key".into())) };
    if !is_mark(machine) {
        return Err(Refusal::named(R_MACHINE_UNREADABLE.into()));
    }
    galeed_store::local::write_plain(&path, format!("{machine}\n").as_bytes()).map_err(|e| Refusal::named(e.to_string()))
}

pub fn take(data: &Path, addr: &str) -> Result<Mode, Refusal> {
    match galeed_store::local::seat_dir(data, addr) {
        Some(Some(root)) => {
            let home = crate::home::Home::bare(root);
            let named = |f: crate::fault::Fault| Refusal::named(f.said().to_string());
            let (mode, lock) = hold(data, addr)?;
            let Some(mut lock) = lock else { return Ok(mode) };
            if lock.mode() != Mode::OtherMachine {
                return Ok(lock.mode());
            }
            let seat = crate::register::read().ok().flatten().and_then(|reg| {
                reg.rows.iter().find_map(|r| crate::roles::Role::ALL.into_iter().find(|s| r.address(*s).is_some_and(|a| a.hex().eq_ignore_ascii_case(addr))).map(|s| (r.id.clone(), s)))
            });
            crate::local::check_label(home.root(), seat.as_ref().map(|(i, s)| (i.as_str(), *s)), false).map_err(named)?;
            lock.take_over(&home).map_err(named)?;
            Ok(lock.mode())
        }
        Some(None) => Err(Refusal::named(crate::audit::NO_KEY.to_string())),
        None => write_mark(data, addr, &this_machine(data)?).map(|()| Mode::Writer),
    }
}

pub fn standing(lock: Mode, data: &Path, addr: &str, machine: &str) -> Mode {
    match galeed_store::local::seat_dir(data, addr) {
        Some(Some(_)) => lock,
        _ => working(lock != Mode::Reader, data, addr, machine),
    }
}

pub fn working(writer: bool, data: &Path, addr: &str, machine: &str) -> Mode {
    if !writer {
        return Mode::Reader;
    }
    match mark_read(data, addr) {
        Mark::Machine(m) if m == machine => Mode::Writer,
        Mark::Machine(_) => Mode::OtherMachine,
        Mark::None if is_mark(machine) => Mode::Writer,
        Mark::None | Mark::Unread(_) => Mode::OtherMachine,
    }
}

pub fn pending_path(data: &Path, addr: &str) -> Option<PathBuf> {
    places::pending_path(data, addr)
}

pub fn mark_pending(data: &Path, addr: &str) -> Result<(), Refusal> {
    let at = places::pending_path(data, addr).ok_or_else(|| Refusal::named("no-key".into()))?;
    let wrote = galeed_store::local::write_private(&at, &galeed_store::places::format_bytes()).map_err(|e| Refusal::named(e.to_string()));
    crate::kept::forget_kind(PENDING_HELD);
    wrote
}

const PENDING_HELD: &str = "pending";

pub fn is_pending(data: &Path, addr: &str) -> bool {
    let Some(p) = pending_path(data, addr) else { return false };
    crate::kept::held(PENDING_HELD, &p.display().to_string(), || galeed_store::local::exists(&p))
}


pub fn clear_pending(data: &Path, addr: &str) -> Result<(), String> {
    let Some(p) = pending_path(data, addr) else { return Ok(()) };
    let removed = galeed_store::local::remove_file(&p);
    crate::kept::forget_kind(PENDING_HELD);
    match removed {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

fn pens_dir(data: &Path) -> Result<PathBuf, Refusal> {
    match galeed_store::local::machine_room(data) {
        Some(Some(_)) => crate::home::machine_dir().map_err(|f| Refusal::named(f.said().to_string())),
        _ => Ok(data.to_path_buf()),
    }
}

fn pens_refused(t: galeed_seal::Trouble) -> Refusal {
    Refusal::named(crate::fault::Fault::from(t).said().to_string())
}

pub fn pen_of(data: &Path, root: &[u8; 32]) -> Result<galeed_seal::handover::Pen, Refusal> {
    galeed_seal::pens::pen(&pens_dir(data)?, root).map_err(pens_refused)
}

pub fn set_pen(data: &Path, root: &[u8; 32], pen: galeed_seal::handover::Pen) -> Result<(), Refusal> {
    let dir = pens_dir(data)?;
    let mut pens = galeed_seal::pens::read(&dir).map_err(pens_refused)?;
    pens.set(&galeed_seal::pens::key_of(&dir, root).map_err(pens_refused)?, pen);
    galeed_seal::pens::write(&dir, &pens).map_err(pens_refused)
}

pub fn handed(data: &Path, addr: &str) -> bool {
    matches!(handed_read(data, addr), Ok(true))
}

pub fn handed_read(data: &Path, addr: &str) -> Result<bool, String> {
    let root = match crate::archive::root(data, addr) {
        Ok(Some(r)) => r,
        Ok(None) => return Ok(false),
        Err(r) => return Err(r.name()),
    };
    pen_of(data, &root).map(|p| matches!(p, galeed_seal::handover::Pen::Handed { .. })).map_err(|r| r.name())
}

pub fn waits(data: &Path, addr: &str) -> bool {
    is_pending(data, addr) || handed(data, addr)
}

pub const RESTORED_ELSEWHERE: &str = "00000000000000000000000000000000";

pub const RESTORE_UNDER_WAY: &str = "restore-under-way";

pub(crate) fn under_way_path(data: &Path) -> PathBuf {
    places::machine_room(data).join(WRITERS_DIR).join(RESTORE_UNDER_WAY)
}

fn vault_digest() -> String {
    match crate::keybox::path().ok().and_then(|p| galeed_store::local::read_plain(&p).ok()) {
        Some(b) => galeed::hexform::encode(&galeed::cryptox::sha256(&b)),
        None => "none".to_string(),
    }
}

pub fn restoring(data: &Path) -> Result<(), Refusal> {
    let at = under_way_path(data);
    if let Some(dir) = at.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Refusal::named(e.to_string()))?;
    }
    galeed_store::local::write_plain(&at, vault_digest().as_bytes()).map_err(|e| Refusal::named(e.to_string()))
}

pub fn restored(data: &Path) -> Result<Vec<String>, Refusal> {
    let rows = crate::register::read().map_err(|f| Refusal::named(f.said().to_string()))?.map(|r| r.rows).unwrap_or_default();
    let accounts: Vec<String> = rows.iter().flat_map(|r| crate::roles::Role::ALL.into_iter().filter_map(|s| r.address(s)).map(|a| a.hex())).collect();
    for a in &accounts {
        write_mark(data, a, RESTORED_ELSEWHERE)?;
    }
    match galeed_store::local::remove_file(&under_way_path(data)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Refusal::named(e.to_string())),
        _ => Ok(accounts),
    }
}

pub fn settle_restore(data: &Path) -> Result<bool, Refusal> {
    let at = under_way_path(data);
    let Ok(began) = galeed_store::local::read_plain(&at) else { return Ok(false) };
    if began.as_slice() != vault_digest().as_bytes() {
        return restored(data).map(|_| true);
    }
    galeed_store::local::remove_file(&at).map_err(|e| Refusal::named(e.to_string()))?;
    Ok(false)
}

pub const R_PENDING: &str = "pen-pending";

pub const R_HANDED: &str = "pen-handed";

pub fn here(data: &Path, addr: &str) -> Result<(), Refusal> {
    settle_restore(data)?;
    if is_pending(data, addr) {
        return Err(Refusal::named(R_PENDING.to_string()));
    }
    if let Some(root) = crate::archive::root(data, addr)? {
        if galeed_seal::handover::may_write(&pen_of(data, &root)?).is_err() {
            return Err(Refusal::named(R_HANDED.to_string()));
        }
    }
    let machine = this_machine(data)?;
    if working(true, data, addr, &machine) != Mode::Writer {
        return Err(Refusal::PenElsewhere(addr.to_string()));
    }
    Ok(())
}

pub fn may_write(lock: Mode, data: &Path, addr: &str, machine: &str) -> bool {
    standing(lock, data, addr, machine) == Mode::Writer && !is_pending(data, addr) && !handed(data, addr)
}

pub fn may_hand(lock: Mode, data: &Path, addr: &str, machine: &str) -> bool {
    standing(lock, data, addr, machine) == Mode::Writer && !is_pending(data, addr)
}

pub fn hand_off(lock: Mode, data: &Path, addr: &str, machine: &str) -> Result<(galeed_seal::handover::Note, [u8; 32]), Refusal> {
    if !may_hand(lock, data, addr, machine) {
        return Err(Refusal::PenElsewhere(addr.to_string()));
    }
    let Some(root) = crate::archive::root(data, addr)? else { return Err(Refusal::named(R_NOTHING_TO_HAND.to_string())) };
    let fresh: [u8; 16] = galeed_seal::trouble::random(16).map_err(pens_refused)?.try_into().map_err(|_| Refusal::named("random".into()))?;
    let (note, _) = galeed_seal::handover::give(&pen_of(data, &root)?, galeed_seal::handover::HandId(fresh));
    Ok((note, root))
}

pub fn hand_off_done(data: &Path, root: &[u8; 32], note: &galeed_seal::handover::Note) -> Result<(), Refusal> {
    set_pen(data, root, galeed_seal::handover::Pen::Handed { id: note.id, after: note.after })
}

pub const R_NOTHING_TO_HAND: &str = "handoff-no-ledger";

pub fn receive(lock: Mode, data: &Path, addr: &str, machine: &str) -> Result<(), Refusal> {
    if lock == Mode::Reader {
        return Err(Refusal::PenElsewhere(addr.to_string()));
    }
    write_mark(data, addr, machine)?;
    clear_pending(data, addr).map_err(Refusal::named)
}

pub fn mark_bytes(data: &Path, addr: &str) -> Result<Option<Vec<u8>>, Refusal> {
    let Some(at) = mark_path(data, addr) else { return Err(Refusal::named("no-key".into())) };
    match galeed_store::local::read_plain(&at) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Refusal::named(e.to_string())),
    }
}

pub fn put_back(data: &Path, addr: &str, was: Option<&[u8]>) -> Result<(), Refusal> {
    match was {
        Some(b) => {
            let Some(path) = mark_path(data, addr) else { return Err(Refusal::named("no-key".into())) };
            galeed_store::local::write_plain(&path, b).map_err(|e| Refusal::named(e.to_string()))
        }
        None => match mark_path(data, addr).map(|p| galeed_store::local::remove_file(&p)) {
            Some(Err(e)) if e.kind() != std::io::ErrorKind::NotFound => Err(Refusal::named(e.to_string())),
            _ => Ok(()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("galeed-pen-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const ADDR: &str = "0x1111111111111111111111111111111111111111";
    const HERE: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const THERE: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    #[test]
    fn another_machines_mark_is_read_only_until_taken_over() {
        let d = tmp("mark");
        assert_eq!(mark_of(&d, ADDR), None);
        assert_eq!(working(true, &d, ADDR, HERE), Mode::Writer, "标缺即本机写");
        write_mark(&d, ADDR, HERE).unwrap();
        assert_eq!(std::fs::read_to_string(mark_path(&d, ADDR).unwrap()).unwrap(), format!("{HERE}\n"), "明文一行");
        assert_eq!(working(true, &d, ADDR, THERE), Mode::OtherMachine, "他机即只读");
        assert_eq!(mark_of(&d, ADDR).as_deref(), Some(HERE), "只读时一字不改标");
        std::fs::write(mark_path(&d, ADDR).unwrap(), b"not a mark").unwrap();
        assert!(matches!(mark_read(&d, ADDR), Mark::Unread(_)), "读不成的标读作读不成");
        let was = mark_bytes(&d, ADDR).unwrap();
        receive(Mode::Writer, &d, ADDR, HERE).unwrap();
        put_back(&d, ADDR, was.as_deref()).unwrap();
        assert_eq!(std::fs::read(mark_path(&d, ADDR).unwrap()).unwrap(), b"not a mark", "接了又放回:读不成的标原字节回去,不塌成无标");
        assert_eq!(working(false, &d, ADDR, HERE), Mode::Reader, "不持锁仍是读者");
        assert_eq!(working(true, &d, ADDR, HERE), Mode::OtherMachine, "读不成即只读,与他机同一出口");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn handing_over_waits_until_received() {
        const ADDR: &str = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";
        let d = tmp("handover");
        write_mark(&d, ADDR, HERE).unwrap();
        assert_eq!(hand_off(Mode::Writer, &d, ADDR, HERE).err().map(|r| r.name()), Some(R_NOTHING_TO_HAND.to_string()), "没有账本即无可交");
        let led = places::ledger_dir(&d, ADDR).unwrap();
        std::fs::create_dir_all(&led).unwrap();
        let genesis = include_bytes!("testdata/entry-genesis.json").to_vec();
        std::fs::write(led.join(places::entry_file(&galeed::hexform::encode(&galeed::cryptox::sha256(&genesis))).unwrap()), &genesis).unwrap();
        let (note, root) = hand_off(Mode::Writer, &d, ADDR, HERE).unwrap();
        assert!(may_write(Mode::Writer, &d, ADDR, HERE), "注落下之前笔还在手");
        hand_off_done(&d, &root, &note).unwrap();
        assert!(handed(&d, ADDR) && waits(&d, ADDR) && !may_write(Mode::Writer, &d, ADDR, HERE), "交出即停写");
        assert_eq!(handed_read(&d, ADDR), Ok(true), "handed off: read as handed, the window's grey reason 前1");
        assert_eq!(hand_off(Mode::Writer, &d, ADDR, HERE).unwrap().0, note, "交出后再交,是同一份");
        set_pen(&d, &root, galeed_seal::handover::Pen::Holds { took: Some(galeed_seal::handover::HandId([5; 16])) }).unwrap();
        assert!(!handed(&d, ADDR) && may_write(Mode::Writer, &d, ADDR, HERE), "收回即复写");
        assert!(matches!(receive(Mode::Reader, &d, ADDR, THERE), Err(Refusal::PenElsewhere(_))), "不持锁不接");
        receive(Mode::Writer, &d, ADDR, THERE).unwrap();
        assert!(!is_pending(&d, ADDR) && may_write(Mode::Writer, &d, ADDR, THERE));
        assert!(matches!(hand_off(Mode::Writer, &d, ADDR, HERE), Err(Refusal::PenElsewhere(_))), "不是写者不交出");
        put_back(&d, ADDR, None).unwrap();
        assert_eq!(mark_of(&d, ADDR), None, "放回无标");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn this_machines_mark_is_the_familys_and_never_made_again_over_a_bad_one() {
        let (_turn, machine) = crate::desk_port::bench::empty();
        let made = this_machine(&machine).unwrap();
        assert!(is_mark(&made));
        assert_eq!(this_machine(&machine).unwrap(), made, "做一次即那一枚");
        assert_eq!(crate::lock::this_machine().unwrap(), made, "与家族那一枚同一");
        let at = machine.join(crate::lock::MACHINE_FILE);
        std::fs::write(&at, b"garbage").unwrap();
        assert!(this_machine(&machine).is_err(), "读不成即具名拒");
        assert_eq!(std::fs::read(&at).unwrap(), b"garbage", "读不成即具名拒,不新造覆盖");
    }
}
