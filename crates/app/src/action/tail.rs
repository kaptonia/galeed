use super::*;

pub(super) fn check_tail(shell: &mut Shell, every: bool) -> Result<Spawned, crate::fault::Fault> {
    check_tail_as(shell, true, every)
}

fn check_tail_as(shell: &mut Shell, wanted: bool, every: bool) -> Result<Spawned, crate::fault::Fault> {
    use crate::fault::{Fault, Known};
    crate::exitgate::ask_of(shell)?;
    let view = crate::register::view()?;
    let (row, _) = crate::identity::now_row(&view).ok_or_else(|| Fault::known(Known::NoIdentity, String::new()))?;
    let open = shell.home.as_ref().map(|h| h.root().to_path_buf());
    let mut asks: Vec<crate::exitgate::Ask> = Vec::new();
    for seat in row.seats() {
        let (Some(root), Some(addr)) = (row.home(seat), row.address(seat)) else { continue };
        let Ok(h) = crate::home::Home::open(&root) else { continue };
        let is_open = open.as_deref().map(|o| crate::home::same_place(o, &root)).unwrap_or(false);
        if !every && !(is_open && shell.tail_wanted) && matches!(crate::restorex::read(&h), Ok(None)) {
            continue;
        }
        let own_net = if is_open { Ok(false) } else { crate::settings::Settings::read(&h).map(|s| s.chain_id().is_some()) };
        match own_net {
            Ok(false) => {
                let mut a = crate::exitgate::ask_of(shell)?;
                a.root = root.clone();
                a.own = Some(addr.hex());
                match crate::exitgate::seat_window(&h, &shell.desk.data, &addr.hex(), Some(&addr.hex()), &a) {
                    Ok(b) => {
                        a.basis = Some(b);
                        asks.push(a);
                    }
                    Err(f) => shell.faults.push(f),
                }
            }
            _ => match crate::exitgate::ask_for_home(&h, &shell.desk.data, Some(addr.hex())) {
                Ok(a) => asks.push(a),
                Err(f) => shell.faults.push(f),
            },
        }
    }
    if asks.is_empty() && !wanted {
        return Err(Fault::known(Known::SubjectMissing, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::Tail215).to_string())));
    }
    let spawned = shell.tasks.spawn(Kind::Fetch, move || {
        let mut checked = Vec::new();
        for ask in asks {
            let tail = crate::exitgate::tail(&ask);
            checked.push((ask.root, tail));
        }
        Ok(Done::TailChecked { checked })
    });
    if spawned == Spawned::Started {
        shell.fetch_checks_tail = true;
    }
    Ok(spawned)
}

pub(super) fn tail_if_due(shell: &mut Shell) {
    if shell.take_tail_due() {
        if let Err(f) = check_tail_as(shell, false, false) {
            shell.faults.push(f);
        }
    }
}
