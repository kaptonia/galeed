pub use galeed_cli::ledger::checked::{Checked, FILE, FORMAT_VERSION, K_FACTS, K_FORMAT};
use std::path::Path;

pub fn count(data: &Path, addr: &str) -> usize {
    Checked::open(data, addr).len()
}

pub fn forget(data: &Path, addr: &str) -> Result<(), String> {
    if galeed_store::places::papers_dir(data, addr).is_none() {
        return Err(crate::audit::NO_KEY.to_string());
    }
    galeed_cli::ledger::checked::forget_seat(data, addr).map_err(|e| e.to_string())?;
    forget_settled().map(|_| ()).map_err(|f| f.said().to_string())
}

pub fn forget_settled() -> Result<bool, crate::fault::Fault> {
    use crate::sendx::record::{forget_logs_in, hold_at, DIR, LOGS};
    let _turn = galeed_chain::settled::turn();
    let machine = crate::home::machine_dir()?;
    let dir = machine.join(DIR);
    let _held = hold_at(&dir, LOGS);
    let mut had = crate::sendx::forget_sent_logs(&machine)?;
    let mut machines = vec![machine.clone()];
    if let Some(bare_machine) = galeed_cli::ledger::checked::bare_machine() {
        if bare_machine != machine {
            machines.push(bare_machine);
        }
    }
    for m in machines {
        match galeed_cli::ledger::checked::forget_in(&m) {
            Ok(was) => had |= was,
            Err(e) => return Err(crate::fault::classify(&e, &galeed_cli::ledger::checked::machine_path(&m).display().to_string())),
        }
    }
    match forget_logs_in(&dir) {
        Ok(was) => had |= was,
        Err(e) => return Err(crate::fault::classify(&e, &dir.display().to_string())),
    }
    Ok(had)
}
