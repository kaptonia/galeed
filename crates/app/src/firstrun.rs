use crate::auditx;
use crate::fault::{Fault, Known};
use crate::home::Home;
use galeed::entry as k1;
use galeed::hexform;
use galeed_store::{layout, EntryName, LedgerDir};

pub struct Sighting {
    pub entries: usize,
    pub checked: usize,
    pub skipped: Vec<(String, String)>,
    pub refused: Vec<(String, String)>,
}

impl Sighting {
    pub fn adoptable(&self) -> bool {
        self.entries > 0 && self.checked == self.entries && self.refused.is_empty()
    }
}

pub fn look(dir: &std::path::Path) -> Result<Sighting, Fault> {
    let ledger = LedgerDir::open(dir).map_err(|t| Fault::known(Known::Ledger, format!("{t:?}")))?;
    let survey = ledger
        .survey()
        .map_err(|t| Fault::known(Known::Ledger, format!("{t:?}")))?;
    let mut out = Sighting {
        entries: survey.items.len(),
        checked: 0,
        skipped: survey
            .skipped
            .iter()
            .map(|s| (s.name.clone(), format!("{:?}", s.why)))
            .collect(),
        refused: Vec::new(),
    };
    for b in &survey.items {
        let name = bare_id(b);
        match k1::check(b) {
            Ok(_) => match EntryName::parse(&name).map(|n| layout::entry_file_name(&n)) {
                Some(file) => match ledger.read_named(&file) {
                    Ok(same) if &same == b => out.checked += 1,
                    _ => out.refused.push((name, crate::lang::t(crate::lang::Key::Tail109).to_string())),
                },
                None => out.refused.push((name, crate::lang::t(crate::lang::Key::Tail110).to_string())),
            },
            Err(t) => out.refused.push((name, format!("{t:?}"))),
        }
    }
    Ok(out)
}

fn bare_id(b: &[u8]) -> String {
    hexform::encode(&k1::entry_id(b)).trim_start_matches("0x").to_string()
}

pub struct Adopted {
    pub sighting_entries: usize,
    pub linked: usize,
    pub label: String,
    pub complete: bool,
}

pub fn adopt(dir: &std::path::Path, into: &Home) -> Result<Adopted, Fault> {
    let seen = look(dir)?;
    if !seen.adoptable() {
        return Err(Fault::known(
            Known::NotAdoptable,
            crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::Tail111, &[&(seen.entries).to_string(), &(seen.checked).to_string(), &(seen.refused.len()).to_string()])),
        ));
    }
    let ledger = LedgerDir::open(dir).map_err(|t| Fault::known(Known::Ledger, format!("{t:?}")))?;
    let survey = ledger
        .survey()
        .map_err(|t| Fault::known(Known::Ledger, format!("{t:?}")))?;
    let root = survey.items.iter().filter_map(|b| k1::check(b).ok()).find(|e| e.seq == 0).map(|e| e.id);
    if let Some(root) = root {
        galeed_seal::pens::may_write(&crate::home::machine_dir()?, &root)?;
    }
    let have = into.ledger()?.survey()?.items;
    if survey.items.iter().any(|b| !have.contains(b)) {
        crate::pen::before_taking_over(into)?;
    }
    let book = into.ledger()?;
    let mut linked = 0;
    for b in &survey.items {
        let name = bare_id(b);
        let entry = EntryName::parse(&name)
            .ok_or_else(|| Fault::known(Known::Ledger, crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::Tail012, &[&(name).to_string()]))))?;
        book.append(&entry, b)?;
        linked += 1;
    }
    let v = auditx::offline(into)?;
    Ok(Adopted {
        sighting_entries: seen.entries,
        linked,
        label: v.label,
        complete: v.complete,
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Author {
    AnchorKey,
    Pin,
    GasFloat,
    Genesis,
    Binding,
    Backup,
}

impl Author {
    pub const ALL: [Author; 6] = [
        Author::AnchorKey,
        Author::Pin,
        Author::GasFloat,
        Author::Genesis,
        Author::Binding,
        Author::Backup,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Author::AnchorKey => "anchor_key",
            Author::Pin => "pin",
            Author::GasFloat => "gas_float",
            Author::Genesis => "rooted",
            Author::Binding => "binding",
            Author::Backup => "backup",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grantee {
    AnchorKey,
    Pin,
    Endpoints,
    Ready,
    Backup,
}

impl Grantee {
    pub const ALL: [Grantee; 5] = [
        Grantee::AnchorKey,
        Grantee::Pin,
        Grantee::Endpoints,
        Grantee::Ready,
        Grantee::Backup,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Grantee::AnchorKey => "anchor_key",
            Grantee::Pin => "pin",
            Grantee::Endpoints => "endpoints",
            Grantee::Ready => "ready",
            Grantee::Backup => "backup",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shade {
    Green,
    Amber,
    Grey,
    Red,
}

impl Shade {
    pub fn as_str(self) -> &'static str {
        match self {
            Shade::Green => "green",
            Shade::Amber => "amber",
            Shade::Grey => "grey",
            Shade::Red => "red",
        }
    }
}

pub fn fresh_machine(shell: &crate::shell::Shell) -> bool {
    let pin = !shell.vault.absent();
    let identity = shell.identities.as_ref().map(|r| !r.rows.is_empty()).unwrap_or(false);
    !pin && !identity
}

pub fn backup_point(last: Option<&crate::machine::Backed>, now: Option<u64>, failed: Option<u64>) -> Shade {
    if failed.is_some() {
        return Shade::Red;
    }
    match (last, crate::machine::backup_behind(last, now)) {
        (None, _) => Shade::Grey,
        (Some(_), None) => Shade::Grey,
        (Some(_), Some(n)) if n > 0 => Shade::Amber,
        (Some(_), Some(_)) => Shade::Green,
    }
}
