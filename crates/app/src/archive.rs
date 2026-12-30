use crate::actions::Refusal;
use galeed::json::Value;
use galeed_cli::bundle;
use galeed_store::{identity, places};
use std::path::{Path, PathBuf};

pub const BUNDLE_DIR: &str = galeed_store::places::fixed::BUNDLES;
pub const FORMAT_VERSION: u64 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head {
    pub entries: usize,
    pub digest: String,
    pub last: String,
}

impl Head {
    pub fn face(&self) -> Value {
        Value::Obj(vec![
            ("digest".to_string(), Value::Str(self.digest.clone())),
            ("entries".to_string(), Value::Int(self.entries as u64)),
            ("last".to_string(), Value::Str(self.last.clone())),
        ])
    }
}

fn ledger_of(data: &Path, addr: &str) -> Result<PathBuf, Refusal> {
    places::ledger_dir(data, addr).ok_or_else(|| Refusal::named("no-key".into()))
}

#[derive(Clone, Debug, Default)]
struct Read1 {
    names: Vec<String>,
    entries: Vec<Vec<u8>>,
}

impl Read1 {
    fn of(items: Vec<Vec<u8>>) -> Read1 {
        let mut named: Vec<(String, Vec<u8>)> = items.into_iter().map(|b| (places::entry_file(&galeed::hexform::encode(&galeed::cryptox::sha256(&b))).unwrap_or_default(), b)).collect();
        named.sort_by(|a, b| a.0.cmp(&b.0));
        let (names, entries) = named.into_iter().unzip();
        Read1 { names, entries }
    }

    fn digests(&self) -> Vec<String> {
        self.entries.iter().map(|e| galeed::hexform::encode(&galeed::cryptox::sha256(e))).collect()
    }
}

fn strict(dir: &Path) -> Result<Read1, Refusal> {
    galeed_store::local::pile(dir).map(|p| Read1::of(p.items)).map_err(|t| Refusal::named(t.code.as_str().to_string()))
}

fn outside(dir: &Path) -> Result<(Read1, Vec<String>), Refusal> {
    let listing = std::fs::read_dir(dir).map_err(|e| Refusal::named(e.to_string()))?;
    let mut named: Vec<(String, Vec<u8>)> = Vec::new();
    let mut skipped = Vec::new();
    for e in listing.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let old = name.strip_suffix(".json").is_some_and(|id| places::entry_name(id).is_some());
        let entry = old || places::entry_id_of(&name).is_some();
        match (entry, std::fs::symlink_metadata(e.path())) {
            (true, Ok(m)) if m.is_file() => named.push((name, std::fs::read(e.path()).map_err(|x| Refusal::named(x.to_string()))?)),
            _ if name == places::FORMAT => {}
            _ => skipped.push(name),
        }
    }
    named.sort_by(|a, b| a.0.cmp(&b.0));
    skipped.sort();
    let (names, entries) = named.into_iter().unzip();
    Ok((Read1 { names, entries }, skipped))
}

pub fn root(data: &Path, addr: &str) -> Result<Option<[u8; 32]>, Refusal> {
    let dir = ledger_of(data, addr)?;
    if !galeed_store::local::is_dir(&dir) {
        return Ok(None);
    }
    static KEPT: std::sync::Mutex<Vec<(PathBuf, [u8; 32], Option<[u8; 32]>)>> = std::sync::Mutex::new(Vec::new());
    let names: Vec<String> = galeed_store::local::list(&dir).map_err(|e| Refusal::named(e.to_string()))?.into_iter().filter(|c| !c.dir).map(|c| c.name).collect();
    let stamp = galeed::cryptox::sha256(names.join("\n").as_bytes());
    if let Some((_, _, r)) = KEPT.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(d, s, _)| *d == dir && *s == stamp) {
        return Ok(*r);
    }
    let r = root_among(&strict(&dir)?.entries);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    kept.retain(|(d, _, _)| *d != dir);
    kept.push((dir, stamp, r));
    Ok(r)
}

fn root_among(entries: &[Vec<u8>]) -> Option<[u8; 32]> {
    entries.iter().filter_map(|b| galeed::entry::check(b).ok()).find(|e| e.seq == 0).map(|e| e.id)
}

pub fn handoff_account(file: &Path) -> Option<String> {
    galeed_cli::handoff::read_file(file).ok().and_then(|(entries, _)| genesis_signer(&entries))
}

fn genesis_signer(entries: &[Vec<u8>]) -> Option<String> {
    entries.iter().filter_map(|b| galeed::entry::check(b).ok()).find(|e| e.seq == 0).map(|e| e.author.to_ascii_lowercase()).filter(|a| !a.is_empty())
}

pub const R_PAPER_NOT_OURS: &str = "paper-not-ours";
pub const R_PAPER_OTHER: &str = "paper-other-account";
pub const R_PAPER_NAMELESS: &str = "paper-nameless";

pub fn landing(data: &Path, asked: &str, paper: &str, entries: &[Vec<u8>]) -> Result<String, Refusal> {
    let paper = paper.trim().to_ascii_lowercase();
    if crate::key::Address::parse(&paper).is_none() {
        return Err(Refusal::named(R_PAPER_NAMELESS.to_string()));
    }
    let values: Vec<Value> = entries.iter().filter_map(|b| galeed::envelope::accept(b).ok().map(|e| e.value)).collect();
    let lineage = lineage_of(&paper, &values);
    let asked = asked.trim().to_ascii_lowercase();
    if !asked.is_empty() && asked != paper && !lineage.contains(&asked) && crate::account::root_of(data, &asked) != paper {
        return Err(Refusal::named(crate::lang::with_detail(R_PAPER_OTHER, &paper)));
    }
    let seat = galeed_store::local::seat_dir(data, &paper);
    if (asked == paper && seat.is_none()) || matches!(seat, Some(Some(_))) || galeed_store::places::ledger_dir(data, &paper).is_some_and(|d| galeed_store::local::is_dir(&d)) {
        return Ok(paper);
    }
    let held = |k: &str| galeed_cli::vault_own::port().identities().is_ok_and(|ids| ids.iter().any(|i| i.address.eq_ignore_ascii_case(k) || i.current.eq_ignore_ascii_case(k)));
    if held(&paper) {
        return Ok(paper);
    }
    let mine: Vec<&String> = lineage.iter().filter(|k| **k != paper && held(k)).collect();
    let key = mine.iter().find(|k| crate::moves::successor(data, k).is_none()).or_else(|| mine.first()).map(|k| k.to_string());
    let not_ours = || Refusal::named(crate::lang::with_detail(R_PAPER_NOT_OURS, &paper));
    let key = key.ok_or_else(not_ours)?;
    if !crate::moves::house(&paper, &key).map_err(Refusal::named)? {
        return Err(not_ours());
    }
    Ok(paper)
}


pub fn head(data: &Path, addr: &str) -> Result<Head, Refusal> {
    let dir = ledger_of(data, addr)?;
    if !galeed_store::local::is_dir(&dir) {
        return Ok(Head { entries: 0, digest: String::new(), last: String::new() });
    }
    let pile = strict(&dir)?;
    let mut acc = Vec::new();
    for d in pile.digests() {
        acc.extend_from_slice(d.as_bytes());
    }
    Ok(Head {
        entries: pile.entries.len(),
        digest: galeed::hexform::encode(&galeed::cryptox::sha256(&acc)),
        last: pile.names.last().cloned().unwrap_or_default(),
    })
}

pub fn admit(data: &Path, addr: &str, incoming: &[(String, Vec<u8>)]) -> Result<Admitted, Refusal> {
    let mut values: Vec<Value> = Vec::new();
    let dir = ledger_of(data, addr)?;
    if galeed_store::local::is_dir(&dir) {
        let pile = strict(&dir)?;
        values.extend(pile.entries.iter().filter_map(|b| galeed::envelope::accept(b).ok().map(|e| e.value)));
    }
    Ok(admit_with(values, addr, incoming))
}

pub fn admit_alone(addr: &str, incoming: &[(String, Vec<u8>)]) -> Admitted {
    admit_with(Vec::new(), addr, incoming)
}

fn admit_with(mut values: Vec<Value>, addr: &str, incoming: &[(String, Vec<u8>)]) -> Admitted {
    let mut out = Admitted::default();
    let mut accepted: Vec<(String, String, Vec<u8>, String)> = Vec::new();
    for (name, bytes) in incoming {
        match galeed::envelope::accept(bytes) {
            Ok(entry) => {
                let judge = entry.value.get("judge").and_then(Value::as_str).unwrap_or_default().to_ascii_lowercase();
                values.push(entry.value);
                accepted.push((name.clone(), galeed::hexform::encode(&entry.entry_id), bytes.clone(), judge));
            }
            Err(_) => out.refused.push(name.clone()),
        }
    }
    let lineage = lineage_of(&addr.to_ascii_lowercase(), &values);
    for (name, id, bytes, judge) in accepted {
        if lineage.contains(&judge) {
            out.admitted.push((name, id, bytes));
        } else {
            out.foreign.push(name);
        }
    }
    out
}

fn lineage_of(root: &str, values: &[Value]) -> std::collections::BTreeSet<String> {
    galeed::audit::lineage_local(root, values).into_iter().map(|a| a.to_ascii_lowercase()).collect()
}


#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Admitted {
    pub admitted: Vec<(String, String, Vec<u8>)>,
    pub refused: Vec<String>,
    pub foreign: Vec<String>,
}

pub const R_FOREIGN: &str = "entries-foreign";
pub const R_BAD_ADDR: &str = "bad-addr";

pub fn bed(data: &Path, addr: &str) -> Result<identity::Bedding, Refusal> {
    identity::bed(data, addr).map_err(|e| Refusal::named(e.kind().to_string()))
}

fn export_checked(data: &Path, addr: &str, out: &Path) -> Result<bundle::Exported, Refusal> {
    let Some(idd) = galeed_store::places::identity_dir(data, addr) else {
        return Err(Refusal::named(R_BAD_ADDR.into()));
    };
    no_key_material(&idd)?;
    let got = bundle::export(data, addr, out).map_err(|e| Refusal::named(e.kind().to_string()))?;
    crate::desk_trace::mark(galeed::marks::Feature::H4);
    Ok(got)
}


pub fn exit_local(data: &Path, addr: &str, out: &Path) -> Result<(), Refusal> {
    if !out.is_absolute() {
        return Err(Refusal::named(R_NOT_ABSOLUTE.into()));
    }
    let nearest = out.ancestors().find(|a| a.exists()).ok_or_else(|| Refusal::named(R_NOT_WRITABLE.into()))?;
    let writable = std::fs::metadata(nearest).is_ok_and(|m| m.is_dir() && !m.permissions().readonly());
    if !writable {
        return Err(Refusal::named(R_NOT_WRITABLE.into()));
    }
    let Some(idd) = galeed_store::places::identity_dir(data, addr) else {
        return Err(Refusal::named(R_BAD_ADDR.into()));
    };
    no_key_material(&idd)
}

pub const R_NOT_ABSOLUTE: &str = "destination-not-absolute";
pub const R_NOT_WRITABLE: &str = "destination-not-writable";

pub fn archive(data: &Path, addr: &str, out: &Path, w: &crate::exit::Wire<'_>) -> Result<bundle::Exported, Refusal> {
    let local = || exit_local(data, addr, out);
    crate::exit::gate(data, addr, crate::exit::Act::Archive, w, &local)?;
    local()?;
    export_checked(data, addr, out)
}

pub fn no_key_material(dir: &Path) -> Result<(), Refusal> {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            if name == places::VAULT || name.starts_with(crate::actions::KEYSTORE_PREFIX) {
                return Err(Refusal::KeyMaterial(name));
            }
            let Ok(bytes) = std::fs::read(&p) else { continue };
            if looks_like_key(&bytes) {
                return Err(Refusal::KeyMaterial(name));
            }
        }
    }
    Ok(())
}

fn looks_like_key(bytes: &[u8]) -> bool {
    let text = String::from_utf8_lossy(bytes);
    (text.contains("\"ciphertext\"") && text.contains("\"kdfparams\""))
        || (text.contains("\"master_by_pin\"") && text.contains("\"key_by_master\""))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bundle {
    pub seat: String,
    pub address: String,
    pub entries: usize,
    pub at: PathBuf,
}

pub fn bundles_at(dir: &Path) -> Vec<Bundle> {
    let mut out = Vec::new();
    let mut look = |at: &Path| {
        if let Ok(h) = head_of_bundle(at) {
            if let Some(addr) = bundle_address(at) {
                out.push(Bundle { seat: String::new(), address: addr, entries: h.entries, at: at.to_path_buf() });
            }
        }
    };
    look(dir);
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) {
            look(&e.path());
        }
    }
    out.sort_by(|a, b| a.address.cmp(&b.address));
    out
}


pub fn bundles_for(dir: &Path, vault: Option<&crate::state::KeyTable>) -> Vec<Bundle> {
    let mut out = bundles_at(dir);
    for b in &mut out {
        if let Some(id) = vault.and_then(|v| v.find(&b.address)) {
            b.seat = id.seat.to_string();
        }
    }
    out
}

fn bundle_address(at: &Path) -> Option<String> {
    let raw = galeed_store::local::read(&at.join(galeed_store::places::BUNDLE_MANIFEST)).ok()?;
    let v = galeed::json::read_open(&raw)?;
    v.get(galeed_cli::bundle::KEY_IDENTITY).and_then(Value::as_str).map(str::to_string)
}

pub fn head_of_bundle(from: &Path) -> Result<Head, Refusal> {
    let dir = from.join(places::LEDGER);
    if !galeed_store::local::is_dir(&dir) {
        return Ok(Head { entries: 0, digest: String::new(), last: String::new() });
    }
    let pile = strict(&dir)?;
    let mut acc = Vec::new();
    for d in pile.digests() {
        acc.extend_from_slice(d.as_bytes());
    }
    Ok(Head { entries: pile.entries.len(), digest: galeed::hexform::encode(&galeed::cryptox::sha256(&acc)), last: pile.names.last().cloned().unwrap_or_default() })
}

pub fn hand_over(data: &Path, addr: &str, lock: crate::lock::Mode, machine: &str, out: &Path) -> Result<Head, Refusal> {
    if let Some(root) = root(data, addr)? {
        if let galeed_seal::handover::Pen::Handed { id, after } = crate::pen::pen_of(data, &root)? {
            let items = strict_or_empty(&ledger_of(data, addr)?)?.entries;
            galeed_cli::handoff::write_file(out, &items, &galeed_seal::handover::Note { id, after }).map_err(|u| Refusal::named(crate::lang::with_detail(u.code(), u.subject())))?;
            return head(data, addr);
        }
    }
    let before = head(data, addr)?;
    let (note, root) = crate::pen::hand_off(lock, data, addr, machine)?;
    let items = strict_or_empty(&ledger_of(data, addr)?)?.entries;
    if !galeed_seal::handover::Form::one_line(&galeed_cli::handoff::Zk, &items) {
        return Err(Refusal::named(R_NOT_ONE_LINE.to_string()));
    }
    galeed_cli::handoff::write_file(out, &items, &note).map_err(|u| Refusal::named(crate::lang::with_detail(u.code(), u.subject())))?;
    let take_back = |r: Refusal| {
        let _ = galeed_store::local::remove_file(out);
        r
    };
    if head(data, addr)? != before {
        return Err(take_back(Refusal::named(R_MOVED_WHILE_EXPORTING.into())));
    }
    crate::pen::hand_off_done(data, &root, &note).map_err(take_back)?;
    crate::desk_trace::mark(galeed::marks::Feature::H3);
    Ok(before)
}

pub fn only_account(data: &Path) -> Result<String, Refusal> {
    let held: Vec<String> = galeed_store::local::seats(data)
        .unwrap_or_default()
        .into_iter()
        .map(|s| s.to_ascii_lowercase())
        .filter(|s| places::ledger_dir(data, s).is_some_and(|d| galeed_store::local::list(&d).is_ok_and(|l| !l.is_empty())))
        .collect();
    match held.as_slice() {
        [one] => Ok(one.clone()),
        _ => Err(Refusal::named(crate::lang::with_detail(R_WHICH_ACCOUNT, held.join(" ")))),
    }
}

pub const R_WHICH_ACCOUNT: &str = "which-account";

pub fn is_handoff(at: &Path) -> bool {
    if galeed_store::local::is_dir(at) {
        return false;
    }
    galeed_cli::handoff::read_file(at).is_ok() || at.extension().is_some_and(|e| e == galeed_glue::container::EXT_HAND)
}

pub fn bundle_name(addr: &str, now: u64) -> String {
    format!("archive-{}-{now}", addr.trim().to_ascii_lowercase())
}

pub fn handoff_at(dir: &Path, addr: &str, now: u64) -> PathBuf {
    dir.join(format!("handoff-{}-{now}.{}", addr.trim().to_ascii_lowercase(), galeed_glue::container::EXT_HAND))
}

pub const R_NOT_ONE_LINE: &str = "handoff-not-one-line";

pub const R_HANDOFF_UNREAD: &str = "handoff-unread";

pub fn take_over(data: &Path, addr: &str, lock: crate::lock::Mode, machine: &str, file: &Path) -> Result<Received, Refusal> {
    let (entries, _) = galeed_cli::handoff::read_file(file).map_err(|u| Refusal::named(crate::lang::with_detail(R_HANDOFF_UNREAD, u.token.clone())))?;
    let addr = landing(data, addr, &genesis_signer(&entries).unwrap_or_default(), &entries)?;
    crate::desk_port::importing(data, || take_over_now(data, &addr, lock, machine, file))
}

fn take_over_now(data: &Path, addr: &str, lock: crate::lock::Mode, machine: &str, file: &Path) -> Result<Received, Refusal> {
    let (theirs, note, checked, root) = handoff_in(data, addr, file)?;
    let bad: Vec<String> = checked.refused.iter().chain(checked.foreign.iter()).cloned().collect();
    let mine: Vec<[u8; 32]> = strict_or_empty(&ledger_of(data, addr)?)?.entries.iter().map(|b| galeed::entry::entry_id(b)).collect();
    let ids: Vec<[u8; 32]> = theirs.iter().map(|b| galeed::entry::entry_id(b)).collect();
    let pen_was = crate::pen::pen_of(data, &root)?;
    let pen = match galeed_seal::handover::take(&Lined(bad.is_empty()), &pen_was, &mine, &note, &ids) {
        Ok((_, pen)) => pen,
        Err(galeed_seal::handover::Refusal::Ahead(_)) => return Err(Refusal::HeadMismatch),
        Err(galeed_seal::handover::Refusal::NotOneLine) => return Err(Refusal::named(crate::lang::with_detail(R_FOREIGN, bad.join(" ")))),
        Err(galeed_seal::handover::Refusal::NotBack { .. } | galeed_seal::handover::Refusal::Handed(_)) => return Err(Refusal::named(R_NOT_BACK.to_string())),
    };
    land_handoff(data, addr, lock, machine, &root, pen_was, pen, &checked)
}


fn handoff_in(data: &Path, addr: &str, file: &Path) -> Result<(Vec<Vec<u8>>, galeed_seal::handover::Note, Admitted, [u8; 32]), Refusal> {
    let (mut theirs, note) = galeed_cli::handoff::read_file(file).map_err(|u| Refusal::named(crate::lang::with_detail(R_HANDOFF_UNREAD, u.detail.map_or(u.token.clone(), |d| format!("{} {d}", u.token)))))?;
    theirs.sort_by_key(|b| galeed::entry::check(b).map(|e| e.seq).unwrap_or(u64::MAX));
    let incoming: Vec<(String, Vec<u8>)> = theirs.iter().map(|b| (galeed::hexform::encode(&galeed::entry::entry_id(b)), b.clone())).collect();
    let checked = admit(data, addr, &incoming)?;
    let Some(root) = root_among(&theirs) else { return Err(Refusal::named(R_NOT_ONE_LINE.to_string())) };
    Ok((theirs, note, checked, root))
}

#[allow(clippy::too_many_arguments)]
fn land_handoff(data: &Path, addr: &str, lock: crate::lock::Mode, machine: &str, root: &[u8; 32], pen_was: galeed_seal::handover::Pen, pen: galeed_seal::handover::Pen, checked: &Admitted) -> Result<Received, Refusal> {
    let (had, waited) = (crate::pen::mark_bytes(data, addr)?, crate::pen::is_pending(data, addr));
    let owes = crate::pen::receive(lock, data, addr, machine)?;
    let into = ledger_of(data, addr)?;
    let (mut entries, mut idempotent) = (0usize, 0usize);
    let landed = (|| -> Result<(), String> {
        galeed_store::local::create_dir_all(&into).map_err(|e| e.to_string())?;
        for (name, id, bytes) in &checked.admitted {
            let at = places::entry_name(id).ok_or_else(|| crate::lang::with_detail("E_NAME", name))?;
            match galeed_store::local::append(&into, &at, bytes).map_err(|e| crate::lang::with_detail(e.code.as_str(), name))? {
                galeed_store::Stored::Written => entries += 1,
                galeed_store::Stored::AlreadyThere => idempotent += 1,
            }
        }
        crate::pen::set_pen(data, root, pen).map_err(|r| r.name().to_string())
    })();
    if let Err(why) = landed {
        let unreturned = crate::pen::put_back(data, addr, had.as_deref()).is_err() || (waited && crate::pen::mark_pending(data, addr).is_err()) || crate::pen::set_pen(data, root, pen_was).is_err() || (owes && crate::pen::not_received(data, addr).is_err());
        return Err(Refusal::named(if unreturned { crate::lang::with_detail(&why, PEN_UNRETURNED) } else { why }));
    }
    crate::desk_trace::mark(galeed::marks::Feature::H3);
    Ok(Received { entries, idempotent, head: head(data, addr)?, machine: machine.to_string(), account: addr.to_string() })
}

pub const R_MOVED_WHILE_EXPORTING: &str = "ledger-moved-while-exporting";

pub fn receive(data: &Path, addr: &str, lock: crate::lock::Mode, machine: &str, from: &Path) -> Result<Received, Refusal> {
    let addr = paper_of_bundle(data, addr, from)?;
    crate::desk_port::importing(data, || receive_now(data, &addr, lock, machine, from))
}

pub fn restore_own(addr: &str, from: &Path) -> Result<(), Refusal> {
    match Handoff::open(from).ok().and_then(|h| bundle_address(h.dir())) {
        Some(paper) if !paper.eq_ignore_ascii_case(addr) => Err(Refusal::named(crate::lang::with_detail(R_PAPER_OTHER, &paper))),
        _ => Ok(()),
    }
}

fn paper_of_bundle(data: &Path, asked: &str, from: &Path) -> Result<String, Refusal> {
    let handoff = Handoff::open(from)?;
    let paper = bundle_address(handoff.dir()).ok_or_else(|| Refusal::named(R_PAPER_NAMELESS.to_string()))?;
    let (carried, _) = bundle::read_bundle(handoff.dir(), &paper).map_err(|e| Refusal::named(e.kind().to_string()))?;
    let entries: Vec<Vec<u8>> = carried_entries(&carried).into_iter().map(|(_, b)| b).collect();
    landing(data, asked, &paper, &entries)
}

fn receive_now(data: &Path, addr: &str, lock: crate::lock::Mode, machine: &str, from: &Path) -> Result<Received, Refusal> {
    let handoff = Handoff::open(from)?;
    let (carried, manifest) = bundle::read_bundle(handoff.dir(), addr).map_err(|e| Refusal::named(e.kind().to_string()))?;
    let local = strict_or_empty(&ledger_of(data, addr)?)?;
    let incoming = carried_entries(&carried);
    let checked = admit(data, addr, &incoming)?;
    let bad: Vec<String> = checked.refused.iter().chain(checked.foreign.iter()).cloned().collect();
    let theirs: Vec<[u8; 32]> = incoming.iter().map(|(_, b)| galeed::entry::entry_id(b)).collect();
    let mine: Vec<[u8; 32]> = local.entries.iter().map(|b| galeed::entry::entry_id(b)).collect();
    let root = root_among(&incoming.iter().map(|(_, b)| b.clone()).collect::<Vec<_>>()).or_else(|| root_among(&local.entries));
    let not_back = || Refusal::named(R_NOT_BACK.to_string());
    let (root, pen_was, pen_now): (Option<[u8; 32]>, Option<galeed_seal::handover::Pen>, Option<galeed_seal::handover::Pen>) = match &handoff.note {
        Some(_) => return Err(Refusal::named(R_RECEIVE_HANDOFF.to_string())),
        None => {
            if let Some(r) = root {
                if galeed_seal::handover::may_write(&crate::pen::pen_of(data, &r)?).is_err() {
                    return Err(not_back());
                }
            }
            if mine.iter().any(|m| !theirs.contains(m)) {
                return Err(Refusal::HeadMismatch);
            }
            if !bad.is_empty() {
                return Err(Refusal::named(crate::lang::with_detail(R_FOREIGN, bad.join(" "))));
            }
            (None, None, None)
        }
    };
    let (had, waited) = (crate::pen::mark_bytes(data, addr)?, crate::pen::is_pending(data, addr));
    let owes = crate::pen::receive(lock, data, addr, machine)?;
    let pen_set = match (&root, pen_now) {
        (Some(r), Some(p)) => crate::pen::set_pen(data, r, p),
        _ => Ok(()),
    };
    let placed = match pen_set {
        Err(e) => Err(e.name().to_string()),
        Ok(()) => bundle::place_checked(data, addr, &carried, manifest, false).map_err(|e| e.kind().to_string()),
    };
    let got = match placed {
        Ok(got) => got,
        Err(e) => {
            let unreturned = crate::pen::put_back(data, addr, had.as_deref()).is_err()
                || (waited && crate::pen::mark_pending(data, addr).is_err())
                || matches!((&root, pen_was), (Some(r), Some(p)) if crate::pen::set_pen(data, r, p).is_err())
                || (owes && crate::pen::not_received(data, addr).is_err());
            let why = e;
            return Err(Refusal::named(if unreturned { crate::lang::with_detail(&why, PEN_UNRETURNED) } else { why }));
        }
    };
    crate::desk_trace::mark(galeed::marks::Feature::H3);
    Ok(Received { entries: got.entries, idempotent: got.idempotent, head: head(data, addr)?, machine: machine.to_string(), account: addr.to_string() })
}

pub const PEN_UNRETURNED: &str = "pen-unreturned";

pub const R_RECEIVE_HANDOFF: &str = "receive-is-handoff";

pub const R_NOT_BACK: &str = "handoff-not-back";

pub const R_NO_NOTE: &str = "handoff-note-unread";

struct Handoff {
    folder: Option<std::path::PathBuf>,
    unpacked: Option<galeed_glue::read::Unpacked>,
    note: Option<galeed_seal::handover::Note>,
}

fn note_unread(e: std::io::Error) -> Result<Option<galeed_seal::handover::Note>, Refusal> {
    Err(Refusal::named(crate::lang::with_detail(R_NO_NOTE, e)))
}


impl Handoff {
    fn open(from: &Path) -> Result<Handoff, Refusal> {
        let (folder, unpacked) = if galeed_glue::container::is_container_at(from) {
            let u = galeed_glue::read::unpack(from).map_err(|b| Refusal::named(format!("{b:?}")))?;
            (None, Some(u))
        } else {
            (Some(from.to_path_buf()), None)
        };
        let dir = folder.as_deref().or(unpacked.as_ref().map(|u| u.dir.as_path())).unwrap_or(from).to_path_buf();
        let note = match galeed_store::local::read_plain(&dir.join(galeed_glue::names::HANDOFF_NOTE)) {
            Ok(bytes) => Some(galeed_seal::handover::Note::of(&bytes).ok_or_else(|| Refusal::named(R_NO_NOTE.to_string()))?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => note_unread(e)?,
        };
        Ok(Handoff { folder, unpacked, note })
    }

    fn dir(&self) -> &Path {
        match (&self.folder, &self.unpacked) {
            (Some(f), _) => f,
            (None, Some(u)) => &u.dir,
            (None, None) => Path::new(""),
        }
    }
}

struct Lined(bool);

impl galeed_seal::handover::Form for Lined {
    type Entry = [u8; 32];
    fn id(&self, e: &[u8; 32]) -> [u8; 32] {
        *e
    }
    fn one_line(&self, _all: &[[u8; 32]]) -> bool {
        self.0
    }
}

fn strict_or_empty(dir: &Path) -> Result<Read1, Refusal> {
    if !galeed_store::local::is_dir(dir) {
        return Ok(Read1::default());
    }
    strict(dir)
}

pub(crate) fn carried_entries(carried: &[(String, Vec<u8>)]) -> Vec<(String, Vec<u8>)> {
    let prefix = places::ledger_prefix();
    carried
        .iter()
        .filter_map(|(rel, b)| {
            let rest = rel.strip_prefix(&prefix)?;
            (!rest.contains('/') && places::entry_id_of(rest).is_some()).then(|| (rest.to_string(), b.clone()))
        })
        .collect()
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Received {
    pub entries: usize,
    pub idempotent: usize,
    pub head: Head,
    pub machine: String,
    pub account: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Ok,
    No(String),
    Unread(String),
}

impl Step {
    fn face(&self) -> Value {
        match self {
            Step::Ok => Value::Str("ok".into()),
            Step::No(why) => Value::Str(format!("no:{why}")),
            Step::Unread(why) => Value::Str(format!("unread:{why}")),
        }
    }
    pub fn passed(&self) -> bool {
        matches!(self, Step::Ok)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Restored {
    pub version: Step,
    pub verified: Step,
    pub anchors: Step,
    pub audit: Step,
    pub entries: usize,
    pub missing: Vec<String>,
    pub verdict: Option<String>,
}

impl Restored {
    pub fn complete(&self) -> bool {
        self.version.passed() && self.verified.passed() && self.anchors.passed() && self.audit.passed() && self.verdict.as_deref() == Some(COMPLETE)
    }

    pub fn face(&self) -> Value {
        Value::Obj(vec![
            ("anchors".to_string(), self.anchors.face()),
            ("audit".to_string(), self.audit.face()),
            ("complete".to_string(), Value::Bool(self.complete())),
            ("entries".to_string(), Value::Int(self.entries as u64)),
            ("missing".to_string(), Value::Arr(self.missing.iter().map(|m| Value::Str(m.clone())).collect())),
            ("verdict".to_string(), self.verdict.clone().map_or(Value::Null, Value::Str)),
            ("verified".to_string(), self.verified.face()),
            ("version".to_string(), self.version.face()),
        ])
    }
}

pub const COMPLETE: &str = "COMPLETE";

pub const PENDING_UNMARKED: &str = "restore.pending-unmarked";

pub fn restore(data: &Path, addr: &str, from: &Path, scan_input: impl FnOnce(&Path, &str) -> Option<Value>) -> Restored {
    crate::desk_port::importing(data, || restore_now(data, addr, from, scan_input))
}

fn restore_now(data: &Path, addr: &str, from: &Path, scan_input: impl FnOnce(&Path, &str) -> Option<Value>) -> Restored {
    let mut r = Restored { version: Step::Ok, verified: Step::Ok, anchors: Step::Ok, audit: Step::Ok, entries: 0, missing: Vec::new(), verdict: None };

    let read_in = bundle::read_bundle(from, addr);
    let carried = match read_in {
        Ok((bytes, manifest)) => (bytes, manifest),
        Err(e) => {
            r.version = Step::No(e.kind().to_string());
            r.verified = Step::No("not-run".into());
            r.anchors = Step::No("not-run".into());
            r.audit = Step::No("not-run".into());
            return r;
        }
    };

    let checked = match admit(data, addr, &carried_entries(&carried.0)) {
        Ok(c) => c,
        Err(e) => {
            r.verified = Step::No(e.spelled());
            r.anchors = Step::No("not-run".into());
            r.audit = Step::No("not-run".into());
            return r;
        }
    };
    r.missing.extend(checked.refused.iter().cloned());
    r.missing.extend(checked.foreign.iter().cloned());
    if !r.missing.is_empty() {
        r.verified = Step::No(if checked.foreign.is_empty() { "entry".into() } else { R_FOREIGN.into() });
        r.anchors = Step::No("not-run".into());
        r.audit = Step::No("not-run".into());
        return r;
    }
    if let Err(e) = one_line_with(data, addr, &checked.admitted.iter().map(|(_, _, b)| b.clone()).collect::<Vec<_>>()) {
        r.verified = Step::No(e.spelled());
        r.anchors = Step::No("not-run".into());
        r.audit = Step::No("not-run".into());
        return r;
    }

    let held = || {
        let d = galeed_store::places::ledger_dir(data, addr)?;
        match galeed_store::local::list(&d) {
            Ok(l) => Some(l.into_iter().filter(|c| !c.dir && !c.raw).count()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(0),
            Err(_) => None,
        }
    };
    let before = held();
    let wrote_here = crate::pen::mark_of(data, addr).is_some() && before.is_some_and(|n| n > 0);
    let marked_here = !wrote_here && !crate::pen::is_pending(data, addr);
    if marked_here {
        if let Err(e) = crate::pen::mark_pending(data, addr) {
            r.version = Step::No(crate::lang::with_detail(PENDING_UNMARKED, e.name()));
            r.anchors = Step::No("not-run".into());
            r.audit = Step::No("not-run".into());
            return r;
        }
    }
    match bundle::place_checked(data, addr, &carried.0, carried.1, false) {
        Ok(got) => r.entries = got.entries,
        Err(e) => {
            let landed_none = before.is_some() && held() == before;
            let back = if marked_here && landed_none { crate::pen::clear_pending(data, addr).err() } else { None };
            r.version = Step::No(match back {
                Some(why) => crate::lang::with_detail(e.kind(), crate::lang::with_detail(PENDING_UNMARKED, why)),
                None => e.kind().to_string(),
            });
            r.anchors = Step::No("not-run".into());
            r.audit = Step::No("not-run".into());
            return r;
        }
    }

    crate::desk_trace::mark(galeed::marks::Feature::H4);
    let scanned = scan_input(data, addr);
    match scanned.as_ref().and_then(galeed::audit::read_input) {
        None => {
            r.anchors = Step::Unread("no-scan-input".into());
            r.audit = Step::Unread("no-scan-input".into());
        }
        Some(input) => {
            let (anchors, audit, verdict) = restore_steps(&galeed::audit::audit(&input));
            r.anchors = anchors;
            r.audit = audit;
            r.verdict = Some(verdict);
        }
    }
    r
}

pub fn restore_steps(report: &Value) -> (Step, Step, String) {
    let verdict = report.get(galeed::tokens::Key::LabelKey.as_str()).and_then(Value::as_str).unwrap_or_default().to_string();
    let missing = galeed::tokens::Key::Missing.as_str();
    let anchors = match report.get(missing) {
        Some(Value::Arr(rows)) if rows.is_empty() => Step::Ok,
        Some(Value::Arr(rows)) => Step::No(format!("missing:{}", rows.len())),
        _ => Step::Unread("no-missing".into()),
    };
    let audit = if verdict == COMPLETE { Step::Ok } else { Step::No(verdict.clone()) };
    (anchors, audit, verdict)
}

#[cfg(test)]
mod handoff_note_tests {
    #[test]
    fn a_note_that_does_not_read_is_said_by_its_name() {
        let d = std::env::temp_dir().join(format!("gl-note-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join(galeed_glue::names::HANDOFF_NOTE)).unwrap();
        match super::Handoff::open(&d) {
            Err(r) => assert!(r.name().starts_with(super::R_NO_NOTE), "{}", r.name()),
            Ok(_) => panic!("a note that does not read is no handoff and no restore"),
        }
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        assert!(super::Handoff::open(&d).is_ok_and(|h| h.note.is_none()), "no note there: a restore's bundle");
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod restore_step_tests {
    use super::*;

    #[test]
    fn steps_three_and_four_read_the_reports_own_members() {
        let rep = |label: &str, missing: usize| {
            Value::Obj(vec![
                ("label".into(), Value::Str(label.into())),
                ("missing".into(), Value::Arr((0..missing).map(|i| Value::Obj(vec![("hash".into(), Value::Str(format!("0x{i:064x}")))])).collect())),
            ])
        };
        assert_eq!(restore_steps(&rep(COMPLETE, 0)), (Step::Ok, Step::Ok, COMPLETE.to_string()));
        assert_eq!(restore_steps(&rep("GAPS", 2)), (Step::No("missing:2".into()), Step::No("GAPS".into()), "GAPS".to_string()));
        let (a, _, v) = restore_steps(&Value::Obj(vec![]));
        assert_eq!((a, v), (Step::Unread("no-missing".into()), String::new()));
    }
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adopted {
    pub version: Option<u64>,
    pub taken: usize,
    pub already: usize,
    pub refused: Vec<String>,
    pub foreign: Vec<String>,
    pub skipped: Vec<String>,
}

impl Adopted {
    pub fn face(&self) -> Value {
        let strs = |v: &Vec<String>| Value::Arr(v.iter().map(|x| Value::Str(x.clone())).collect());
        Value::Obj(vec![
            ("already".to_string(), Value::Int(self.already as u64)),
            ("foreign".to_string(), strs(&self.foreign)),
            ("refused".to_string(), strs(&self.refused)),
            ("skipped".to_string(), strs(&self.skipped)),
            ("taken".to_string(), Value::Int(self.taken as u64)),
            ("version".to_string(), self.version.map_or(Value::Null, Value::Int)),
        ])
    }
}

pub fn adopt(data: &Path, addr: &str, from: &Path) -> Result<Adopted, Refusal> {
    let into = ledger_of(data, addr)?;
    adopt_gates(data, addr, &into)?;
    crate::desk_port::importing(data, || adopt_now(data, addr, from))
}

fn adopt_gates(data: &Path, addr: &str, into: &Path) -> Result<(), Refusal> {
    let refused = |face: galeed::json::Value| Refusal::named(galeed_cli::codes::said_by(&face).unwrap_or_else(|| "other".to_string()));
    crate::pen::here(data, addr)?;
    if let Some(face) = galeed_store::local::pile(into).ok().and_then(|p| galeed_cli::v1::handed_here(&p.items)) {
        return Err(refused(face));
    }
    Ok(())
}


pub fn one_line_with(data: &Path, addr: &str, incoming: &[Vec<u8>]) -> Result<(), Refusal> {
    let mut all = strict_or_empty(&ledger_of(data, addr)?)?.entries;
    for b in incoming {
        if !all.contains(b) {
            all.push(b.clone());
        }
    }
    if all.is_empty() || galeed_seal::handover::Form::one_line(&galeed_cli::handoff::Zk, &all) {
        Ok(())
    } else {
        Err(Refusal::named(R_NOT_ONE_LINE.to_string()))
    }
}

fn adopt_now(data: &Path, addr: &str, from: &Path) -> Result<Adopted, Refusal> {
    let (pile, skipped) = outside(from)?;
    let into = ledger_of(data, addr)?;
    let mut got = Adopted { version: places::format_version_of(&galeed_store::local::read(&from.join(places::FORMAT)).unwrap_or_default()), taken: 0, already: 0, refused: Vec::new(), foreign: Vec::new(), skipped };
    let incoming: Vec<(String, Vec<u8>)> = pile.names.iter().cloned().zip(pile.entries.iter().cloned()).collect();
    let checked = admit(data, addr, &incoming)?;
    one_line_with(data, addr, &checked.admitted.iter().map(|(_, _, b)| b.clone()).collect::<Vec<_>>())?;
    got.refused = checked.refused;
    got.foreign = checked.foreign;
    for (name, id, bytes) in &checked.admitted {
        match places::entry_name(id).ok_or_else(|| galeed_store::Trouble::named(galeed_store::Code::BadName, id.to_string())).and_then(|n| galeed_store::local::append(&into, &n, bytes)) {
            Ok(galeed_store::Stored::Written) => {
                crate::desk_trace::mark(galeed::marks::Feature::H5);
                got.taken += 1;
            }
            Ok(galeed_store::Stored::AlreadyThere) => got.already += 1,
            Err(e) => return Err(Refusal::named(crate::lang::with_detail(e.code.as_str(), name))),
        }
    }
    Ok(got)
}


#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(_: &crate::desk_port::bench::Turn, n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("galeed-archive-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const ADDR: &str = "0x2222222222222222222222222222222222222222";

    #[test]
    fn a_bundle_with_key_material_is_never_written_out() {
        let turn = crate::desk_port::bench::turn();
        let d = tmp(&turn, "keymat");
        bed(&d, ADDR).unwrap();
        let idd = places::identity_dir(&d, ADDR).unwrap();
        std::fs::write(idd.join(format!("{}{ADDR}.json", crate::actions::KEYSTORE_PREFIX)), b"{}").unwrap();
        let out = d.join("out");
        assert!(matches!(export_checked(&d, ADDR, &out), Err(Refusal::KeyMaterial(_))), "扫出钥料即不导出");
        assert!(!out.exists(), "半份带钥料的束不许留在盘上");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_refused_archive_never_deletes_what_it_did_not_write() {
        let turn = crate::desk_port::bench::turn();
        let d = tmp(&turn, "keymat-dest");
        bed(&d, ADDR).unwrap();
        let idd = places::identity_dir(&d, ADDR).unwrap();
        std::fs::write(idd.join(format!("{}{ADDR}.json", crate::actions::KEYSTORE_PREFIX)), b"{}").unwrap();
        let out = d.join("mirror-disk");
        std::fs::create_dir_all(&out).unwrap();
        let older = out.join("上一次的备份.json");
        std::fs::write(&older, b"user's own bytes").unwrap();
        assert!(matches!(export_checked(&d, ADDR, &out), Err(Refusal::KeyMaterial(_))));
        assert_eq!(std::fs::read(&older).unwrap(), b"user's own bytes", "拒的那一趟不许删用户自己的档");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_paper_decides_whether_it_is_an_archive_or_a_handoff() {
        let turn = crate::desk_port::bench::turn();
        let d = tmp(&turn, "paper-kind");
        bed(&d, ADDR).unwrap();
        let out = d.join("bundle");
        export_checked(&d, ADDR, &out).unwrap();
        assert!(!is_handoff(&out), "an archive's folder");
        let live = tmp(&turn, "paper-kind-live");
        bed(&live, ADDR).unwrap();
        let got = receive(&live, "", crate::lock::Mode::Writer, &crate::lock::this_machine().expect("this machine's mark"), &out);
        assert!(got.is_ok(), "received by the paper's own account: {got:?}");
        let hand = d.join("x.glhand");
        std::fs::write(&hand, b"not yet a handoff").unwrap();
        assert!(is_handoff(&hand), "named a handoff by its extension");
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&live);
    }

    #[test]
    fn receiving_refuses_a_handoff_by_name() {
        let turn = crate::desk_port::bench::turn();
        let d = tmp(&turn, "receive-handoff");
        bed(&d, ADDR).unwrap();
        let out = d.join("bundle");
        export_checked(&d, ADDR, &out).unwrap();
        let note = galeed_seal::handover::Note { id: galeed_seal::handover::HandId([7; 16]), after: None };
        std::fs::write(out.join(galeed_glue::names::HANDOFF_NOTE), note.bytes()).unwrap();
        let live = tmp(&turn, "receive-handoff-live");
        bed(&live, ADDR).unwrap();
        match receive(&live, ADDR, crate::lock::Mode::Writer, "m", &out) {
            Err(r) => assert_eq!(r.name(), R_RECEIVE_HANDOFF),
            Ok(_) => panic!("a handoff is not received"),
        }
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&live);
    }

    #[test]
    fn a_bad_bundle_stops_the_restore_at_the_first_step() {
        let turn = crate::desk_port::bench::turn();
        let d = tmp(&turn, "bad");
        bed(&d, ADDR).unwrap();
        let from = d.join("bundle");
        std::fs::create_dir_all(&from).unwrap();
        std::fs::write(from.join(places::BUNDLE_MANIFEST), br#"{"formatVersion":99}"#).unwrap();
        let r = restore(&d, ADDR, &from, |_, _| None);
        assert!(matches!(r.version, Step::No(_)), "版本认不得即第一步就停");
        assert!(!r.complete(), "没跑完的绝不说「完了」");
        assert!(matches!(r.verified, Step::No(_)));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_restore_without_a_scan_input_says_unread_and_is_never_complete() {
        let turn = crate::desk_port::bench::turn();
        let d = tmp(&turn, "unread");
        bed(&d, ADDR).unwrap();
        let out = d.join("bundle");
        export_checked(&d, ADDR, &out).unwrap();
        let r = restore(&d, ADDR, &out, |_, _| None);
        assert!(r.version.passed() && r.verified.passed(), "前两步离线也走得完");
        assert!(matches!(r.anchors, Step::Unread(_)) && matches!(r.audit, Step::Unread(_)), "链上那两步读不到即说读不到");
        assert!(!r.complete(), "读不到不算过");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_poisoned_bundle_never_reaches_the_live_ledger() {
        let turn = crate::desk_port::bench::turn();
        let src = tmp(&turn, "poison-src");
        let live = tmp(&turn, "poison-live");
        bed(&src, ADDR).unwrap();
        let led = places::ledger_dir(&src, ADDR).unwrap();
        std::fs::create_dir_all(&led).unwrap();
        let id = format!("0x{}", "0".repeat(64));
        std::fs::write(led.join(places::entry_file(&id).unwrap()), br#"{"not":"an envelope"}"#).unwrap();
        let out = src.join("bundle");
        export_checked(&src, ADDR, &out).unwrap();

        bed(&live, ADDR).unwrap();
        let r = restore(&live, ADDR, &out, |_, _| None);
        assert!(r.version.passed(), "束自己的形与清单是对得上的");
        assert!(matches!(r.verified, Step::No(_)), "逐条重验那一步认出它:{:?}", r.verified);
        assert!(!r.complete());
        let live_led = places::ledger_dir(&live, ADDR).unwrap();
        let landed: Vec<String> = std::fs::read_dir(&live_led)
            .map(|it| it.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| places::entry_id_of(n).is_some()).collect())
            .unwrap_or_default();
        assert!(landed.is_empty(), "验不过的条目一步也没进现役账本:{landed:?}");
        assert!(!live.join("restoring").exists(), "盘上不留任何待验位");
        let _ = std::fs::remove_dir_all(&src);
        let _ = std::fs::remove_dir_all(&live);
    }

    #[test]
    fn receiving_while_another_window_holds_the_lock_lands_nothing() {
        let turn = crate::desk_port::bench::turn();
        let src = tmp(&turn, "recv-src");
        let live = tmp(&turn, "recv-live");
        const ADDR: &str = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";
        const HERE: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        bed(&src, ADDR).unwrap();
        let led = places::ledger_dir(&src, ADDR).unwrap();
        std::fs::create_dir_all(&led).unwrap();
        let good = include_bytes!("testdata/entry-genesis.json").to_vec();
        let id = galeed::hexform::encode(&galeed::cryptox::sha256(&good));
        std::fs::write(led.join(places::entry_file(&id).unwrap()), &good).unwrap();
        let out = src.join("give.glhand");
        hand_over(&src, ADDR, crate::lock::Mode::Writer, "cccccccccccccccccccccccccccccccc", &out).unwrap();

        bed(&live, ADDR).unwrap();
        let before = entry_names(&live, ADDR);

        let e = take_over(&live, ADDR, crate::lock::Mode::Reader, HERE, &out).unwrap_err();
        assert!(matches!(e, Refusal::PenElsewhere(_)), "另一窗持锁即具名拒:{e:?}");
        assert_eq!(entry_names(&live, ADDR), before, "拒的那一趟现役账本一条也没多");
        assert_eq!(crate::pen::mark_of(&live, ADDR), None, "写者标一字未动");

        let got = take_over(&live, ADDR, crate::lock::Mode::Writer, HERE, &out).unwrap();
        assert_eq!(got.entries, 1, "{got:?}");
        assert_eq!(entry_names(&live, ADDR).len(), before.len() + 1);
        assert_eq!(crate::pen::mark_of(&live, ADDR).as_deref(), Some(HERE), "接上了即本机写");
        for d in [&src, &live] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    fn entry_names(root: &Path, addr: &str) -> Vec<String> {
        let dir = places::ledger_dir(root, addr).unwrap();
        let mut v: Vec<String> = std::fs::read_dir(&dir)
            .map(|it| it.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| places::entry_id_of(n).is_some()).collect())
            .unwrap_or_default();
        v.sort();
        v
    }

    #[test]
    fn the_ceremony_refuses_when_the_two_sides_diverged() {
        let turn = crate::desk_port::bench::turn();
        const ADDR: &str = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";
        let a = tmp(&turn, "hand-a");
        let b = tmp(&turn, "hand-b");
        bed(&a, ADDR).unwrap();
        bed(&b, ADDR).unwrap();
        const MA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        const MB: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let genesis = include_bytes!("testdata/entry-genesis.json").to_vec();
        let led_a = places::ledger_dir(&a, ADDR).unwrap();
        std::fs::create_dir_all(&led_a).unwrap();
        std::fs::write(led_a.join(places::entry_file(&galeed::hexform::encode(&galeed::cryptox::sha256(&genesis))).unwrap()), &genesis).unwrap();
        let (la, lb) = (crate::lock::Mode::Writer, crate::lock::Mode::Writer);
        assert_eq!(crate::pen::standing(la, &a, ADDR, MA), crate::pen::Mode::Writer);
        let out = a.join("handover.glhand");
        let head_a = hand_over(&a, ADDR, la, MA, &out).unwrap();
        assert_eq!(head_a.entries, 1);
        assert!(galeed_cli::handoff::read_file(&out).is_ok(), "交接档读得成(整本账与交接注)");
        assert!(!crate::pen::may_write(la, &a, ADDR, MA), "交出去之后甲不再写");

        let led = places::ledger_dir(&b, ADDR).unwrap();
        std::fs::create_dir_all(&led).unwrap();
        std::fs::write(led.join(places::entry_file("0x0000000000000000000000000000000000000000000000000000000000000001").unwrap()), br#"{"a":1}"#).unwrap();
        assert_eq!(take_over(&b, ADDR, lb, MB, &out).err(), Some(Refusal::HeadMismatch));
        assert_eq!(crate::pen::mark_of(&b, ADDR), None, "拒了就没接");

        std::fs::remove_file(led.join(places::entry_file("0x0000000000000000000000000000000000000000000000000000000000000001").unwrap())).unwrap();
        let got = take_over(&b, ADDR, lb, MB, &out).unwrap();
        assert!(crate::pen::may_write(lb, &b, ADDR, MB), "接上了才写");
        assert_eq!(got.head.entries, 1);

        assert_eq!(take_over(&a, ADDR, la, MA, &out).err().map(|r| r.name()), Some(R_NOT_BACK.to_string()), "自己那一份喂回来即拒");
        assert!(!crate::pen::may_write(la, &a, ADDR, MA), "笔仍在外");
        let back = b.join("handback.glhand");
        hand_over(&b, ADDR, lb, MB, &back).unwrap();
        take_over(&a, ADDR, la, MA, &back).unwrap();
        assert!(crate::pen::may_write(la, &a, ADDR, MA), "收回顺接件即复写");
        assert!(!crate::pen::may_write(lb, &b, ADDR, MB), "乙交回之后不再写");
        let _ = std::fs::remove_dir_all(&a);
        let _ = std::fs::remove_dir_all(&b);
    }

    #[test]
    fn an_old_layout_is_adopted_entry_by_entry_and_the_bad_bytes_are_named() {
        let turn = crate::desk_port::bench::turn();
        let d = tmp(&turn, "adopt");
        const OWNER: &str = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";
        bed(&d, OWNER).unwrap();
        bed(&d, ADDR).unwrap();
        let old = d.join("old-layout");
        std::fs::create_dir_all(&old).unwrap();
        let good = include_bytes!("testdata/entry-genesis.json").to_vec();
        let good_id = galeed::hexform::encode(&galeed::cryptox::sha256(&good));
        assert!(galeed::envelope::accept(&good).is_ok(), "夹具那一条本来就该过 K1 的信封门");
        std::fs::write(old.join(format!("{good_id}.json")), &good).unwrap();
        let bad = b"not a json entry".to_vec();
        let bad_id = galeed::hexform::encode(&galeed::cryptox::sha256(&bad));
        std::fs::write(old.join(format!("{bad_id}.json")), &bad).unwrap();
        std::fs::write(old.join("README.txt"), b"an old note").unwrap();

        let stranger = adopt(&d, ADDR, &old).unwrap();
        assert_eq!(stranger.taken, 0, "别的判官的条目一条也不收");
        assert_eq!(stranger.foreign, vec![format!("{good_id}.json")], "世系外的逐名列出");
        let got = adopt(&d, OWNER, &old).unwrap();
        assert_eq!(got.taken, 1, "过了的收进来");
        assert_eq!(got.refused.len(), 1, "不过的不收");
        assert!(got.refused[0].contains(&bad_id[2..10]), "不收的那一条逐名列出来");
        assert_eq!(got.skipped, vec!["README.txt".to_string()], "不是条目的档列出来且不动它");
        assert_eq!(std::fs::read(old.join("README.txt")).unwrap(), b"an old note");
        assert_eq!(std::fs::read(old.join(format!("{bad_id}.json"))).unwrap(), bad);
        let again = adopt(&d, OWNER, &old).unwrap();
        assert_eq!((again.taken, again.already), (0, 1));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    #[cfg(unix)]
    fn an_entry_the_ledger_does_not_take_stops_the_adoption_by_that_failure() {
        let turn = crate::desk_port::bench::turn();
        use std::os::unix::fs::PermissionsExt;
        let d = tmp(&turn, "adopt-disk");
        const OWNER: &str = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";
        bed(&d, OWNER).unwrap();
        let old = d.join("old-layout");
        std::fs::create_dir_all(&old).unwrap();
        let good = include_bytes!("testdata/entry-genesis.json").to_vec();
        let good_id = galeed::hexform::encode(&galeed::cryptox::sha256(&good));
        std::fs::write(old.join(format!("{good_id}.json")), &good).unwrap();
        let led = places::ledger_dir(&d, OWNER).unwrap();
        std::fs::create_dir_all(&led).unwrap();
        std::fs::set_permissions(&led, std::fs::Permissions::from_mode(0o500)).unwrap();
        let got = adopt(&d, OWNER, &old);
        std::fs::set_permissions(&led, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(got.is_err(), "盘不收即拒,不当成重验不过:{:?}", got.as_ref().map(|g| (g.taken, g.refused.clone())));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    #[cfg(unix)]
    fn a_restore_that_cannot_mark_the_account_waiting_lands_nothing() {
        let turn = crate::desk_port::bench::turn();
        use std::os::unix::fs::PermissionsExt;
        let src = tmp(&turn, "pending-src");
        let live = tmp(&turn, "pending-live");
        bed(&src, ADDR).unwrap();
        let out = src.join("bundle");
        export_checked(&src, ADDR, &out).unwrap();
        bed(&live, ADDR).unwrap();
        let mark = crate::pen::pending_path(&live, ADDR).unwrap();
        let writers = mark.parent().unwrap().to_path_buf();
        std::fs::create_dir_all(&writers).unwrap();
        std::fs::set_permissions(&writers, std::fs::Permissions::from_mode(0o500)).unwrap();
        let r = restore(&live, ADDR, &out, |_, _| None);
        std::fs::set_permissions(&writers, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(matches!(&r.version, Step::No(why) if why.starts_with(PENDING_UNMARKED)), "{:?}", r.version);
        assert!(!r.complete());
        assert_eq!(r.entries, 0, "标立不成即一条不落");
        assert!(!crate::pen::is_pending(&live, ADDR));
        let _ = std::fs::remove_dir_all(&src);
        let _ = std::fs::remove_dir_all(&live);
    }

    #[test]
    fn a_restored_ledger_this_machine_never_wrote_waits_to_be_received_whatever_its_mark() {
        let turn = crate::desk_port::bench::turn();
        const ADDR: &str = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";
        const HERE: &str = "cccccccccccccccccccccccccccccccc";
        let genesis = include_bytes!("testdata/entry-genesis.json").to_vec();
        let put = |d: &Path| {
            let led = places::ledger_dir(d, ADDR).unwrap();
            std::fs::create_dir_all(&led).unwrap();
            std::fs::write(led.join(places::entry_file(&galeed::hexform::encode(&galeed::cryptox::sha256(&genesis))).unwrap()), &genesis).unwrap();
        };
        let src = tmp(&turn, "never-src");
        bed(&src, ADDR).unwrap();
        put(&src);
        let out = src.join("bundle");
        export_checked(&src, ADDR, &out).unwrap();

        let fresh = tmp(&turn, "never-fresh");
        bed(&fresh, ADDR).unwrap();
        crate::pen::write_mark(&fresh, ADDR, HERE).unwrap();
        let r = restore(&fresh, ADDR, &out, |_, _| None);
        assert_eq!(r.entries, 1, "{:?}", r.version);
        assert!(crate::pen::is_pending(&fresh, ADDR), "本机标在而这一本本机一条没写过:待接收");

        let wrote = tmp(&turn, "never-wrote");
        bed(&wrote, ADDR).unwrap();
        crate::pen::write_mark(&wrote, ADDR, HERE).unwrap();
        put(&wrote);
        let r = restore(&wrote, ADDR, &out, |_, _| None);
        assert!(r.version.passed() && r.verified.passed(), "{:?} {:?}", r.version, r.verified);
        assert!(!crate::pen::is_pending(&wrote, ADDR), "本机写过的那一本照旧");
        for d in [src, fresh, wrote] {
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    #[test]
    fn the_ledger_head_is_computed_from_the_entries_themselves() {
        let turn = crate::desk_port::bench::turn();
        let d = tmp(&turn, "head");
        bed(&d, ADDR).unwrap();
        let h = head(&d, ADDR).unwrap();
        assert_eq!(h.entries, 0);
        assert_eq!(h.last, "");
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod restore_own_tests {
    use super::*;

    #[test]
    fn another_accounts_archive_is_refused_by_name_before_restoring() {
        let dir = std::env::temp_dir().join(format!("galeed-restore-own-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (mine, theirs) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000b2");
        assert!(restore_own(mine, &dir).is_ok(), "a folder naming no account goes on to the steps");
        let manifest = |who: &str| std::fs::write(dir.join(places::BUNDLE_MANIFEST), format!("{{\"{}\":\"{who}\"}}", galeed_cli::bundle::KEY_IDENTITY)).unwrap();
        manifest(theirs);
        assert_eq!(restore_own(mine, &dir).map_err(|r| r.name()), Err(crate::lang::with_detail(R_PAPER_OTHER, theirs)), "named, with the archive's account");
        manifest(mine);
        assert!(restore_own(mine, &dir).is_ok(), "its own archive goes on");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
