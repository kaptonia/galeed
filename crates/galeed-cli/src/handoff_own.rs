use crate::codes::{Key, Reason};
use crate::out::{self, s, Answer};
use galeed::json::Value;
use galeed_store::ledger::{LedgerDir, Stored};
use galeed_store::Trouble;

pub mod ledger {
    use super::*;

    pub fn open(root: &str) -> Result<LedgerDir, Trouble> {
        crate::seam();
        LedgerDir::open(root)
    }

    pub fn open_or_create(root: &str) -> Result<LedgerDir, Trouble> {
        crate::seam();
        LedgerDir::open_or_create(root)
    }

    pub struct Writing {
        dir: LedgerDir,
        _held: galeed_store::ledger::Held,
    }

    impl std::ops::Deref for Writing {
        type Target = LedgerDir;
        fn deref(&self) -> &LedgerDir {
            &self.dir
        }
    }

    pub fn open_to_write(root: &str) -> Result<Writing, Trouble> {
        Ok(held(open(root)?))
    }

    pub fn create_to_write(root: &str) -> Result<Writing, Trouble> {
        Ok(held(open_or_create(root)?))
    }

    fn held(dir: LedgerDir) -> Writing {
        let held = dir.hold();
        if !held.holds() {
            crate::out::tell(crate::out::Said::NoWriterLock.text());
        }
        Writing { dir, _held: held }
    }

    pub fn append(dir: &LedgerDir, entry: &galeed::entry::Entry, bytes: &[u8]) -> Result<Stored, Trouble> {
        crate::seam();
        let hex = galeed::hexform::encode(&entry.id);
        match galeed_store::EntryName::parse(hex.trim_start_matches("0x")) {
            Some(name) => dir.append(&name, bytes),
            None => Err(Trouble::named(galeed_store::codes::Code::BadName, hex)),
        }
    }

    pub fn pile(dir: &LedgerDir) -> Result<Vec<Vec<u8>>, Trouble> {
        crate::seam();
        Ok(dir.pile()?.items)
    }

    pub fn one_line(root: &str, items: &[Vec<u8>]) -> bool {
        galeed::draft::walk(root, items.iter().map(Vec::as_slice)).one_line()
    }
}

pub mod kitout {
    use super::*;
    use galeed_glue::names as gn;

    #[derive(Default)]
    pub struct Bundle {
        pub entries: Vec<Vec<u8>>,
        pub files: Vec<(String, Vec<u8>)>,
        pub note: String,
    }

    pub enum Form {
        File,
    }

    pub struct Unlanded {
        code: &'static str,
        subject: String,
    }

    impl Unlanded {
        pub fn code(&self) -> &'static str {
            self.code
        }

        pub fn subject(&self) -> String {
            self.subject.clone()
        }
    }

    pub fn export(out: &std::path::Path, b: Bundle, _form: Form) -> Result<(), Unlanded> {
        use galeed_glue::landing;
        let landed = |t: landing::Trouble| Unlanded { code: t.code(), subject: t.subject().to_string() };
        let dir = landing::staging_beside(out).map_err(landed)?;
        let made = (|| -> Result<(), Unlanded> {
            landing::mkdir(&dir.join(gn::ENTRIES_DIR)).map_err(landed)?;
            landing::mkdir(&dir.join(gn::FILES_DIR)).map_err(landed)?;
            let manifest = Value::Obj(vec![("entries".to_string(), Value::Int(b.entries.len() as u64)), ("note_md".to_string(), Value::Str(b.note.clone()))]);
            landing::put(&dir.join(gn::MANIFEST), &galeed::json::canon_bytes(&manifest)).map_err(landed)?;
            for e in &b.entries {
                let id = galeed::hexform::encode(&galeed::entry::entry_id(e));
                landing::put(&dir.join(gn::ENTRIES_DIR).join(format!("{}{}", id.trim_start_matches("0x"), gn::ENTRY_SUFFIX)), e).map_err(landed)?;
            }
            for (name, bytes) in &b.files {
                landing::put(&dir.join(gn::FILES_DIR).join(name), bytes).map_err(landed)?;
            }
            galeed_glue::container::pack_dir(&dir, out).map_err(|t| Unlanded { code: t.code(), subject: t.subject() })
        })();
        let _ = std::fs::remove_dir_all(&dir);
        made
    }

    pub fn verify(dir: &std::path::Path) -> Result<(), &'static str> {
        if !galeed_glue::read::is_kit(dir) {
            return Err("E_HANDOFF_MANIFEST");
        }
        let items = galeed_glue::read::kit_entries(dir).map_err(|_| "E_HANDOFF_ENTRIES")?;
        if items.iter().any(|b| galeed::entry::check(b).is_err()) {
            return Err("E_HANDOFF_ENTRY");
        }
        Ok(())
    }
}

pub fn ledger_trouble(t: &Trouble) -> Answer {
    let mut ms = vec![(Key::Detail, s(t.code.as_str()))];
    if !t.names.is_empty() {
        ms.push((Key::Names, Value::Arr(t.names.iter().map(|x| s(x)).collect())));
    }
    if let Some(n) = t.size {
        ms.push((Key::Count, Value::Int(n as u64)));
    }
    out::denied(Reason::Store, ms)
}
