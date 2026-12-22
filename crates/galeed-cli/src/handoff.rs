use crate::args::Args;
use crate::codes::{Key, Reason};
use crate::handoff_own::ledger;
use crate::out::{self, s, Answer, Said};
use galeed::json::Value;
use galeed_seal::handover::{self, HandId, Note, Refusal};

pub const NOTE_FILE: &str = galeed_glue::names::HANDOFF_NOTE;

const KIT_NOTE: &str = "GALEED ledger handoff";

pub struct Zk;

impl handover::Form for Zk {
    type Entry = Vec<u8>;

    fn id(&self, e: &Vec<u8>) -> [u8; 32] {
        galeed::entry::entry_id(e)
    }

    fn one_line(&self, all: &[Vec<u8>]) -> bool {
        if all.iter().any(|b| galeed::entry::check(b).is_err()) {
            return false;
        }
        let Some(root) = all.iter().filter_map(|b| galeed::entry::check(b).ok()).find(|e| e.seq == 0).map(|e| e.author) else { return false };
        ledger::one_line(&root, all)
    }
}

fn root_id(items: &[Vec<u8>]) -> Option<[u8; 32]> {
    let roots: Vec<[u8; 32]> = items.iter().filter_map(|b| galeed::entry::check(b).ok()).filter(|e| e.seq == 0).map(|e| e.id).collect();
    match roots.as_slice() {
        [one] => Some(*one),
        _ => None,
    }
}

fn by_seq(mut items: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    items.sort_by_key(|b| galeed::entry::check(b).map(|e| e.seq).unwrap_or(u64::MAX));
    items
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn home_account(home: &crate::sealed::Opened) -> String {
    let key = format!("0x{}", home.author.trim_start_matches("0x").to_ascii_lowercase());
    galeed_store::local::root_of(std::path::Path::new(&home.ledger_root())).map(|data| crate::ledger::account_root(&data, &key)).unwrap_or_else(|| home.account().to_string())
}

enum Place {
    Dir(ledger::Writing),
    Home(crate::sealed::Opened),
}

fn place_machine(place: &Place) -> Result<std::path::PathBuf, Answer> {
    match place {
        Place::Home(home) => Ok(home.machine().to_path_buf()),
        Place::Dir(_) => crate::sealed::machine_here(),
    }
}

fn open_place(at: &str, create: bool) -> Result<(Place, Vec<Vec<u8>>), Answer> {
    if crate::sealed::is_home(at) {
        let home = crate::sealed::open(at, now_secs()).map_err(|t| crate::sealed::refused(&t))?;
        let items = home.items.clone();
        return Ok((Place::Home(home), items));
    }
    let dir = if create { ledger::create_to_write(at) } else { ledger::open_to_write(at) }.map_err(|t| crate::handoff_own::ledger_trouble(&t))?;
    let items = ledger::pile(&dir).map_err(|t| crate::handoff_own::ledger_trouble(&t))?;
    if let Some(root) = root_id(&items) {
        let machine = crate::sealed::machine_here()?;
        match galeed_seal::adopted::contains(&machine, &root) {
            Ok(false) => {}
            Ok(true) => return Err(out::denied(Reason::Adopted, vec![]).telling(Said::Adopted.text().to_string())),
            Err(t) => return Err(crate::sealed::refused(&t)),
        }
    }
    Ok((Place::Dir(dir), items))
}

pub fn hand_over(a: &Args) -> Answer {
    let at = a.need("ledger");
    let out_path = a.need("out");
    let (place, items) = match open_place(&at, false) {
        Ok(x) => x,
        Err(answer) => return answer,
    };
    if let Place::Home(home) = &place {
        if let Some(refused) = crate::sealedsend::hand_gates(home) {
            return refused;
        }
        if let Some(refused) = crate::vault_own::port().may_hand(home.machine(), &home_account(home)) {
            return out::verbatim(crate::cmd::exit_of(&refused), refused);
        }
    }
    let Some(root) = root_id(&items) else {
        return out::denied(if items.is_empty() { Reason::TipAbsent } else { Reason::TipForked }, vec![]);
    };
    if !handover::Form::one_line(&Zk, &items) {
        return out::denied(Reason::TipForked, vec![]);
    }
    let machine = match place_machine(&place) {
        Ok(m) => m,
        Err(answer) => return answer,
    };
    let mut pens = match galeed_seal::pens::read(&machine) {
        Ok(p) => p,
        Err(t) => return crate::sealed::refused(&t),
    };
    let key = match galeed_seal::pens::key_of(&machine, &root) {
        Ok(k) => k,
        Err(t) => return crate::sealed::refused(&t),
    };
    let before = pens.pen(&key);
    let fresh = match galeed_seal::trouble::random(16) {
        Ok(b) => HandId(b.try_into().unwrap_or([0u8; 16])),
        Err(_) => return out::unanswered(Reason::Random, vec![]),
    };
    let (note, after) = handover::give(&before, fresh);
    pens.set(&key, after);
    if let Err(t) = galeed_seal::pens::write(&machine, &pens) {
        return crate::sealed::refused(&t);
    }
    match write_file(std::path::Path::new(&out_path), &items, &note) {
        Ok(_) => out::affirmed(vec![
            (Key::Entries, Value::Int(items.len() as u64)),
            (Key::Handoff, s(&note.id.hex())),
            (Key::Path, s(&out_path)),
        ]),
        Err(t) => {
            pens.set(&key, before);
            let _ = galeed_seal::pens::write(&machine, &pens);
            out::denied(Reason::Store, vec![(Key::Detail, s(t.code())), (Key::Path, s(&t.subject()))])
        }
    }
}

fn refused(token: &str, said: Said, more: Vec<(Key, Value)>) -> Answer {
    let mut ms = vec![(Key::Token, s(token))];
    ms.extend(more);
    out::denied(Reason::Handoff, ms).telling(said.text().to_string())
}

pub fn write_file(out: &std::path::Path, items: &[Vec<u8>], note: &Note) -> Result<(), crate::handoff_own::kitout::Unlanded> {
    let bundle = crate::handoff_own::kitout::Bundle {
        entries: by_seq(items.to_vec()),
        files: vec![(NOTE_FILE.to_string(), note.bytes())],
        note: KIT_NOTE.to_string(),
        ..Default::default()
    };
    crate::handoff_own::kitout::export(out, bundle, crate::handoff_own::kitout::Form::File)
}

pub struct Unread {
    pub token: String,
    pub detail: Option<String>,
}

pub fn read_file(p: &std::path::Path) -> Result<(Vec<Vec<u8>>, Note), Unread> {
    let unread = |token: &str, detail: Option<String>| Unread { token: token.to_string(), detail };
    if !galeed_glue::container::is_container_at(p) {
        return Err(unread("E_FILE_MAGIC", None));
    }
    let unpacked = galeed_glue::read::unpack(p).map_err(|b| unread(b.code(), Some(b.subject())))?;
    let read = (|| {
        crate::handoff_own::kitout::verify(&unpacked.dir).map_err(|token| unread(token, None))?;
        let items = galeed_glue::read::kit_entries(&unpacked.dir).map_err(|_| unread("E_HANDOFF_ENTRIES", None))?;
        let note = std::fs::read(unpacked.dir.join(galeed_glue::names::FILES_DIR).join(NOTE_FILE))
            .ok()
            .and_then(|b| Note::of(&b))
            .ok_or_else(|| unread("E_HANDOFF_NOTE", None))?;
        Ok((items, note))
    })();
    drop(unpacked);
    read
}

fn read_handoff(file: &str) -> Result<(Vec<Vec<u8>>, Note), Answer> {
    read_file(std::path::Path::new(file)).map_err(|u| refused(&u.token, Said::HandoffFile, u.detail.map(|d| vec![(Key::Detail, s(&d))]).unwrap_or_default()))
}

pub fn take_over(a: &Args) -> Answer {
    let at = a.need("ledger");
    let file = a.need("handoff");
    let (theirs, note) = match read_handoff(&file) {
        Ok(x) => x,
        Err(answer) => return answer,
    };
    let theirs = by_seq(theirs);
    let Some(root) = root_id(&theirs) else {
        return refused("NOT_ONE_LINE", Said::HandoffNotOneLine, vec![]);
    };
    let (place, mine) = match open_place(&at, true) {
        Ok(x) => x,
        Err(answer) => return answer,
    };
    if let Place::Home(home) = &place {
        let paper = theirs.iter().filter_map(|b| galeed::entry::check(b).ok()).find(|e| e.seq == 0).map(|e| e.author.to_ascii_lowercase()).unwrap_or_default();
        if !home_account(home).eq_ignore_ascii_case(&paper) {
            let m = home.machine().display().to_string();
            let command = format!("{} --data {m} --vault {m} --handoff {file}", crate::names::A_ACCOUNT_TAKE_OVER);
            return refused("OTHER_HOME", Said::HandoffOtherHome, vec![(Key::Account, s(&paper)), (Key::Command, s(&command))]);
        }
    }
    let machine = match place_machine(&place) {
        Ok(m) => m,
        Err(answer) => return answer,
    };
    let (mut pens, key) = match galeed_seal::pens::read(&machine).and_then(|p| galeed_seal::pens::key_of(&machine, &root).map(|k| (p, k))) {
        Ok(x) => x,
        Err(t) => return crate::sealed::refused(&t),
    };
    let (new, pen) = match handover::take(&Zk, &pens.pen(&key), &mine, &note, &theirs) {
        Ok(x) => x,
        Err(Refusal::NotBack { handed }) => return refused("NOT_BACK", Said::HandoffNotBack, vec![(Key::Handoff, s(&handed.hex()))]),
        Err(Refusal::Ahead(id)) => return refused("AHEAD", Said::HandoffAhead, vec![(Key::EntryId, s(&galeed::hexform::encode(&id)))]),
        Err(Refusal::NotOneLine) | Err(Refusal::Handed(_)) => return refused("NOT_ONE_LINE", Said::HandoffNotOneLine, vec![]),
    };
    let mut written = 0u64;
    for b in new {
        let id = galeed::hexform::encode(&galeed::entry::entry_id(b));
        let landed = match &place {
            Place::Dir(dir) => match galeed::entry::check(b) {
                Ok(e) => ledger::append(dir, &e, b).map(|st| matches!(st, galeed_store::ledger::Stored::Written)).map_err(|t| crate::handoff_own::ledger_trouble(&t)),
                Err(t) => Err(out::denied(Reason::Entry, vec![(Key::Token, s(t.as_str()))])),
            },
            Place::Home(home) => home.take(&id, b).map_err(|t| crate::sealed::refused(&t)),
        };
        match landed {
            Ok(true) => written += 1,
            Ok(false) => {}
            Err(answer) => return answer,
        }
    }
    pens.set(&key, pen);
    if let Err(t) = galeed_seal::pens::write(&machine, &pens) {
        return crate::sealed::refused(&t);
    }
    if let Place::Home(home) = &place {
        if let Err(refused) = crate::vault_own::port().took_over(home.machine(), &home_account(home)) {
            return out::verbatim(crate::cmd::exit_of(&refused), refused);
        }
    }
    let ledger_at = match &place {
        Place::Dir(dir) => dir.root().to_string_lossy().into_owned(),
        Place::Home(home) => home.ledger_root(),
    };
    out::affirmed(vec![
        (Key::Count, Value::Int(written)),
        (Key::Entries, Value::Int(theirs.len() as u64)),
        (Key::Handoff, s(&note.id.hex())),
        (Key::Ledger, s(&ledger_at)),
    ])
}
