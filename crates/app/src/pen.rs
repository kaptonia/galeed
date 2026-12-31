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
    this_machine(&crate::actions::data_dir()).err().map(|r| match r {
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
            before_taking_over(&home).map_err(named)?;
            lock.take_over(&home).map_err(named)?;
            Ok(lock.mode())
        }
        Some(None) => Err(Refusal::named(crate::audit::NO_KEY.to_string())),
        None => {
            let machine = this_machine(data)?;
            if working(true, data, addr, &machine) != Mode::Writer {
                before_receiving(data, addr)?;
            }
            write_mark(data, addr, &machine).map(|()| Mode::Writer)
        }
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

pub fn under_way_path(data: &Path) -> PathBuf {
    places::machine_room(data).join(WRITERS_DIR).join(RESTORE_UNDER_WAY)
}

fn vault_digest() -> String {
    match crate::keybox::path().ok().and_then(|p| galeed_store::local::read_plain(&p).ok()) {
        Some(b) => galeed::hexform::encode(&galeed::cryptox::sha256(&b)),
        None => "none".to_string(),
    }
}

const VAULT_MARKS: &str = "marks";

fn vault_marks() -> Vec<u8> {
    let marks = crate::keybox::path().ok().and_then(|p| galeed_store::local::read_plain(&p).ok()).and_then(|b| galeed::json::read_open(&b)).and_then(|v| v.get(VAULT_MARKS).and_then(galeed::json::Value::as_str).map(str::to_string));
    format!("{VAULT_MARKS}:{}", marks.unwrap_or_default()).into_bytes()
}

static FLIES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn restore_flies(on: bool) -> bool {
    FLIES.swap(on, std::sync::atomic::Ordering::SeqCst)
}

pub fn restoring(data: &Path) -> Result<(), Refusal> {
    let at = under_way_path(data);
    if let Some(dir) = at.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Refusal::named(e.to_string()))?;
    }
    galeed_store::local::write_plain(&at, &vault_marks()).map_err(|e| Refusal::named(e.to_string()))
}

fn unfetched_until_checked(row: &crate::identity::Row) -> Result<(), crate::fault::Fault> {
    for root in crate::roles::Role::ALL.into_iter().filter_map(|s| row.home(s)) {
        let home = crate::home::Home::bare(root);
        if row.network_now().is_some() || on_a_chain(&home) {
            owes_a_check(&home)?;
        }
    }
    Ok(())
}

fn on_a_chain(home: &crate::home::Home) -> bool {
    !crate::settings::Settings::read(home).is_ok_and(|s| s.chain_id().is_none())
}

fn owes_a_check(home: &crate::home::Home) -> Result<bool, crate::fault::Fault> {
    if !matches!(crate::restorex::read(home), Ok(None)) {
        return Ok(false);
    }
    crate::restorex::mark(home)?;
    crate::desk_port::marks_moved();
    Ok(true)
}

pub fn before_taking_over(home: &crate::home::Home) -> Result<bool, crate::fault::Fault> {
    Ok(on_a_chain(home) && owes_a_check(home)?)
}

fn before_receiving(data: &Path, addr: &str) -> Result<bool, Refusal> {
    if let Some(Some(root)) = galeed_store::local::seat_dir(data, addr) {
        return before_taking_over(&crate::home::Home::bare(root)).map_err(|f| Refusal::named(f.said().to_string()));
    }
    let Some(chain) = galeed_cli::chain::workdir_chain(data, addr).filter(|_| !galeed_cli::exit::behind(data, addr)) else { return Ok(false) };
    crate::exit::unchecked(data, addr, chain).map(|()| true)
}

pub fn not_received(data: &Path, addr: &str) -> Result<(), Refusal> {
    match galeed_store::local::seat_dir(data, addr) {
        Some(Some(root)) => crate::restorex::clear(&crate::home::Home::bare(root)).map_err(|f| Refusal::named(f.said().to_string())),
        _ => crate::exit::checked(data, addr),
    }
}

pub fn owed_now(data: &Path, addr: &str) -> Option<crate::restorex::State> {
    let home = crate::endpoints::family_home(data, addr)?;
    crate::restorex::read(&home).unwrap_or(Some(crate::restorex::State::Unfetched))
}

pub fn standing_after(data: &Path, addr: &str) -> Result<Option<crate::restorex::State>, Refusal> {
    use crate::restorex::{State, Tail};
    let named = |f: crate::fault::Fault| Refusal::named(f.said().to_string());
    let Some(home) = crate::endpoints::family_home(data, addr) else {
        let Some(chain) = galeed_cli::chain::workdir_chain(data, addr).filter(|_| galeed_cli::exit::behind(data, addr)) else { return Ok(None) };
        return crate::exit::check_tail(data, addr, chain);
    };
    if crate::restorex::read(&home).map_err(named)?.is_none() {
        return Ok(None);
    }
    match crate::exitgate::ask_for_home(&home, data, Some(addr.to_string())).and_then(|a| crate::exitgate::tail(&a)) {
        Ok(Tail::Pass { .. }) => crate::restorex::clear(&home).map(|()| None).map_err(named),
        Ok(Tail::NewerElsewhere { lacks, .. }) => {
            let s = State::lacking(&lacks);
            crate::restorex::write(&home, &s).map(|()| Some(s)).map_err(named)
        }
        Err(_) => crate::restorex::read(&home).map_err(named),
    }
}

pub fn restored(data: &Path) -> Result<Vec<String>, Refusal> {
    crate::kept::forget();
    crate::register::forget_held();
    let rows = crate::register::read().map_err(|f| Refusal::named(f.said().to_string()))?.map(|r| r.rows).unwrap_or_default();
    let accounts: Vec<String> = rows.iter().flat_map(|r| crate::roles::Role::ALL.into_iter().filter_map(|s| r.address(s)).map(|a| a.hex())).collect();
    for a in &accounts {
        write_mark(data, a, RESTORED_ELSEWHERE)?;
    }
    for r in &rows {
        unfetched_until_checked(r).map_err(|f| Refusal::of(&f))?;
    }
    crate::desk_port::marks_moved();
    match galeed_store::local::remove_file(&under_way_path(data)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Refusal::named(e.to_string())),
        _ => Ok(accounts),
    }
}

pub fn settle_restore(data: &Path) -> Result<bool, Refusal> {
    if FLIES.load(std::sync::atomic::Ordering::SeqCst) {
        return Ok(false);
    }
    let at = under_way_path(data);
    let Ok(began) = galeed_store::local::read_plain(&at) else { return Ok(false) };
    if began != vault_marks() && began.as_slice() != vault_digest().as_bytes() {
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

pub fn receive(lock: Mode, data: &Path, addr: &str, machine: &str) -> Result<bool, Refusal> {
    if lock == Mode::Reader {
        return Err(Refusal::PenElsewhere(addr.to_string()));
    }
    let owes = before_receiving(data, addr)?;
    write_mark(data, addr, machine)?;
    clear_pending(data, addr).map(|()| owes).map_err(Refusal::named)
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

    fn judge_home(data: &Path, me: &str) -> crate::home::Home {
        crate::endpoints::family_home(data, me).expect("the judge's home")
    }

    #[test]
    fn a_passcode_typed_wrong_is_no_restore_and_a_replaced_vault_is_one() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0x61; 16], "judge");
        restoring(&d).unwrap();
        assert!(crate::keybox::check_pin("00000000").is_err());
        assert!(matches!(settle_restore(&d), Ok(false)), "the vault wrote its count of wrong passcodes and is the same vault");
        assert!(!under_way_path(&d).exists() && mark_of(&d, &me).as_deref() != Some(RESTORED_ELSEWHERE));

        galeed_store::local::write_plain(&under_way_path(&d), vault_digest().as_bytes()).unwrap();
        assert!(matches!(settle_restore(&d), Ok(false)), "a mark an earlier build left, over the same vault");
        for began in ["marks:another vault", "a whole-file digest an earlier build left"] {
            crate::restorex::clear(&judge_home(&d, &me)).unwrap();
            galeed_store::local::write_plain(&under_way_path(&d), began.as_bytes()).unwrap();
            restore_flies(true);
            assert!(matches!(settle_restore(&d), Ok(false)) && under_way_path(&d).exists(), "still flying: left as it is");
            restore_flies(false);
            assert!(matches!(settle_restore(&d), Ok(true)) && !under_way_path(&d).exists(), "{began}: settled");
            assert_eq!(mark_of(&d, &me).as_deref(), Some(RESTORED_ELSEWHERE), "{began}: read only");
            assert_eq!(crate::restorex::read(&judge_home(&d, &me)).ok(), Some(Some(crate::restorex::State::Unfetched)), "{began}: and to be checked against the chain");
        }
    }

    #[test]
    fn a_restored_home_with_no_chain_to_check_asks_for_no_check() {
        let (_turn, d) = crate::desk_port::bench::empty();
        crate::kept::forget();
        crate::keybox::set_pin(crate::desk_port::bench::PIN).ok().expect("a passcode");
        let me = galeed_cli::vault_own::port().add_words(&[0x62; 16], "judge", "", 1).expect("an identity");
        let home = judge_home(&d, &me);
        assert_eq!(crate::settings::Settings::read(&home).ok().and_then(|s| s.chain_id()), None, "no chain set");
        crate::register::change(|reg| {
            reg.rows.iter_mut().for_each(|r| r.network = None);
            Ok(())
        })
        .ok()
        .expect("nor chosen");
        restored(&d).unwrap();
        assert_eq!(mark_of(&d, &me).as_deref(), Some(RESTORED_ELSEWHERE));
        assert_eq!(crate::restorex::read(&home).ok(), Some(None), "nothing on any chain to compare with");
    }

    #[test]
    fn whoever_wrote_it_last_a_home_taken_over_is_checked_and_one_on_no_chain_is_not() {
        let (_turn, d) = crate::desk_port::bench::empty();
        crate::kept::forget();
        crate::keybox::set_pin(crate::desk_port::bench::PIN).ok().expect("a passcode");
        let me = galeed_cli::vault_own::port().add_words(&[0x63; 16], "judge", "", 1).expect("an identity");
        let home = judge_home(&d, &me);
        let marks: [&[u8]; 3] = [b"ffffffffffffffffffffffffffffffff\n", b"00000000000000000000000000000000\n", b"not a mark"];
        let taken = |mark: &[u8]| {
            crate::restorex::clear(&home).unwrap();
            std::fs::write(crate::lock::mark_path(&home), mark).unwrap();
            assert_eq!(take(&d, &me), Ok(Mode::Writer));
            crate::restorex::read(&home).unwrap()
        };
        assert_eq!(crate::settings::Settings::read(&home).unwrap().chain_id(), None, "no chain set");
        for m in marks {
            assert_eq!(taken(m), None, "nothing on any chain to compare with");
        }
        crate::settings::Settings::amend(&home, |s| s.put_write(31337, crate::key::Address([0x11; 20]), 0, vec!["http://127.0.0.1:9/".to_string()])).expect("a chain");
        for m in marks {
            assert_eq!(taken(m), Some(crate::restorex::State::Unfetched), "{:?}: wherever the home came from", String::from_utf8_lossy(m));
        }
        crate::restorex::clear(&home).unwrap();
        assert_eq!(take(&d, &me), Ok(Mode::Writer));
        assert_eq!(crate::restorex::read(&home).unwrap(), None, "already the writer: nothing taken over, nothing owed");
        let seen = crate::desk_port::marks();
        assert_eq!(receive(Mode::Writer, &d, &me, &this_machine(&d).unwrap()), Ok(true), "a ledger handed over is taken over too");
        assert!(crate::desk_port::marks() > seen, "an open window reads the mark again");
        not_received(&d, &me).unwrap();
        assert_eq!(crate::restorex::read(&home).unwrap(), None, "a hand-over that did not land owes nothing");
    }

    #[test]
    fn a_working_folder_taken_over_waits_for_the_same_check() {
        const ADDR: &str = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";
        let (_turn, _machine) = crate::desk_port::bench::empty();
        let d = tmp("workdir");
        let genesis = include_bytes!("testdata/entry-genesis.json").to_vec();
        let led = places::ledger_dir(&d, ADDR).unwrap();
        std::fs::create_dir_all(&led).unwrap();
        std::fs::write(led.join(places::entry_file(&galeed::hexform::encode(&galeed::cryptox::sha256(&genesis))).unwrap()), &genesis).unwrap();
        write_mark(&d, ADDR, THERE).unwrap();
        take(&d, ADDR).unwrap();
        assert!(!galeed_cli::exit::behind(&d, ADDR) && here(&d, ADDR).is_ok(), "on no chain: written as before");
        crate::exit::unchecked(&d, ADDR, 31337).unwrap();
        assert!(galeed_cli::exit::behind(&d, ADDR), "nothing written until it is checked");
        crate::exit::checked(&d, ADDR).unwrap();
        assert!(!galeed_cli::exit::behind(&d, ADDR));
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
