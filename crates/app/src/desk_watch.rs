use std::path::PathBuf;

pub struct Asked {
    pub root: Option<PathBuf>,
    pub held: Option<(crate::lock::Mode, String, Option<String>)>,
    pub me: Option<String>,
    pub account: Option<String>,
    pub data: PathBuf,
    pub machine: String,
    pub locked: bool,
    pub seen: Vec<(crate::register::Watch, Option<crate::reads::Stamp>)>,
    pub lock: bool,
    pub papers: Option<PathBuf>,
    pub papers_seen: Vec<(crate::desk_reads::Watch, Option<crate::reads::Stamp>)>,
}

pub struct Watched {
    pub root: Option<PathBuf>,
    pub lock: Option<LockLook>,
    pub register: Vec<(crate::register::Watch, Option<crate::reads::Stamp>)>,
    pub listed: Option<Result<crate::identity::Registry, crate::fault::Fault>>,
    pub papers: Vec<(crate::desk_reads::Watch, Option<crate::reads::Stamp>)>,
    pub papers_moved: Vec<crate::desk_reads::Watch>,
}

pub struct LockLook {
    pub restored: bool,
    pub held: Option<crate::lock::Mode>,
    pub me: Option<String>,
    pub mark: Option<String>,
    pub retake: bool,
    pub took: Option<crate::lock::Lock>,
    pub pen_as: (crate::lock::Mode, String, Option<String>),
    pub exit: Option<(String, galeed_cli::exit::State)>,
    pub pen: Option<Pen>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pen {
    pub handed: bool,
    pub unread: Option<String>,
    pub elsewhere: Option<crate::state::Writer>,
}

pub fn look(a: Asked) -> Watched {
    crate::reads::touch();
    let lock = a.lock.then(|| lock_look(&a));
    let machine = crate::home::machine_dir().ok();
    let register = machine.as_deref().map(crate::reads::look::<crate::register::Watch>).unwrap_or_default();
    let listed = (!crate::reads::changed(&a.seen, &register).is_empty()).then(|| {
        crate::register::forget_held();
        crate::register::view()
    });
    let papers = a.papers.as_deref().map(crate::reads::look::<crate::desk_reads::Watch>).unwrap_or_default();
    let papers_moved = if a.papers_seen.is_empty() { Vec::new() } else { crate::reads::changed(&a.papers_seen, &papers) };
    Watched { root: a.root, lock, register, listed, papers, papers_moved }
}

fn lock_look(a: &Asked) -> LockLook {
    use crate::lock::Mode;
    if crate::home::machine_dir().ok().is_some_and(|m| crate::pen::settle_restore(&m).unwrap_or(false)) {
        return LockLook { restored: true, held: None, me: None, mark: None, retake: false, took: None, pen_as: (Mode::Reader, String::new(), None), exit: None, pen: None };
    }
    let me = Some(a.machine.clone()).filter(|m| !m.is_empty()).or_else(|| crate::lock::this_machine().ok());
    let home = a.root.clone().map(crate::home::Home::bare);
    let mark = home.as_ref().and_then(crate::lock::mark_of);
    let mode_was = a.held.as_ref().map(|(m, _, _)| *m);
    let retake = crate::deskcore::deskwin::mark_retakes(mark.as_deref(), me.as_deref(), mode_was);
    let took = if !retake && mode_was.is_none_or(|m| m == Mode::Reader) { home.as_ref().and_then(|h| crate::lock::take(h).ok()).filter(|l| l.mode() != Mode::Reader) } else { None };
    let pen_as = match (&took, &a.held) {
        (Some(l), _) => (l.mode(), l.holder().to_string(), l.mark_trouble().map(|f| f.tail().to_string())),
        (None, Some(_)) if retake => (Mode::Writer, format!("pid {}", std::process::id()), None),
        (None, Some(h)) => h.clone(),
        _ => (Mode::Reader, String::new(), None),
    };
    let mark = if took.is_some() || retake { home.as_ref().and_then(crate::lock::mark_of) } else { mark };
    let exit = a.account.clone().map(|acct| {
        let st = galeed_cli::exit::state(&a.data, &acct);
        (acct, st)
    });
    let pen = a.account.as_deref().filter(|_| !a.locked).map(|acct| pen_of(&pen_as, mark.as_deref(), &a.data, acct, &a.machine));
    LockLook { restored: false, held: mode_was, me, mark, retake, took, pen_as, exit, pen }
}

pub fn pen_of(lock: &(crate::lock::Mode, String, Option<String>), mark: Option<&str>, data: &std::path::Path, addr: &str, machine: &str) -> Pen {
    use crate::state::Writer;
    let homed = matches!(galeed_store::local::seat_dir(data, addr), Some(Some(_)));
    let (handed, unread) = match crate::pen::handed_read(data, addr) {
        Ok(h) => (h, None),
        Err(why) => (true, Some(why)),
    };
    let (mode, holder, trouble) = lock;
    let elsewhere = match crate::pen::standing(*mode, data, addr, machine) {
        crate::pen::Mode::Writer => None,
        crate::pen::Mode::Reader => Some(Writer::Window(holder.clone())),
        crate::pen::Mode::OtherMachine if homed => match trouble {
            Some(why) => Some(Writer::Unread(why.clone())),
            None => Some(Writer::Machine(mark.unwrap_or_default().to_string())),
        },
        crate::pen::Mode::OtherMachine => match crate::pen::mark_read(data, addr) {
            crate::pen::Mark::Unread(why) => Some(Writer::Unread(why.tail().to_string())),
            _ => Some(Writer::Machine(crate::pen::mark_of(data, addr).unwrap_or_default())),
        },
    };
    Pen { handed, unread, elsewhere }
}
