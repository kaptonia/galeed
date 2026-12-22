use galeed_seal::{adopted, envelope, pens, places as seal_places, writer};
use galeed_store::places::{self as store_places, fixed};

#[derive(Clone, Copy, Debug)]
pub enum Name {
    Exact(&'static str),
    Account(fn(&str) -> String),
    Suffix(fn() -> String),
    Shape(fn(&str) -> bool),
}

#[derive(Clone, Copy, Debug)]
pub struct Plain {
    pub name: Name,
    pub why: &'static str,
}

fn pending_suffix() -> String {
    format!("{}{}", store_places::PENDING_SUFFIX, store_places::ENTRY_EXT)
}

pub const LEFT_PLAIN: [Plain; 26] = [
    Plain { name: Name::Exact(crate::home::POINTER), why: "the home pointer: read before any vault is opened" },
    Plain { name: Name::Exact(crate::home::PICKED), why: "the chosen-home record: read before any vault is opened" },
    Plain { name: Name::Account(seal_places::keybox_file_for), why: "the vault file: its keys are already encrypted under the passcode" },
    Plain { name: Name::Account(seal_places::keybox_lock_file_for), why: "the vault's lock file: only locked, never read" },
    Plain { name: Name::Account(seal_places::credential_file_for), why: "the command line's credential: its master key travels sealed under the credential's own key, owner-only" },
    Plain { name: Name::Exact(crate::machine::FILE), why: "the plain half of the machine settings (appearance and language): read before unlocking" },
    Plain { name: Name::Exact(writer::MACHINE_FILE), why: "the machine's writer mark: read before unlocking" },
    Plain { name: Name::Exact(writer::MARK_FILE), why: "a home's writer mark: read before unlocking" },
    Plain { name: Name::Exact(envelope::WRITER_LOCK), why: "a home's writer lock: only locked" },
    Plain { name: Name::Exact(envelope::WINDOW_LOCK), why: "a home's window lock: only locked, holds the open window's process id" },
    Plain { name: Name::Exact(fixed::PEN_LOCK), why: "the pen lock: only locked" },
    Plain { name: Name::Exact(fixed::KEYS_LOCK), why: "the key store lock: only locked" },
    Plain { name: Name::Shape(galeed_cli::ledger::is_work_lock_file), why: "a work lock in a data directory's `locks` room (`locks/<sha256 of the guarded path>.lock`): only locked, never read" },
    Plain { name: Name::Exact(adopted::SALT_FILE), why: "the sealed layer's blind salt: kept beside the vault, unsealed by the family's design" },
    Plain { name: Name::Exact(adopted::LIST_FILE), why: "the sealed layer's taken-ledgers list: kept beside the vault, unsealed by the family's design" },
    Plain { name: Name::Exact(pens::FILE), why: "the pens handed over: read before unlocking, unsealed by the family's design" },
    Plain { name: Name::Suffix(pending_suffix), why: "a writer's pending mark (`writers/<address>.pending.json`): read before unlocking" },
    Plain { name: Name::Exact(crate::pen::RESTORE_UNDER_WAY), why: "a restore under way (`writers/restore-under-way`): read before unlocking, settled at the next unlock" },
    Plain { name: Name::Exact(galeed_cli::ledger::checked::FILE), why: "the bare roads' record of what was already checked (`cli-read/checked.json`): chain facts anyone can read, kept in the clear for the door's check and the runs with no key" },
    Plain { name: Name::Shape(crate::sendx::record::is_logs), why: "the bare roads' settled log reads (`cli-read/logs-*.json`): what the chain answered anyone, kept in the clear beside their record (the sealed room's parts of the same name are sealed)" },
    Plain { name: Name::Shape(room_lock), why: "a record room's lock beside its file (`checked/<file>.lock`, `cli-read/<file>.lock`): only locked, never read" },
    Plain { name: Name::Exact(crate::update::FILE), why: "the update room's record (`updates/update.json`): which release was checked and downloaded, facts of a public release" },
    Plain { name: Name::Exact(crate::update::SUMS), why: "a release's checksum list (`updates/SHA256SUMS.txt`): published on the release page, kept as downloaded" },
    Plain { name: Name::Shape(update_kit), why: "a release's record kit (`updates/<name>.zkit`): published on the release page, kept as downloaded" },
    Plain { name: Name::Shape(update_package), why: "a release package (`updates/GALEED-<version>-…`): published on the release page, kept as downloaded until it is opened" },
    Plain { name: Name::Shape(update_part), why: "an update file still being written (`updates/<name>.part`): renamed to its name once whole" },
];

pub fn left_plain(name: &str) -> Option<&'static str> {
    LEFT_PLAIN.iter().find(|p| matches(p.name, name)).map(|p| p.why)
}

fn matches(n: Name, name: &str) -> bool {
    match n {
        Name::Exact(x) => x == name,
        Name::Account(f) => {
            let marked = f("\u{0}");
            let Some((head, tail)) = marked.split_once('\u{0}') else { return false };
            name.len() > head.len() + tail.len() && name.starts_with(head) && name.ends_with(tail) && f(&name[head.len()..name.len() - tail.len()]) == name
        }
        Name::Suffix(f) => {
            let s = f();
            name.len() > s.len() && name.ends_with(&s)
        }
        Name::Shape(f) => f(name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_plain_name_is_named_once_and_nothing_else_is_taken() {
        assert_eq!(left_plain(&seal_places::keybox_file_for("anchor")), Some(LEFT_PLAIN[2].why));
        assert!(left_plain(&seal_places::credential_file_for("anchor")).is_some());
        assert!(left_plain(&seal_places::keybox_lock_file_for("t-1")).is_some());
        assert!(left_plain(&format!("0x{}{}", "ab".repeat(20), pending_suffix())).is_some());
        assert!(left_plain(crate::pen::RESTORE_UNDER_WAY).is_some());
        assert_eq!(left_plain(&seal_places::registry_file_for("anchor")), None, "the identity register is sealed");
        assert_eq!(left_plain("desk.json"), None);
        assert_eq!(left_plain("home-label.json"), None);
        let exact: Vec<&str> = LEFT_PLAIN.iter().filter_map(|p| if let Name::Exact(x) = p.name { Some(x) } else { None }).collect();
        for (i, x) in exact.iter().enumerate() {
            assert_eq!(exact.iter().filter(|y| *y == x).count(), 1, "{i}: {x} spelt once");
        }
        assert!(left_plain(fixed::KEYS_LOCK).is_some() && left_plain(&seal_places::keybox_lock_file_for("vault")).is_some());
        assert!(left_plain(&galeed_cli::ledger::work_lock_file(&"ab".repeat(32))).is_some());
        assert_eq!(left_plain(&galeed_cli::ledger::work_lock_file("ab")), None);
        assert_eq!(left_plain(&galeed_cli::ledger::work_lock_file(&"AB".repeat(32))), None);
        assert!(super::room_lock("logs.lock") && !super::room_lock("logs.json"));
    }

    #[test]
    fn each_file_the_update_room_writes_is_named_plain_and_a_near_name_is_not() {
        use crate::update::{shown, AT_VERSION, FILE, PART, SUMS};
        let v = shown((0, 1, 4, 0));
        assert!(crate::own::UPDATE_PACKAGES.iter().all(|p| left_plain(&p.name.replace(AT_VERSION, &shown((0, 1, 4, 1)))).is_some()), "a small version's package too");
        for p in crate::own::UPDATE_PACKAGES.iter() {
            let name = p.name.replace(AT_VERSION, &v);
            assert!(left_plain(&name).is_some(), "victim: a home holding a downloaded update read as a stray plain file: {name}");
            assert!(left_plain(&format!("{name}{PART}")).is_some(), "a download cut short: {name}{PART}");
        }
        for name in [FILE.to_string(), format!("{FILE}{PART}"), SUMS.to_string(), format!("GALEED-{v}.{}", galeed_glue::container::EXT_KIT)] {
            assert!(left_plain(&name).is_some(), "{name}");
        }
        for name in ["GALEED-0.1-macos-arm64.dmg", "GALEED-x.y.z-macos-arm64.dmg", "GALEED-0.1.4-macos-arm64.dmg.bak", "notes.txt.part", "SHA256SUMS.txt.part", "GALEED-0.1.4.zkit.part"] {
            assert_eq!(left_plain(name), None, "a name the update room never writes stays outside the table: {name}");
        }
    }
}

fn update_kit(name: &str) -> bool {
    std::path::Path::new(name).extension().is_some_and(|e| e == galeed_glue::container::EXT_KIT)
}

fn update_package(name: &str) -> bool {
    crate::own::UPDATE_PACKAGES.iter().any(|p| {
        let Some((head, tail)) = p.name.split_once(crate::update::AT_VERSION) else { return p.name == name };
        let mid = name.strip_prefix(head).and_then(|m| m.strip_suffix(tail));
        mid.and_then(crate::update::version_of).is_some_and(|v| p.name.replace(crate::update::AT_VERSION, &crate::update::shown(v)) == name)
    })
}

fn update_part(name: &str) -> bool {
    name.strip_suffix(crate::update::PART).is_some_and(|f| f == crate::update::FILE || update_package(f))
}

fn room_lock(name: &str) -> bool {
    name.strip_suffix(".lock").is_some_and(|f| f == galeed_cli::ledger::checked::FILE || crate::sendx::record::is_logs(f) || f.starts_with(galeed_cli::ledger::checked::SEAT_PREFIX) || cli_sent_logs_lock(f))
}

fn cli_sent_logs_lock(stem: &str) -> bool {
    crate::sendx::record::LOGS.rsplit_once('.').is_some_and(|(s, _)| s == stem)
}
