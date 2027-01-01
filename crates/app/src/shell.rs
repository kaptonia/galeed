use crate::queue::Kept as _;
use crate::fault::{Fault, Known};
use crate::feature::Feature;
use crate::home::Home;
use crate::key::Address;
use crate::lock::Lock;
use crate::auditx::Pen;
use crate::chainx::Endpoint;
use crate::probe::Report;
use crate::task::Done;
use crate::settings::Settings;
use crate::task::{Outcome, Tasks};
use crate::trace;
use galeed_ui::fonts;

#[derive(Clone, Debug)]
pub struct AuditRead {
    pub label: String,
    pub complete: bool,
    pub broken: bool,
    pub entries: usize,
    pub report: galeed::json::Value,
    pub unanswered: Vec<String>,
    pub unproven: Vec<crate::chainx::Why>,
    pub asked: usize,
    pub single_source: bool,
    pub fragment: galeed::json::Value,
    pub at: f64,
    pub mark: u64,
    pub seen: Option<usize>,
    pub rows_gen: u64,
    pub nodes: Vec<crate::chainx::Endpoint>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CliAloneNow {
    Off,
    Keyless,
    Keyed(usize),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Banner {
    None,
    Broken,
    ReadOnly(String),
    OtherMachine,
    MarkUnread,
    Handed(String),
    HandedOff,
    Unfetched(crate::restorex::State),
}

impl Banner {
    pub fn as_str(&self) -> &'static str {
        match self {
            Banner::None => "none",
            Banner::Broken => "broken",
            Banner::ReadOnly(_) => "read_only",
            Banner::OtherMachine => "other_machine",
            Banner::MarkUnread => "mark_unread",
            Banner::Handed(_) => "handed",
            Banner::HandedOff => "handed_off",
            Banner::Unfetched(_) => "unfetched",
        }
    }
}

pub use crate::nav::Page;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Vault {
    Read(crate::keybox::State),
    Damaged(Fault),
}

impl Vault {
    pub fn of(read: Result<crate::keybox::State, Fault>) -> Vault {
        match read {
            Ok(s) => Vault::Read(s),
            Err(f) => Vault::Damaged(f),
        }
    }

    pub fn gate_up(&self) -> bool {
        match self {
            Vault::Read(s) => s.gate_up(),
            Vault::Damaged(_) => true,
        }
    }

    pub fn keys_ready(&self) -> bool {
        match self {
            Vault::Read(s) => s.keys_ready(),
            Vault::Damaged(_) => false,
        }
    }

    pub fn absent(&self) -> bool {
        matches!(self, Vault::Read(crate::keybox::State::Absent))
    }

    pub fn is(&self, s: crate::keybox::State) -> bool {
        matches!(self, Vault::Read(x) if *x == s)
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Vault::Read(s) => s.as_str(),
            Vault::Damaged(_) => "damaged",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Conflict {
    pub root: std::path::PathBuf,
    pub offline: usize,
    pub fetched: usize,
    pub rows: Vec<(crate::ledgerx::Row, Option<u64>)>,
}

pub struct Hydrated {
    pub settings: Settings,
    pub endpoints: Vec<Endpoint>,
    pub seen_entries: usize,
    pub seen_queue: Option<[u8; 32]>,
    pub seen_seq: u64,
    pub queue: crate::queue::Queue,
    pub rooted: bool,
    pub remembered: Option<crate::lastread::Anchored>,
    pub unfetched: Option<crate::restorex::State>,
    pub handed_off: Option<String>,
    pub troubles: Vec<Fault>,
}

impl Hydrated {
    pub fn read(home: &crate::home::Home) -> Result<Hydrated, Fault> {
        let mut troubles = Vec::new();
        let settings = Settings::read(home)?;
        let endpoints = crate::chainx::nodes_of(&settings);
        let seen_seq = crate::task::next_seen();
        let seen_entries = entry_files(home);
        let seen_queue = queue_mark(home);
        let queue = match crate::queue::Queue::read(home) {
            Ok(q) => q,
            Err(f) => {
                troubles.push(f);
                crate::queue::Queue::default()
            }
        };
        let rooted = crate::ledgerx::head(home).map(|h| h.is_some()).unwrap_or(false);
        let remembered = match crate::lastread::load_anchored(home) {
            Ok(a) => {
                let chain = settings.chain_id();
                a.map(|mut x| {
                    x.rows.retain(|(_, (c, _))| Some(*c) == chain);
                    x
                })
            }
            Err(f) => {
                troubles.push(f);
                None
            }
        };
        let unfetched = match crate::restorex::read(home) {
            Ok(s) => s,
            Err(f) => {
                troubles.push(f);
                Some(crate::restorex::State::Unfetched)
            }
        };
        let handed_off = handed_off(home, &mut troubles);
        Ok(Hydrated { settings, endpoints, seen_entries, seen_queue, seen_seq, queue, rooted, remembered, unfetched, handed_off, troubles })
    }
}

pub fn build_kind() -> &'static str {
    if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ArchiveRead {
    pub bytes: u64,
    pub items: usize,
    pub skipped: usize,
    pub backed: Option<usize>,
    pub mark: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Ledger,
    Home,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reread {
    Wrote,
    Files,
    Landed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stale {
    Rows,
}

impl crate::reads::Cause for Reread {
    type Reading = Stale;
    const ALL: &'static [Reread] = &[Reread::Wrote, Reread::Files, Reread::Landed];
    fn stales(self) -> &'static [Stale] {
        match self {
            Reread::Wrote | Reread::Files | Reread::Landed => &[Stale::Rows],
        }
    }
}

struct GatesShown {
    root: std::path::PathBuf,
    role: crate::roles::Role,
    moved: u64,
    said: Result<(), Fault>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendNow {
    Can(usize),
    Reading,
    Out,
    Nothing,
}

pub struct Shell {
    pub desk: crate::state::Shell,
    pub page: Page,
    pub tasks: Tasks,
    pub fonts: fonts::Found,
    pub font_missing: Vec<fonts::Role>,
    pub last: Option<Report>,
    pub archive: Option<ArchiveRead>,
    pub chain: Option<crate::task::Done>,
    pub reconciled: Option<(String, bool, usize)>,
    pub reconciled_at: Option<u64>,
    pub status_from: Option<crate::task::Kind>,
    pub pen: Pen,
    pub endpoints: Vec<Endpoint>,
    pub documents: String,
    pub resume_blocked: Option<u64>,
    pub faults: Vec<Fault>,
    pub skinned: bool,
    pub anchor: Option<Address>,
    pub identities: Option<crate::identity::Registry>,
    pub new_words: Option<crate::identity::Fresh>,
    pub new_label: Option<String>,
    pub opened: Option<crate::keybox::Opened>,
    pub words: Option<Vec<crate::secret::Secret>>,
    pub home: Option<Home>,
    pub lock: Option<Lock>,
    pub settings: Settings,
    pub moved: u64,
    gates_shown: std::sync::Mutex<Option<GatesShown>>,
    pub rows: Option<(Vec<crate::ledgerx::Row>, usize)>,
    pub rows_gen: u64,
    pub rows_at: u64,
    pub places_read: crate::reads::Cell<(u64, u64, Option<std::path::PathBuf>), std::collections::BTreeMap<String, galeed_seal::queue::Place>>,
    pub rows_wanted: std::sync::atomic::AtomicBool,
    pub rows_of: Option<(crate::queue::Queue, Option<Address>)>,
    pub counting: bool,
    pub measure_next: bool,
    pub vault: Vault,
    pub vault_recoverable: bool,
    pub vault_said: Option<crate::action::Applied>,
    pub gate_said: Option<crate::action::Applied>,
    pub said: std::collections::BTreeMap<crate::task::Kind, crate::action::Applied>,
    pub machine: crate::machine::Machine,
    held_back: Vec<Outcome>,
    pub audit: Option<AuditRead>,
    pub office_trouble: Option<Fault>,
    pub book_mark: u64,
    pub audit_asked: Option<u64>,
    pub audit_lag_since: Option<(f64, std::collections::BTreeSet<String>)>,
    pub tail_asked: Option<u64>,
    pub tail_wanted: bool,
    pub tail_again: bool,
    pub set_aside: Vec<std::path::PathBuf>,
    pub fetch_checks_tail: bool,
    pub queue: crate::queue::Queue,
    pub sent: Option<crate::task::Done>,
    pub handed: Option<String>,
    pub backup_seen: Option<crate::identity::BackupSeen>,
    pub gas: Option<(usize, u64)>,
    pub gas_lane: Option<(u64, Vec<String>)>,
    pub door_followed: bool,
    pub fees: Option<galeed_chain::send::Fees>,
    pub fees_left: Vec<String>,
    pub stuck: Option<crate::task::Stuck>,
    pub gas_epoch: u64,
    pub gas_asked: Option<u64>,
    pub send_backoff: Vec<std::time::Duration>,
    pub receipt_backoff: Vec<std::time::Duration>,
    pub anchor_wait: std::time::Duration,
    pub resumed_at: f64,
    pub remembered: Option<crate::lastread::Anchored>,
    pub unfetched: Option<crate::restorex::State>,
    pub handed_off: Option<String>,
    pub seen_pens: Option<[u8; 32]>,
    pub fetch_conflict: Option<Conflict>,
    pub clock: fn() -> u64,
    pub peeks: Vec<(crate::peekx::Ask, crate::peekx::Got)>,
    pub keeps: Vec<Keep>,
    pub keep_inline: bool,
    pub chain_check: Option<crate::chainpages::Judged<(crate::own::Contract, crate::own::Check)>>,
    pub chain_saved: Option<Result<(), crate::fault::Fault>>,
    pub chain_reads: Vec<(u64, crate::own::Verdicts)>,
    pub chain_gas: crate::chainpages::GasReads,
    pub rooted: bool,
    pub attention: bool,
    pub notices: Vec<crate::watchx::Notice>,
    pub fresh: Vec<crate::watchx::Notice>,
    pub status: Option<(crate::lang::Key, String)>,
    pub failed: std::collections::BTreeMap<crate::task::Kind, Fault>,
    pub chain_read_at: Option<f64>,
    pub chain_time: Option<u64>,
    pub primary: Option<(String, crate::keybox::PrimaryKind)>,
    pub rekeying: bool,
    pub swapping: bool,
    pub seat_wish: Option<crate::roles::Role>,
    pub identity_wish: Option<String>,
    pub backup_made: Option<(String, crate::backup::Summary)>,
    pub backup_peek: Option<(String, crate::backup::Summary)>,
    pub items_now: Option<u64>,
    pub door: Option<crate::door::Door>,
    pub door_doing: Option<crate::door::Doing>,
    pub door_asked: Option<(String, Vec<(String, String)>)>,
    pub door_told: Vec<crate::action::Applied>,
    pub door_waker: Option<crate::door::Waker>,
    pub door_shut: Option<(std::path::PathBuf, Fault)>,
    pub door_too_long: bool,
    pub door_place: Option<(std::path::PathBuf, std::path::PathBuf)>,
    pub door_off: bool,
    pub door_answered: usize,
    pub cli_path: Option<galeed_os::cli_path::State>,
    pub ai_config: Option<String>,
    pub credential: Option<galeed_seal::credential::Term>,
    pub passes: Vec<galeed_seal::credential::Row>,
    pub seen_entries: Option<usize>,
    pub seen_queue: Option<Option<[u8; 32]>>,
    pub followed_at: f64,
    pub seen_gen: u64,
    pub copies: crate::reads::Held,
    pub regain_stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub update: crate::update::State,
    pub looks_dropped: u64,
    pub archive_mark: Option<u64>,
    pub landed: Option<(String, u64)>,
    pub followed: bool,
}

fn documents_folder() -> String {
    let home = crate::platform::home_dir();
    let docs = home.as_ref().map(|h| h.join("Documents")).filter(|d| d.is_dir());
    docs.or(home).map(|p| p.display().to_string()).unwrap_or_default()
}

impl Shell {
    pub fn boot(dressed: galeed_ui::skin::Dressed) -> Shell {
        let found = dressed.found;
        let missing = dressed.missing;

        trace::open();
        galeed_cli::net::asks_out();
        crate::chainx::speak();
        let _ = crate::chainx::keys_file();
        let mut faults: Vec<Fault> = Vec::new();
        if let Some(f) = trace::trouble() {
            faults.push(f);
        }
        let machine = match crate::machine::read_face() {
            Ok(m) => m,
            Err(f) => {
                faults.push(f);
                crate::machine::Machine::default()
            }
        };
        trace::mark(Feature::H0);
        for r in &missing {
            faults.push(Fault::known(Known::FontMissing, format!("role {}", r.as_str())));
        }
        trace::mark(Feature::H1);

        Shell {
            documents: documents_folder(),
            page: Default::default(),
            resume_blocked: None,
            tasks: Tasks::new(),
            desk: crate::state::Shell::new(crate::actions::data_dir()),
            fonts: found,
            font_missing: missing,
            last: None,
            archive: None,
            chain: None,
            reconciled: None,
            pen: Pen::Held(crate::auditx::PenWhy::Unread),
            reconciled_at: None,
            status_from: None,
            endpoints: Vec::new(),
            faults,
            skinned: true,
            anchor: None,
            identities: None,
            new_words: None,
            new_label: None,
            opened: None,
            words: None,
            home: None,
            lock: None,
            settings: Settings::default(),
            moved: 0,
            gates_shown: std::sync::Mutex::new(None),
            rows: None,
            rows_gen: 0,
            rows_at: 0,
            places_read: crate::reads::Cell::new(),
            rows_wanted: std::sync::atomic::AtomicBool::new(false),
            rows_of: None,
            counting: false,
            measure_next: false,
            vault: Vault::of(crate::keybox::state()),
            vault_recoverable: crate::keybox::recoverable().unwrap_or(true),
            vault_said: None,
            said: std::collections::BTreeMap::new(),
            gate_said: None,
            machine,
            held_back: Vec::new(),
            audit: None,
            office_trouble: None,
            book_mark: 0,
            audit_asked: None,
            audit_lag_since: None,
            tail_asked: None,
            tail_wanted: false,
            tail_again: false,
            set_aside: Vec::new(),
            fetch_checks_tail: false,
            queue: crate::queue::Queue::default(),
            sent: None,
            gas: None,
            gas_lane: None,
            door_followed: false,
            send_backoff: crate::chainx::SEND_BACKOFF.to_vec(),
            receipt_backoff: galeed_chain::send::RECEIPT_BACKOFF.to_vec(),
            anchor_wait: crate::action::ANCHOR_WAIT,
            fees: None,
            fees_left: Vec::new(),
            stuck: None,
            gas_epoch: 0,
            gas_asked: None,
            resumed_at: 0.0,
            handed: None,
            backup_seen: None,
            remembered: None,
            clock: crate::lastread::now_secs,
            peeks: Vec::new(),
            keeps: Vec::new(),
            keep_inline: false,
            chain_check: None,
            chain_saved: None,
            chain_reads: Vec::new(),
            chain_gas: Default::default(),
            unfetched: None,
            handed_off: None,
            seen_pens: None,
            fetch_conflict: None,
            rooted: false,
            attention: false,
            notices: Vec::new(),
            fresh: Vec::new(),
            status: None,
            failed: std::collections::BTreeMap::new(),
            chain_read_at: None,
            chain_time: None,
            primary: primary_reading(),
            rekeying: false,
            swapping: false,
            seat_wish: None,
            identity_wish: None,
            backup_made: None,
            backup_peek: None,
            items_now: None,
            door: None,
            door_doing: None,
            door_asked: None,
            door_told: Vec::new(),
            door_waker: None,
            door_shut: None,
            door_too_long: false,
            door_place: None,
            door_off: false,
            door_answered: 0,
            cli_path: None,
            ai_config: None,
            credential: None,
            passes: Vec::new(),
            seen_entries: None,
            seen_queue: None,
            followed_at: f64::NEG_INFINITY,
            seen_gen: 0,
            copies: crate::reads::Held::default(),
            regain_stop: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            update: crate::update::State::default(),
            looks_dropped: 0,
            archive_mark: None,
            landed: None,
            followed: false,
        }
    }


    pub fn refresh_anchor(&mut self) -> Result<bool, Fault> {
        if !self.unlocked() {
            self.anchor = None;
            return Ok(false);
        }
        match crate::key::load(crate::register::account_now()?.as_deref())? {
            Some(s) => {
                self.anchor = s.address();
                Ok(true)
            }
            None => {
                self.anchor = None;
                Ok(false)
            }
        }
    }

    pub fn sweep_update(&mut self) {
        if std::mem::take(&mut self.update.sweep) {
            if let Ok(m) = crate::home::machine_dir() {
                crate::update::clear(&crate::update::dir_in(&m));
            }
        }
    }

    pub fn keep_small_line(&mut self) {
        if !self.update.auto || self.update.line_kept || !self.unlocked() {
            return;
        }
        self.update.line_kept = true;
        if self.machine.update_small.is_some() || !crate::update::small(crate::update::here()) {
            return;
        }
        match crate::machine::update(|m| {
            m.update_small.get_or_insert(true);
        }) {
            Ok(m) => self.machine = m,
            Err(f) => self.faults.push(f),
        }
    }

    pub fn after_unlock(&mut self) {
        self.reread_vault();
        if !self.unlocked() {
            return;
        }
        if let Some(o) = crate::local::take_opened() {
            self.faults.extend(o.troubles);
        }
        let opened_now = self.home.is_none() && self.unlocked();
        if self.unlocked() {
            match crate::machine::read() {
                Ok(m) => {
                    if m.backup != self.machine.backup {
                        self.items_now = None;
                    }
                    self.machine = m;
                }
                Err(f) => self.faults.push(f),
            }
            self.reread_credential();
        }
        if opened_now {
            let _ = crate::action::boot_home(self);
            if let Some(l) = self.settings.lang {
                crate::lang::set(l);
            }
            crate::when::set(crate::when::chosen(self.settings.zone));
        }
        if let Err(f) = self.refresh_anchor() {
            self.faults.push(f);
        }
        match crate::register::view() {
            Ok(v) => self.seat_identities(Some(v)),
            Err(f) => self.faults.push(f),
        }
        if opened_now {
            let _ = crate::action::apply(self, crate::action::Action::CatchUp);
        }
    }

    pub fn reread_credential(&mut self) {
        use crate::keybox::Credential;
        match crate::keybox::credential_now(crate::lastread::now_secs()) {
            Ok(Credential::Live(st)) => {
                self.credential = Some(st.term);
                self.passes = st.rows;
            }
            Ok(Credential::Expired) => crate::action::cli_alone_ended(self, Known::CredentialExpired),
            Ok(Credential::Unformed) => crate::action::cli_alone_ended(self, Known::CredentialReclaimed),
            Ok(Credential::None) => {
                self.credential = None;
                self.passes.clear();
                if crate::keybox::take_credential_dropped() {
                    crate::action::alone_ended(self, Known::CliAloneDropped, true);
                } else if self.machine.cli_alone.is_some() {
                    crate::action::cli_alone_ended(self, Known::CredentialMissing);
                }
            }
            Err(f) => self.faults.push(f),
        }
    }

    pub fn cli_alone_now(&self) -> CliAloneNow {
        match (self.machine.cli_alone.is_some() && self.credential.is_some(), self.passes.len()) {
            (false, _) => CliAloneNow::Off,
            (true, 0) => CliAloneNow::Keyless,
            (true, n) => CliAloneNow::Keyed(n),
        }
    }

    pub fn take_turn(&mut self) -> Result<(), Fault> {
        if self.machine.cli_alone.is_none() {
            return Ok(());
        }
        let Some(root) = self.home.as_ref().map(|h| h.root().to_path_buf()) else { return Ok(()) };
        let home = crate::home::Home::bare(root.clone());
        let Some(lock) = self.lock.as_mut() else { return Ok(()) };
        if !lock.mode().writable() || lock.held() {
            return Ok(());
        }
        if !lock.regain(&home)? {
            return Err(match lock.mode() {
                crate::lock::Mode::Writer => Fault::known(Known::CliWriting, root.display().to_string()),
                _ => Fault::known(Known::ReadOnly, crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::Tail006, &[&lock.holder().to_string()]))),
            });
        }
        self.tasks.count_under(Some(root));
        if self.seen_entries != Some(entry_files(&home)) {
            self.reread_home_files(&home);
        } else if self.seen_queue != Some(queue_mark(&home)) {
            self.reread_queue(&home);
        }
        Ok(())
    }

    fn reread_home_files(&mut self, home: &crate::home::Home) {
        self.reread(Reread::Files);
        self.book_changed();
        self.count_here();
        self.tail_again |= self.unfetched.is_some();
        self.rooted = crate::ledgerx::rooted(home);
        self.reread_queue(home);
        match Settings::read(home) {
            Ok(s) => {
                self.settings = s;
                self.tasks.read_logs_at(crate::chainx::index_table(&self.settings));
            }
            Err(f) => self.faults.push(f),
        }
    }

    fn reread_queue(&mut self, home: &crate::home::Home) {
        self.copies.raise(crate::reads::Copies::Baseline, crate::task::next_seen());
        self.seen_queue = Some(queue_mark(home));
        self.seen_gen = self.seen_gen.wrapping_add(1);
        match crate::queue::Queue::read(home) {
            Ok(q) => self.queue = q,
            Err(f) => self.faults.push(f),
        }
        self.reread(Reread::Files);
    }

    pub fn turn_sync(&mut self) {
        let alone = self.machine.cli_alone.is_some();
        let writing = self.tasks.holds_turn();
        let root = self.home.as_ref().map(|h| h.root().to_path_buf());
        let writable = self.lock.as_ref().is_some_and(|l| l.mode().writable());
        let (Some(root), true) = (root, writable) else {
            self.tasks.count_under(None);
            return;
        };
        if alone {
            self.regain_stop.store(true, std::sync::atomic::Ordering::SeqCst);
            if let Some(lock) = self.lock.as_mut().filter(|l| l.held() && !writing) {
                lock.release();
            }
        } else if !self.lock.as_ref().is_some_and(|l| l.held()) && !self.tasks.in_flight(crate::task::Kind::Regain) {
            self.regain_stop.store(false, std::sync::atomic::Ordering::SeqCst);
            if let Some(hand) = self.lock.as_ref().map(crate::lock::Lock::hand) {
                let (stop, at) = (self.regain_stop.clone(), root.clone());
                let _ = crate::action::behind(self, crate::task::Kind::Regain, move || crate::lock::regain_behind(&hand, &at, &stop).map(|r| Done::Regained { root: at.clone(), took: r }));
            }
        }
        let held = self.lock.as_ref().is_some_and(|l| l.held());
        self.tasks.count_under(held.then_some(root));
    }

    pub fn credential_tick(&mut self) {
        if self.unlocked() && self.credential.is_some_and(|t| t.expired(crate::lastread::now_secs())) {
            crate::action::cli_alone_ended(self, Known::CredentialExpired);
        }
    }

    pub fn lock_waits(&self) -> bool {
        crate::keybox::lock_waits()
    }

    pub fn begin_lock(&mut self) {
        crate::keybox::begin_lock();
        self.reread_vault();
        self.anchor = None;
        self.words = None;
        self.new_words = None;
    }

    pub fn peeked(&self, path: &str) -> Option<&crate::backup::Summary> {
        self.backup_peek.as_ref().filter(|(p, _)| p.trim() == path.trim()).map(|(_, s)| s)
    }

    pub fn after_lock(&mut self) {
        crate::machine::forget_face();
        self.reread_vault();
        self.backup_peek = None;
        self.anchor = None;
        self.words = None;
        self.new_words = None;
        self.unload();
    }

    pub fn unload(&mut self) {
        self.close_home();
        self.seat_identities(None);
        self.settings = Settings { role: self.settings.role, ..Settings::default() };
        self.peeks.clear();
        self.endpoints = Vec::new();
        self.tasks.read_logs_at(crate::chainx::IndexTable::default());
        self.new_label = None;
        self.remembered = None;
        self.unfetched = None;
        self.handed_off = None;
        self.rows = None;
        self.audit = None;
        self.reconciled = None;
        self.reconciled_at = None;
        self.handed = None;
    }

    pub fn reread_vault(&mut self) {
        let v = Vault::of(crate::keybox::state());
        if let Vault::Damaged(f) = &v {
            self.faults.push(f.clone());
        }
        self.vault = v;
        self.vault_recoverable = crate::keybox::recoverable().unwrap_or(true);
        self.primary = primary_reading();
    }

    pub fn peek_landed(&self, ask: &crate::peekx::Ask) -> Option<&crate::peekx::Got> {
        self.peeks.iter().find(|(a, _)| a == ask).map(|(_, g)| g)
    }

    pub fn seat_identities(&mut self, reg: Option<crate::identity::Registry>) {
        self.backup_seen = reg
            .as_ref()
            .and_then(|r| r.now())
            .map(|(row, _)| crate::identity::backup_seen(row));
        self.identities = reg;
        self.primary = primary_reading();
    }


    pub fn other_role(&self) -> crate::roles::Role {
        self.seat_wish.unwrap_or(self.settings.role).other()
    }

    pub fn identity_listed(&self) -> bool {
        self.identities.as_ref().and_then(|r| r.now()).is_some()
    }

    pub fn seat_unseated(&self) -> bool {
        self.identities
            .as_ref()
            .and_then(|r| r.now())
            .map(|(row, _)| row.address(self.settings.role).is_none())
            .unwrap_or(false)
    }

    pub fn close_home(&mut self) {
        self.source_changed(Source::Home);
        self.home = None;
        self.lock = None;
        self.queue = crate::queue::Queue::default();
        self.rooted = false;
        self.door_sync();
    }

    pub fn speaks(&self) -> Option<crate::lang::Lang> {
        self.settings.lang.or(self.machine.lang)
    }

    pub fn sendable_now(&self) -> usize {
        self.next_batch(usize::MAX).len()
    }

    pub fn send_now(&self) -> SendNow {
        let n = self.sendable_now();
        if n > 0 {
            SendNow::Can(n)
        } else if self.sendable_reading() {
            SendNow::Reading
        } else if !self.queue.submitted().is_empty() {
            SendNow::Out
        } else {
            SendNow::Nothing
        }
    }

    pub fn sendable_reading(&self) -> bool {
        self.next_lane(usize::MAX).is_none() && !self.queue.items.is_empty() && !self.placed_now() && !self.failed.contains_key(&crate::task::Kind::Ledger)
    }

    fn queue_places(&self) -> impl Fn(&str) -> Option<crate::queue::Place> + use<> {
        let mut held = std::collections::BTreeMap::new();
        if !self.queue.items.is_empty() {
            let asked: std::collections::BTreeSet<String> = self.queue.items.iter().map(|q| q.id.to_ascii_lowercase()).collect();
            for r in self.rows.iter().flat_map(|(rows, _)| rows) {
                let id = r.id.to_ascii_lowercase();
                if asked.contains(&id) && !held.contains_key(&id) {
                    held.insert(id, crate::queue::place_of(r));
                }
            }
        }
        move |id: &str| held.get(&id.to_ascii_lowercase()).copied()
    }

    fn placed_now(&self) -> bool {
        let placed = self.queue_places();
        self.queue.items.iter().all(|q| placed(&q.id).is_some()) || self.places_read.get(&(self.book_mark, self.rows_gen, self.home.as_ref().map(|h| h.root().to_path_buf()))).is_some()
    }

    pub fn sendable_here(&self) -> usize {
        self.next_batch_here(usize::MAX).len()
    }

    pub fn next_batch_here(&self, n: usize) -> Vec<String> {
        self.next_lane_here(n).map(|(_, ids)| ids).unwrap_or_default()
    }

    pub fn next_lane_here(&self, n: usize) -> Option<(u64, Vec<String>)> {
        if let Some(lane) = self.next_lane(n) {
            return Some(lane);
        }
        let key = (self.book_mark, self.rows_gen, self.home.as_ref().map(|h| h.root().to_path_buf()));
        self.places_read.get_or(key, || {
            let pile = self.home.as_ref().and_then(|h| h.ledger().ok()).and_then(|l| l.pile().ok()).map(|p| p.items).unwrap_or_default();
            galeed_seal::queue::places_of(&pile)
        });
        self.next_lane(n)
    }

    pub fn batches_through(&self, own: &str) -> Option<usize> {
        let placed = self.queue_places();
        let key = (self.book_mark, self.rows_gen, self.home.as_ref().map(|h| h.root().to_path_buf()));
        let places = self.places_read.get(&key);
        let by_rows = self.queue.items.iter().all(|q| placed(&q.id).is_some());
        let place = |id: &str| if by_rows { placed(id) } else { places.as_ref().and_then(|p| p.get(&id.to_ascii_lowercase()).copied()) };
        let mut left = self.queue.clone();
        left.items.retain(|q| !q.step.in_flight());
        for n in 1..=left.items.len() {
            let (_, ids) = left.next_batch(usize::MAX, &place)?;
            if ids.iter().any(|i| i.eq_ignore_ascii_case(own)) {
                return Some(n);
            }
            left.items.retain(|q| !ids.contains(&q.id));
        }
        None
    }

    pub fn next_batch(&self, n: usize) -> Vec<String> {
        self.next_lane(n).map(|(_, ids)| ids).unwrap_or_default()
    }

    pub fn next_lane(&self, n: usize) -> Option<(u64, Vec<String>)> {
        let rows = self.rows.as_ref().map(|(r, _)| r.as_slice());
        let placed = crate::queue::place_in(rows);
        let anchoring = |(c, ids): (u64, Vec<String>)| (if c == 0 { self.settings.chain_id().unwrap_or(0) } else { c }, ids);
        if crate::placing::lanes_open(self).items.iter().all(|q| placed(&q.id).is_some()) {
            return crate::placing::lanes_open(self).next_batch(n, placed).map(anchoring);
        }
        let key = (self.book_mark, self.rows_gen, self.home.as_ref().map(|h| h.root().to_path_buf()));
        let Some(places) = self.places_read.get(&key) else {
            self.rows_wanted.store(true, std::sync::atomic::Ordering::Relaxed);
            return None;
        };
        crate::placing::lanes_open(self).next_batch(n, |id| places.get(&id.to_ascii_lowercase()).copied()).map(anchoring)
    }

    pub fn basis_chains(&self) -> Vec<(u64, crate::key::Address, u64)> {
        let (Some(chain), Some(registry)) = (self.settings.chain_id(), self.settings.registry()) else { return Vec::new() };
        let mut out = vec![(chain, registry, self.settings.from_block())];
        for e in &self.settings.earlier() {
            if !out.iter().any(|(c, _, _)| *c == e.chain_id) {
                out.push((e.chain_id, crate::key::Address(e.registry), e.from_block));
            }
        }
        out
    }

    pub fn rest_key_tail(&self, base: &str) -> Option<String> {
        self.machine.rest_keys.tail(&galeed_chain::rest::service_key(base)?)
    }

    pub fn rest_key_said(&self, base: &str) -> String {
        use crate::lang::{fill1, t, Key};
        match self.rest_key_tail(base) {
            Some(k) => fill1(Key::NetRestKeyTail, &k),
            None if galeed_chain::rest::service_key(base).is_some_and(|s| galeed_chain::rest::file_gives(&s)) => t(Key::NetRestKeyFromFile).to_string(),
            None => t(Key::NetRestNoKey).to_string(),
        }
    }

    pub fn lanes(&self) -> Vec<crate::chainx::Lane> {
        self.basis_chains()
            .into_iter()
            .map(|(chain, registry, from_block)| crate::chainx::Lane {
                chain,
                registry: registry.0,
                urls: self.endpoints.iter().filter(|e| e.chain == chain).map(|e| e.url.clone()).collect(),
                from_block,
            })
            .collect()
    }

    pub fn unlocked(&self) -> bool {
        self.vault.keys_ready()
    }

    pub fn may_save_settings(&self) -> Result<(), Fault> {
        if self.home.is_none() {
            return Err(Fault::known(Known::NoHome, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::Tail211).to_string())));
        }
        if !self.settings_writable() {
            return Err(Fault::known(
                Known::ReadOnly,
                crate::lang::both_of(|| match self.lock.as_ref() {
                    Some(l) => crate::lang::filln(crate::lang::Key::Tail006, &[&(l.holder()).to_string()]),
                    None => crate::lang::t(crate::lang::Key::Tail212).to_string(),
                }),
            ));
        }
        Ok(())
    }

    pub fn save_settings(&self) -> Result<(), Fault> {
        self.may_save_settings()?;
        let h = self.home.as_ref().expect("上一句已经问过家在不在");
        self.settings.write(h)
    }

    pub fn commit_settings(&mut self, f: impl FnOnce(&mut Settings)) -> Result<(), Fault> {
        self.may_save_settings()?;
        let mut next = self.settings.clone();
        f(&mut next);
        let h = self.home.as_ref().expect("上一句已经问过家在不在");
        next.write(h)?;
        let moved = gas_source(&self.settings) != gas_source(&next);
        let nodes_moved = crate::chainx::nodes_of(&self.settings) != crate::chainx::nodes_of(&next);
        self.settings = next;
        if moved {
            self.gas_void();
        }
        if nodes_moved {
            crate::chainx::forget_serving();
        }
        self.tasks.read_logs_at(crate::chainx::index_table(&self.settings));
        Ok(())
    }

    pub fn gas_void(&mut self) {
        self.gas = None;
        self.gas_lane = None;
        self.fees = None;
        self.fees_left.clear();
        self.gas_epoch += 1;
    }

    pub fn gas_out_of_date(&self) -> bool {
        self.gas_asked != Some(self.gas_epoch)
    }

    pub fn broken(&self) -> bool {
        self.reconciled
            .as_ref()
            .map(|(l, _, _)| l == galeed::tokens::Label::BrokenChain.as_str())
            .unwrap_or(false)
    }

    pub fn banner(&self) -> Banner {
        if let Some(to) = self.handed.as_ref() {
            return Banner::Handed(to.clone());
        }
        if self.broken() {
            return Banner::Broken;
        }
        if self.home.is_some() && self.handed_off.is_some() {
            return Banner::HandedOff;
        }
        if self.home.is_some() && self.lock.as_ref().map(|l| l.mode() == crate::lock::Mode::OtherMachine).unwrap_or(false) {
            return match self.lock.as_ref().and_then(|l| l.mark_trouble()) {
                Some(_) => Banner::MarkUnread,
                None => Banner::OtherMachine,
            };
        }
        if self.home.is_some() && !self.writable() {
            return Banner::ReadOnly(match self.lock.as_ref() {
                Some(l) => l.holder().to_string(),
                None => String::new(),
            });
        }
        if let (true, Some(s)) = (self.home.is_some(), self.unfetched.as_ref()) {
            return Banner::Unfetched(s.clone());
        }
        Banner::None
    }

    fn count_unbacked(&mut self, n: &Result<u64, Fault>) {
        match n {
            Ok(n) => self.items_now = Some(*n),
            Err(f) => {
                self.items_now = None;
                if !self.faults.iter().any(|x| x.said() == f.said()) {
                    self.faults.push(f.clone());
                }
            }
        }
    }

    pub fn bound_faults(&mut self, told: usize) -> usize {
        let over = self.faults.len().saturating_sub(FAULTS_HELD);
        self.faults.drain(..over);
        if told == usize::MAX { told } else { told.saturating_sub(over) }
    }

    fn rows_stand_on(&self, before: &AuditRead) -> bool {
        let Some(now) = self.audit.as_ref() else { return false };
        self.rows_current()
            && self.rows_of.as_ref().is_some_and(|(q, mine)| *q == self.queue && *mine == self.anchor)
            && (before.rows_gen, before.mark) == (self.rows_gen, now.mark)
            && (&before.label, before.complete, before.broken, before.entries, before.single_source) == (&now.label, now.complete, now.broken, now.entries, now.single_source)
            && before.nodes == now.nodes
            && before.unanswered == now.unanswered
            && crate::auditx::same_but_height(&before.report, &now.report)
            && crate::auditx::same_but_height(&before.fragment, &now.fragment)
    }

    pub fn book_changed(&mut self) {
        self.book_mark = self.book_mark.wrapping_add(1);
    }

    pub fn count_here(&mut self) {
        let Some(h) = self.home.as_ref() else { return };
        let seen = crate::task::Seen::of(h.root());
        self.rooted = seen.entries > 0 && (self.rooted || crate::ledgerx::rooted(h));
        self.seen_entries = Some(seen.entries);
        self.seen_queue = Some(seen.queue);
        self.copies.raise(crate::reads::Copies::Baseline, seen.seq);
        self.seen_gen = self.seen_gen.wrapping_add(1);
    }

    pub fn leave(&mut self, k: Keep) {
        self.keeps.push(k);
    }

    pub fn keep_turn(&mut self) {
        if self.keep_inline || self.keeps.is_empty() || self.tasks.in_flight(crate::task::Kind::Keep) {
            return;
        }
        let all = std::mem::take(&mut self.keeps);
        let hand = self.lock.as_ref().map(crate::lock::Lock::hand);
        let writer = self.settings_writable();
        let _ = crate::action::behind(self, crate::task::Kind::Keep, move || Ok(Done::Kept(keep(all, hand, writer))));
    }

    fn home_is(&self, root: &std::path::Path) -> bool {
        self.home.as_ref().is_some_and(|h| crate::home::same_place(h.root(), root))
    }

    pub fn kept(&mut self, all: &[Kept]) {
        use crate::reads::Copies;
        let here = |shell: &Shell, root: &std::path::Path| shell.home_is(root);
        for k in all {
            match k {
                Kept::Machine(Ok(m), at) => {
                    if self.copies.takes(Copies::Machine, *at) {
                        self.machine = m.clone();
                    } else {
                        self.leave(Keep::Machine);
                    }
                }
                Kept::Machine(Err(f), _) | Kept::Wrote(Err(f)) | Kept::Settings { settings: Err(f), .. } => self.faults.push(f.clone()),
                Kept::Wrote(Ok(())) => {}
                Kept::Settings { root, settings, at } => {
                    if here(self, root) {
                        self.take_settings(root, settings, *at);
                    }
                }
                Kept::Register(Ok(v), at) => {
                    if self.copies.takes(Copies::Register, *at) {
                        self.seat_identities(Some(v.clone()));
                    } else {
                        self.leave(Keep::Register);
                    }
                }
                Kept::Register(Err(f), _) => self.faults.push(f.clone()),
                Kept::Queue { root, queue, at } => {
                    if here(self, root) {
                        self.take_queue(root, queue, *at);
                        self.reread(Reread::Landed);
                    }
                }
                Kept::Tail { root, mark, entries } => match mark {
                    Ok(s) if here(self, root) => {
                        self.unfetched = s.clone();
                        if self.seen_entries != Some(*entries) {
                            self.book_changed();
                            self.tail_asked = Some(self.book_mark);
                        }
                        self.reread(Reread::Landed);
                    }
                    Ok(_) => {}
                    Err(f) => self.faults.push(f.clone()),
                },
            }
        }
    }

    fn dropped(&mut self, o: &crate::task::Outcome) {
        if let Some(f) = o.result.as_ref().err().filter(|_| !o.cut_short) {
            self.faults.push(f.clone());
        }
    }

    pub fn follow_disk(&mut self, now: f64) {
        if now - self.followed_at < FOLLOW_EVERY || self.swapping || !self.unlocked() || self.tasks.in_flight(crate::task::Kind::Look) {
            return;
        }
        let Some(root) = self.home.as_ref().map(|h| h.root().to_path_buf()).filter(|r| !crate::desk_port::landing_in(r)) else { return };
        self.followed_at = now;
        let base = Base { r#gen: self.seen_gen, entries: self.seen_entries, queue: self.seen_queue, pens: self.seen_pens, rooted: self.rooted };
        let _ = crate::action::behind(self, crate::task::Kind::Look, move || Ok(Done::Looked(Box::new(look(&root, base)))));
    }

    fn take_queue(&mut self, root: &std::path::Path, q: &Result<crate::queue::Queue, Fault>, at: u64) -> bool {
        match q {
            Ok(q) if self.copies.takes(crate::reads::Copies::Queue, at) => {
                self.queue = q.clone();
                true
            }
            Ok(_) => {
                self.leave(Keep::Queue { root: root.to_path_buf() });
                false
            }
            Err(e) => {
                self.faults.push(e.clone());
                false
            }
        }
    }

    fn take_settings(&mut self, root: &std::path::Path, st: &Result<Settings, Fault>, at: u64) {
        match st {
            Ok(st) if self.copies.takes(crate::reads::Copies::Settings, at) => {
                self.settings = st.clone();
                self.tasks.read_logs_at(crate::chainx::index_table(&self.settings));
            }
            Ok(_) => self.leave(Keep::Settings { root: root.to_path_buf() }),
            Err(e) => self.faults.push(e.clone()),
        }
    }

    pub fn looked(&mut self, l: &Looked) -> bool {
        let here = self.home_is(&l.root);
        if l.base.r#gen != self.seen_gen || !here || !self.unlocked() || self.swapping || crate::desk_port::landing_in(&l.root) {
            self.looks_dropped += 1;
            return false;
        }
        let mut moved = false;
        if let Some((handed, troubles)) = &l.handed {
            self.seen_pens = l.pens;
            self.handed_off = handed.clone();
            self.faults.extend(troubles.iter().cloned());
            moved = true;
        }
        if let (Some(seen), Some(f)) = (l.base.entries, l.files.as_ref()) {
            self.reread(Reread::Files);
            self.book_changed();
            let on_disk = match &f.mark {
                Ok((m, there)) => {
                    self.unfetched = m.clone();
                    *there
                }
                Err(e) => {
                    self.faults.push(e.clone());
                    self.unfetched = Some(crate::restorex::State::Unfetched);
                    true
                }
            };
            if on_disk && self.unfetched.is_none() {
                self.tail_wanted = true;
            }
            self.tail_again |= self.unfetched.is_some() || on_disk;
            self.rooted = f.rooted;
            self.take_queue(&l.root, &f.queue, l.queue_at);
            self.take_settings(&l.root, &f.settings, l.settings_at);
            self.followed |= l.now.entries > seen;
            moved = true;
        } else if let Some(q) = &l.queue {
            self.take_queue(&l.root, q, l.queue_at);
            self.reread(Reread::Files);
            moved = true;
        }
        self.seen_entries = Some(l.now.entries);
        self.seen_queue = Some(l.now.queue);
        self.copies.raise(crate::reads::Copies::Baseline, l.now.seq);
        moved
    }

    pub fn follow_wake(&self, now: f64) -> Option<f64> {
        let wanted = self.home.is_some() && self.unlocked() && !self.swapping && self.machine.cli_path() == crate::machine::CliPath::Alone;
        wanted.then(|| (self.followed_at + FOLLOW_EVERY - now).max(0.0))
    }

    pub fn take_measure_due(&mut self) -> bool {
        let due = self.home.is_some() && self.archive_mark != Some(self.book_mark) && !self.tasks.in_flight(crate::task::Kind::Archive) && !self.swapping;
        if due {
            self.archive_mark = Some(self.book_mark);
        }
        due
    }

    pub fn archive_now(&self) -> Option<&ArchiveRead> {
        self.archive.as_ref().filter(|a| a.mark == self.book_mark)
    }

    pub fn backup_carries(&self) -> Option<(usize, usize)> {
        let ids = self.identities.as_ref().map(|r| r.rows.len()).unwrap_or(0);
        self.archive_now().and_then(|a| a.backed).map(|items| (ids, items))
    }

    fn queue_follows_ledger(&mut self) {
        let fresh = self.audit_in_step();
        let Some((rows, _)) = self.rows.as_ref() else { return };
        let on_chain = crate::own::on_chain(self, rows);
        let owed: Vec<(String, bool)> = if fresh { crate::own::owed(self, rows) } else { Vec::new() };
        if on_chain.is_empty() && owed.is_empty() {
            return;
        }
        if !self.lock.as_ref().is_some_and(|l| l.mode().writable()) {
            return;
        }
        let Some(root) = self.home.as_ref().map(|h| h.root().to_path_buf()) else { return };
        let owed_ids: Vec<String> = owed.iter().map(|(id, _)| id.clone()).collect();
        match crate::onchain::requeue(&crate::home::Home::bare(root), &on_chain, &owed_ids, &crate::own::chains_read(self), (self.clock)()) {
            Ok(q) => {
                if let Some((rows, _)) = self.rows.as_mut() {
                    for r in rows.iter_mut().filter(|r| owed.iter().any(|(id, _)| id == &r.id)) {
                        r.lamp = crate::ledgerx::lamp_of(&r.id, false, &q);
                    }
                }
                self.queue = q;
            }
            Err(f) => self.faults.push(f),
        }
    }

    fn published_ids(&self) -> Vec<String> {
        let mut out: Vec<String> = self.audit.as_ref().map(|a| crate::onchain::anchored(&a.report).into_iter().collect()).unwrap_or_default();
        out.extend(self.remembered.iter().flat_map(|r| r.rows.iter().map(|(id, _)| id.to_ascii_lowercase())));
        out
    }

    pub fn queue_uncovered_now(&self) -> bool {
        let Some(pile) = self.home.as_ref().and_then(|h| h.ledger().ok()).and_then(|l| l.pile().ok()) else { return false };
        !crate::queue::uncovered(&self.queue, &pile.items, &self.published_ids()).is_empty()
    }

    pub fn catch_up_from_report(&mut self) -> bool {
        let Some(a) = crate::onchain::whole_reading(self) else { return false };
        if !self.lock.as_ref().is_some_and(|l| l.mode().writable()) {
            return false;
        }
        let (Some(root), Some(chain)) = (self.home.as_ref().map(|h| h.root().to_path_buf()), self.settings.chain_id()) else { return false };
        let Some(pile) = self.home.as_ref().and_then(|h| h.ledger().ok()).and_then(|l| l.pile().ok()) else { return false };
        let published = self.published_ids();
        let local = crate::queue::uncovered(&self.queue, &pile.items, &published);
        let unanchored: Vec<String> = crate::onchain::owed(&a.report, &local, &pile.items).into_iter().filter(|id| !crate::onchain::held(self, id)).map(|id| id.to_ascii_lowercase()).collect();
        let mut entries: Vec<String> = crate::onchain::anchored(&a.report).into_iter().collect();
        entries.extend(unanchored.iter().cloned());
        let owed = crate::queue::Owed { entries, unanchored, complete: a.label == galeed::audit::LABEL_COMPLETE };
        let others: Vec<u64> = crate::own::chains_read(self).into_iter().filter(|c| *c != chain).collect();
        match crate::queue::caught_up(&crate::home::Home::bare(root), chain, &others, (self.clock)(), &published, owed, &a.report) {
            Ok(q) => self.queue = q,
            Err(f) => self.faults.push(f),
        }
        false
    }

    pub fn catching_up(&self) -> bool {
        self.tasks.in_flight(crate::task::Kind::Keep)
    }

    pub fn chain_set(&self) -> bool {
        self.settings.chain_id().is_some() && self.settings.registry().is_some() && !self.endpoints.is_empty()
    }

    fn audit_possible(&self) -> bool {
        if self.home.is_none() || !self.rooted {
            return false;
        }
        if self.settings.chain_id().is_none() || self.settings.registry().is_none() || self.endpoints.is_empty() {
            return false;
        }
        !self.tasks.in_flight(crate::task::Kind::Audit) && !self.home.as_ref().is_some_and(|h| crate::desk_port::landing_in(h.root()))
    }

    pub fn audit_stale(&self) -> bool {
        self.audit_possible() && self.audit_asked != Some(self.book_mark)
    }

    pub fn take_tail_due(&mut self) -> bool {
        let due = self.tail_due();
        if due {
            self.tail_asked = Some(self.book_mark);
        }
        due
    }

    pub fn set_up(&self) -> Option<SetUp> {
        if self.settings.role != crate::roles::Role::Judge {
            return None;
        }
        self.set_up_seat()
    }

    pub fn set_up_seat(&self) -> Option<SetUp> {
        if self.rooted {
            return None;
        }
        Some(if self.unfetched.is_some() { SetUp::Fetch } else { SetUp::Create })
    }

    pub fn tail_due(&self) -> bool {
        self.home.is_some()
            && (self.unfetched.is_some() || self.tail_wanted)
            && self.settings.chain_id().is_some()
            && self.settings.registry().is_some()
            && !self.endpoints.is_empty()
            && !self.tasks.in_flight(crate::task::Kind::Fetch)
            && self.tail_asked != Some(self.book_mark)
    }

    pub fn audit_lags(&self, now: f64) -> bool {
        self.audit_again_at().is_some_and(|at| now >= at)
    }

    fn audit_again_at(&self) -> Option<f64> {
        self.audit_lag_at().filter(|_| self.audit_possible())
    }

    pub fn audit_lag_at(&self) -> Option<f64> {
        let a = self.audit.as_ref()?;
        if self.audit_behind().is_empty() {
            return None;
        }
        let tried = self.tasks.landed_at(crate::task::Kind::Audit).map_or(a.at, |t| t.max(a.at));
        let at = tried + AUDIT_LAG_AGAIN;
        match &self.audit_lag_since {
            Some((since, _)) if at > since + AUDIT_LAG_BOUND => None,
            _ => Some(at),
        }
    }

    pub fn audit_behind(&self) -> Vec<String> {
        crate::own::receipts_behind(self)
    }

    pub fn audit_lag_stopped(&self) -> Option<Vec<String>> {
        let behind = self.audit_behind();
        (!behind.is_empty() && self.audit_lag_since.is_some() && self.audit_lag_at().is_none()).then_some(behind)
    }

    fn note_audit_lag(&mut self, now: f64) {
        let behind: std::collections::BTreeSet<String> = self.audit_behind().into_iter().collect();
        if behind.is_empty() {
            self.audit_lag_since = None;
            return;
        }
        let fresh = match &self.audit_lag_since {
            Some((_, seen)) => !behind.is_subset(seen),
            None => true,
        };
        if fresh {
            self.audit_lag_since = Some((now, behind));
        }
    }

    pub fn audit_at(&self, last_tick: f64) -> Option<f64> {
        let every = self.settings.audit_every;
        (every > 0 && self.audit_possible()).then(|| self.tasks.landed_at(crate::task::Kind::Audit).unwrap_or(last_tick) + every as f64)
    }

    pub fn audit_due(&self, now: f64, last_tick: f64) -> bool {
        self.audit_at(last_tick).is_some_and(|at| now >= at)
    }

    pub fn next_reading_at(&self, last_tick: f64) -> Option<f64> {
        [self.audit_at(last_tick), self.audit_again_at()].into_iter().flatten().reduce(f64::min)
    }

    pub fn writable(&self) -> bool {
        if self.broken() || self.handed.is_some() {
            return false;
        }
        self.lock.as_ref().map(|l| l.mode().writable()).unwrap_or(false)
    }

    pub fn settings_writable(&self) -> bool {
        self.lock.as_ref().map(|l| l.mode().writable()).unwrap_or(false)
    }

    pub fn pen_here(&self) -> bool {
        self.writable() && self.handed_off.is_none() && self.office_trouble.is_none()
    }

    pub fn may_send(&self) -> bool {
        !self.broken() && self.lock.as_ref().map(|l| l.mode().writable()).unwrap_or(false)
    }

    pub fn may_hold_entries(&self) -> Result<(), Fault> {
        if let Some(f) = self.office_trouble.as_ref() {
            return Err(f.clone());
        }
        if let Some(to) = self.handed.as_ref() {
            return Err(Fault::known(Known::HandedOver, to.clone()));
        }
        let Some(l) = self.lock.as_ref() else {
            return Err(Fault::known(Known::NoHome, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::Tail005).to_string())));
        };
        if !l.mode().writable() {
            return Err(Fault::known(Known::ReadOnly, crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::Tail006, &[&(l.holder()).to_string()]))));
        }
        Ok(())
    }

    pub fn may_write_entries(&self) -> Result<(), Fault> {
        self.seat_gates()?;
        if let Some(home) = self.home.as_ref() {
            crate::sendx::write_gates(home.root())?;
        }
        self.writer_lock()?;
        if let Some(home) = self.home.as_ref() {
            crate::sendx::lift_met(home.root())?;
        }
        Ok(())
    }

    fn seat_gates(&self) -> Result<(), Fault> {
        if let Some(f) = self.office_trouble.as_ref() {
            return Err(f.clone());
        }
        if let Some(to) = self.handed.as_ref() {
            return Err(Fault::known(Known::HandedOver, to.clone()));
        }
        Ok(())
    }

    pub fn may_write_entries_shown(&self) -> Result<(), Fault> {
        self.seat_gates()?;
        if let Some(home) = self.home.as_ref() {
            let role = self.settings.role;
            let mut held = self.gates_shown.lock().unwrap_or_else(|p| p.into_inner());
            if !held.as_ref().is_some_and(|g| g.moved == self.moved && g.role == role && g.root == home.root()) {
                *held = Some(GatesShown { root: home.root().to_path_buf(), role, moved: self.moved, said: crate::sendx::write_gates(home.root()) });
            }
            if let Some(Err(f)) = held.as_ref().map(|g| &g.said) {
                return Err(f.clone());
            }
        }
        self.writer_lock()
    }

    pub fn may_send_entries(&self) -> Result<(), Fault> {
        match self.may_write_entries() {
            Err(f) if f.which() == Some(Known::HandedOver) => {
                if let Some(home) = self.home.as_ref() {
                    crate::sendx::write_gates(home.root())?;
                }
                self.writer_lock()
            }
            asked => asked,
        }
    }

    fn writer_lock(&self) -> Result<(), Fault> {
        let Some(l) = self.lock.as_ref() else {
            return Err(Fault::known(Known::NoHome, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::Tail005).to_string())));
        };
        if !l.mode().writable() {
            return Err(Fault::known(
                Known::ReadOnly,
                crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::Tail006, &[&(l.holder()).to_string()])),
            ));
        }
        if let Some(home) = self.home.as_ref() {
            let moved = match crate::lock::mark_read(home) {
                crate::lock::Mark::Machine(m) => Some(self.desk.machine.clone()).filter(|x| !x.is_empty()).map_or(true, |me| me != m),
                crate::lock::Mark::Unread(_) => true,
                crate::lock::Mark::None => false,
            };
            if moved {
                let holder = crate::lang::filln(crate::lang::Key::TailOtherMachine, &[&crate::lock::mark_path(home).display().to_string()]);
                return Err(Fault::known(Known::ReadOnly, crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::Tail006, &[&holder]))));
            }
        }
        crate::onchain::broken_gate(self)?;
        Ok(())
    }

    pub fn may_root(&self) -> Result<(), Fault> {
        self.may_write_entries()
    }

    pub fn may_anchor(&self) -> Result<(), Fault> {
        crate::onchain::broken_gate(self)?;
        let Some(l) = self.lock.as_ref() else {
            return Err(Fault::known(Known::NoHome, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::Tail005).to_string())));
        };
        if !l.mode().writable() {
            return Err(Fault::known(Known::ReadOnly, crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::Tail006, &[&(l.holder()).to_string()]))));
        }
        Ok(())
    }

    pub fn hydrate(&mut self, home: &crate::home::Home) -> Result<(), Fault> {
        let read = Hydrated::read(home)?;
        self.install(read);
        Ok(())
    }

    pub fn install(&mut self, h: Hydrated) {
        let Hydrated { settings, endpoints, seen_entries, seen_queue, seen_seq, queue, rooted, remembered, unfetched, handed_off, troubles } = h;
        self.settings = settings;
        self.endpoints = endpoints;
        self.tasks.read_logs_at(crate::chainx::index_table(&self.settings));
        self.seen_entries = Some(seen_entries);
        self.seen_queue = Some(seen_queue);
        self.copies.raise(crate::reads::Copies::Baseline, seen_seq);
        self.seen_gen = self.seen_gen.wrapping_add(1);
        self.queue = queue;
        self.rooted = rooted;
        self.remembered = remembered;
        self.unfetched = unfetched;
        self.handed_off = handed_off;
        self.seen_pens = pens_mark();
        self.faults.extend(troubles);
    }




    pub fn stale_rows(&mut self) {
        self.rows_gen += 1;
        self.tasks.forget(crate::task::Kind::Ledger);
    }

    pub fn reread(&mut self, why: Reread) {
        for s in crate::reads::Cause::stales(why) {
            match s {
                Stale::Rows => self.stale_rows(),
            }
        }
    }

    pub fn rows_current(&self) -> bool {
        self.rows.is_some() && self.rows_at == self.rows_gen
    }

    pub fn ledger_verdict(&self) -> Option<Verdict> {
        let a = self.audit.as_ref()?;
        let ok = !a.broken && crate::audit::faults(&a.report).unwrap_or(0) == 0;
        Some(if ok { Verdict::Normal } else { handed_on(&a.report, a.broken, self.handed.as_deref()).map_or(Verdict::Abnormal, Verdict::HandedOn) })
    }

    pub fn audit_in_step(&self) -> bool {
        let Some(a) = self.audit.as_ref() else { return false };
        if !crate::auditx::whole(&a.label, a.asked, &a.unanswered) {
            return false;
        }
        if a.mark == self.book_mark {
            return true;
        }
        let on = self.on_chain();
        self.written_since(a).is_some_and(|ids| ids.iter().all(|id| on.anywhere(id)))
    }

    fn written_since(&self, a: &AuditRead) -> Option<Vec<String>> {
        let (then, now) = (a.seen?, self.seen_entries?);
        let more = now.checked_sub(then)?;
        if more == 0 {
            return Some(Vec::new());
        }
        if !self.rows_current() {
            return None;
        }
        let rows = &self.rows.as_ref()?.0;
        (rows.len() >= more).then(|| rows[..more].iter().map(|r| r.id.clone()).collect())
    }

    pub fn on_chain(&self) -> crate::chainx::OnChain {
        let read: Vec<(Option<u64>, String)> = match self.audit.as_ref() {
            Some(a) => self.basis_chains().into_iter().flat_map(|(c, _, _)| crate::auditx::anchored_on(&a.report, c).into_iter().map(move |id| (Some(c), id))).collect(),
            None => Vec::new(),
        };
        crate::chainx::OnChain::of(read, &self.queue)
    }

    pub fn audit_report_in_step(&self) -> Option<&galeed::json::Value> {
        self.audit.as_ref().filter(|_| self.audit_in_step()).map(|a| &a.report)
    }

    fn gas_landed(&mut self, d: &Done) {
        if let Some(chain) = crate::landing::paid_on(d) {
            self.chain_gas.void(chain);
        }
    }

    pub fn source_changed(&mut self, scope: Source) {
        self.tasks.new_epoch();
        let home = scope == Source::Home;
        let Shell {
            desk: _,
            page: _,
            documents: _,
            moved: _,
            gates_shown: _,
            fetch_checks_tail: _,
            resume_blocked: _,
            tasks: _,
            fonts: _,
            font_missing: _,
            last: _,
            endpoints: _,
            faults: _,
            skinned: _,
            anchor: _,
            identities: _,
            backup_seen: _,
            new_words: _,
            new_label: _,
            opened: _,
            words: _,
            book_mark: _,
            send_backoff: _,
            receipt_backoff: _,
            anchor_wait: _,
            remembered,
            clock: _,
            peeks: _,
            keeps: _,
            keep_inline: _,
            chain_check: _,
            chain_saved: _,
            chain_reads,
            chain_gas,
            unfetched,
            handed_off,
            seen_pens,
            vault: _,
            vault_recoverable: _,
            primary: _,
            rekeying: _,
            swapping: _,
            seat_wish: _,
            identity_wish: _,
            places_read: _,
            rows_wanted: _,
            backup_made: _,
            backup_peek: _,
            items_now: _,
            door: _,
            door_doing: _,
            door_asked: _,
            door_told: _,
            door_waker: _,
            door_shut: _,
            door_too_long: _,
            door_place: _,
            door_off: _,
            door_answered: _,
            cli_path: _,
            ai_config: _,
            credential: _,
            passes: _,
            seen_entries,
            seen_queue,
            followed_at: _,
            seen_gen: _,
            copies: _,
            regain_stop: _,
            update: _,
            looks_dropped: _,
            archive_mark,
            landed,
            followed,
            vault_said: _,
            gate_said: _,
            said: _,
            machine: _,
            held_back: _,
            home: _,
            lock: _,
            attention: _,
            settings: _,
            queue: _,
            rooted: _,
            rows,
            rows_gen,
            rows_at: _,
            rows_of,
            counting: _,
            measure_next,
            audit,
            office_trouble,
            audit_asked,
            audit_lag_since,
            tail_asked,
            tail_wanted,
            tail_again,
            set_aside: _,
            sent,
            gas,
            gas_lane,
            door_followed: _,
            fees,
            fees_left,
            stuck,
            gas_epoch,
            gas_asked: _,
            resumed_at: _,
            failed,
            archive,
            chain,
            reconciled,
            reconciled_at,
            pen,
            handed,
            notices,
            fresh,
            status,
            status_from,
            chain_read_at,
            chain_time,
            fetch_conflict,
        } = self;
        *fetch_conflict = None;
        *rows = None;
        *rows_gen += 1;
        *audit = None;
        *office_trouble = None;
        *audit_asked = None;
        *audit_lag_since = None;
        *tail_asked = None;
        *rows_of = None;
        *measure_next = false;
        *tail_wanted = false;
        *tail_again = false;
        *sent = None;
        *gas = None;
        *gas_lane = None;
        *fees = None;
        fees_left.clear();
        *stuck = None;
        *gas_epoch += 1;
        failed.clear();
        *archive = None;
        *archive_mark = None;
        if home {
            *seen_entries = None;
            *seen_queue = None;
        }
        *landed = None;
        *followed = false;
        chain_reads.clear();
        chain_gas.clear();
        if !home {
            return;
        }
        *chain = None;
        *reconciled = None;
        *pen = Pen::Held(crate::auditx::PenWhy::Unread);
        *reconciled_at = None;
        *handed = None;
        *remembered = None;
        *unfetched = None;
        *handed_off = None;
        *seen_pens = None;
        notices.clear();
        fresh.clear();
        *status = None;
        *status_from = None;
        *chain_read_at = None;
        *chain_time = None;
    }

    pub fn trouble(&mut self, f: Fault) -> crate::action::Applied {
        self.faults.push(f.clone());
        crate::action::Applied::Trouble(f)
    }

    fn fetch_landed(&mut self, root: &std::path::Path, tail: &crate::restorex::Tail) {
        let here = self.home_is(root);
        if here {
            self.tail_wanted = false;
            self.tail_asked = Some(self.book_mark);
        }
        self.leave(Keep::Tail { root: root.to_path_buf(), tail: tail.clone() });
        self.stale_rows();
    }

    pub fn gate_refused(&mut self, f: &crate::fault::Fault) {
        if f.which() == Some(crate::fault::Known::NewerElsewhere) {
            if let Some(home) = self.home.as_ref() {
                if let Ok(s) = crate::restorex::read(home) {
                    self.unfetched = s;
                }
            }
        }
    }

    pub fn drain(&mut self) -> Vec<Outcome> {
        self.keep_inline = true;
        let mut got = self.drain_at(0.0);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while self.tasks.in_flight(crate::task::Kind::Keep) && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(1));
            got.extend(self.drain_at(0.0));
        }
        self.keep_inline = false;
        self.keep_now();
        got
    }

    pub fn keep_now(&mut self) {
        if self.keeps.is_empty() {
            return;
        }
        let all = std::mem::take(&mut self.keeps);
        let hand = self.lock.as_ref().map(crate::lock::Lock::hand);
        let out = keep(all, hand, self.settings_writable());
        self.kept(&out);
        self.moved += 1;
    }

    pub fn drain_at(&mut self, now: f64) -> Vec<Outcome> {
        if let Some(f) = trace::take_full() {
            self.faults.push(f);
        }
        self.credential_tick();
        let mut got = self.tasks.drain_at(now);
        let unkept = galeed_chain::settled::unkept();
        if !unkept.is_empty() {
            self.faults.push(crate::fault::Fault::known(crate::fault::Known::ReadsUnkept, unkept.join("; ")));
        }
        if got.iter().any(|o| matches!(o.kind, crate::task::Kind::Seat | crate::task::Kind::Vault)) {
            crate::kept::forget();
        }
        let _ = crate::own::gas_spent(&mut self.chain_gas);
        let audited = got.iter().any(|o| o.kind == crate::task::Kind::Audit);
        for o in got.iter_mut() {
            if let Ok(d) = &o.result {
                self.gas_landed(d);
            }
            if let Some(seen) = o.seen.as_ref().filter(|s| self.copies.newer(crate::reads::Copies::Baseline, s.seq) && self.home_is(&s.root)) {
                self.copies.raise(crate::reads::Copies::Baseline, seen.seq);
                self.seen_entries = Some(seen.entries);
                self.seen_queue = Some(seen.queue);
                self.seen_gen = self.seen_gen.wrapping_add(1);
            }
            if o.renoded {
                continue;
            }
            if crate::landing::goes_back(o.kind, crate::landing::Back::Vault) {
                let got = o.result.clone().map(|d| match d {
                    Done::Vault(v) => v,
                    _ => crate::task::Vault::Opened,
                });
                let said = crate::action::vault_landed(self, got);
                self.vault_said = Some(said);
                continue;
            }
            if let (crate::task::Kind::Gate, Ok(Done::GatePassed { root, then, pass })) = (o.kind, &o.result) {
                if let Some(said) = crate::action::gate_landed(self, root.clone(), (**then).clone(), pass, o.stale) {
                    self.gate_said = Some(said);
                }
                continue;
            }
            if crate::action::lands_said(o.kind) {
                if o.kind == crate::task::Kind::Migrate {
                    self.swapping = false;
                }
                let behind = o.kind == crate::task::Kind::Gas && self.gas_out_of_date();
                if behind && !o.stale {
                    let f = crate::fault::Fault::known(crate::fault::Known::GasNotShown, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::TailGasBehind).to_string()));
                    self.said.insert(o.kind, crate::action::Applied::Trouble(f));
                } else if o.stale {
                    self.dropped(&o);
                } else {
                    let said = crate::action::landed(self, o.kind, o.result.clone());
                    self.said.insert(o.kind, said);
                }
                continue;
            }
            if o.stale {
                self.dropped(&o);
                continue;
            }
            if o.kind == crate::task::Kind::Fetch {
                self.swapping = false;
            }
            match &o.result {
                Ok(_) => {
                    self.failed.remove(&o.kind);
                }
                Err(f) => {
                    self.failed.insert(o.kind, f.clone());
                    self.gate_refused(f);
                    if o.kind == crate::task::Kind::Audit {
                        self.pen = Pen::Held(crate::auditx::PenWhy::Failed(f.which().map_or("UNKNOWN", |k| k.as_str())));
                    }
                    if o.kind == crate::task::Kind::Backup {
                        self.leave(Keep::Machine);
                    }
                }
            }
            if let Ok(d) = &o.result {
                if crate::landing::chain_answered(d) {
                    if self.status_from == Some(o.kind) {
                        self.status = None;
                        self.status_from = None;
                    }
                    self.chain_read_at = Some(now);
                }
            }
            match &o.result {
                Ok(Done::Vault(_)) => {}
                Ok(Done::Path(_)) => {}
                Ok(Done::Kept(all)) => self.kept(all),
                Ok(Done::Looked(l)) => {
                    if self.looked(l) {
                        self.moved += 1;
                    }
                }
                Ok(Done::Regained { root, took }) => {
                    if self.home_is(root) {
                        let home = crate::home::Home::bare(root.clone());
                        if let Some(l) = self.lock.as_mut() {
                            l.regained(took, &home);
                        }
                    }
                }
                Ok(Done::CliPath(s)) => self.cli_path = Some(s.clone()),
                Ok(Done::Updated(l)) => {
                    let fetch_on = self.machine.update_check && self.machine.update_fetch;
                    if let Some(r) = self.update.landed(l, fetch_on) {
                        let _ = crate::action::update_fetch_of(self, r);
                    }
                    self.sweep_update();
                }
                Ok(Done::GatePassed { .. }) => {}
                Ok(Done::Gas { .. }) | Ok(Done::Copied { .. }) | Ok(Done::Seated(_)) | Ok(Done::GenesisAsked(_)) => {}
                Ok(Done::Check(r)) => self.last = Some(r.clone()),
                Ok(Done::Archive { bytes, items, skipped, machine_items, backed, mark }) => {
                    self.archive = Some(ArchiveRead {
                        bytes: *bytes,
                        items: *items,
                        skipped: *skipped,
                        backed: *backed,
                        mark: *mark,
                    });
                    self.count_unbacked(machine_items);
                }
                Ok(Done::Unbacked(n)) => self.count_unbacked(n),
                Ok(d @ Done::Chain { .. }) => {
                    if let Done::Chain { head_time: Some(t), .. } = d {
                        self.note_chain_time(*t);
                    }
                    self.chain = Some(d.clone())
                }
                Ok(Done::Audited {
                    label,
                    complete,
                    broken,
                    entries,
                    report,
                    unanswered,
                    unproven,
                    asked,
                    single_source,
                    fragment,
                    recounted,
                }) => {
                    let at = match (&self.audit, recounted) {
                        (Some(before), true) => before.at,
                        _ => now,
                    };
                    let before = self.audit.take();
                    self.audit = Some(AuditRead {
                        label: label.clone(),
                        complete: *complete,
                        broken: *broken,
                        entries: *entries,
                        report: report.clone(),
                        unanswered: unanswered.clone(),
                        unproven: unproven.clone(),
                        asked: *asked,
                        single_source: *single_source,
                        fragment: fragment.clone(),
                        at,
                        mark: self.audit_asked.unwrap_or(self.book_mark),
                        seen: if self.audit_asked.is_none_or(|m| m == self.book_mark) { self.seen_entries } else { None },
                        rows_gen: self.rows_gen,
                        nodes: self.endpoints.clone(),
                    });
                    if let Some(root) = self.home.as_ref().map(|h| h.root().to_path_buf()) {
                        let rows = crate::ledgerx::anchored_of(report);
                        let at = (self.clock)();
                        let whole = crate::auditx::whole(label, *asked, unanswered);
                        self.remembered = Some(crate::lastread::Anchored { rows: rows.clone(), at, whole });
                        self.leave(Keep::Anchored { root, rows, at, whole });
                    }
                    self.reconciled = Some((label.clone(), *complete, *entries));
                    if !*recounted {
                        self.reconciled_at = Some(crate::when::wall_secs());
                    }
                    self.pen = crate::auditx::pen_after(label, *asked, unanswered);
                    let lacks = label == galeed::tokens::Label::Unproven.as_str() || !crate::auditx::rows_of(report, galeed::tokens::Key::Missing).is_empty();
                    let asked_of = |a: &AuditRead| a.mark == self.book_mark && a.label == *label && a.report == *report && a.nodes == self.endpoints;
                    if lacks && !(!self.tail_wanted && self.tail_asked == Some(self.book_mark) && before.as_ref().is_some_and(asked_of)) {
                        self.tail_wanted = true;
                        self.tail_asked = None;
                    }
                    if *complete && !lacks && self.unfetched.is_some() {
                        self.tail_asked = None;
                        self.tail_again = true;
                    }
                    let stands = before.as_ref().is_some_and(|b| self.rows_stand_on(b));
                    if !stands {
                        self.stale_rows();
                    }
                    let r#gen = self.rows_gen;
                    if let Some(a) = self.audit.as_mut() {
                        a.rows_gen = r#gen;
                    }
                    if stands {
                        self.queue_follows_ledger();
                    }
                }
                Ok(Done::ChainChecked { cells, record, verdicts, then }) => {
                    if !crate::action::chain_checked(self, cells, record, verdicts, *then) {
                        o.stale = true;
                    }
                }
                Ok(Done::ChainRead { chain, verdicts }) => {
                    self.chain_reads.retain(|(c, _)| c != chain);
                    self.chain_reads.push((*chain, verdicts.clone()));
                    self.chain_reads.sort_by_key(|(c, _)| *c);
                }
                Ok(Done::ChainsRead(reads)) => {
                    self.chain_reads = reads.clone();
                    self.chain_reads.sort_by_key(|(c, _)| *c);
                }
                Ok(Done::ChainGas { who, chain, gas, turn }) => self.chain_gas.landed_in(*who, *chain, gas.clone(), *turn),
                Ok(Done::ChainsGas { who, each, turn }) => {
                    for (chain, gas) in each {
                        self.chain_gas.landed_in(*who, *chain, gas.clone(), *turn);
                    }
                }
                Ok(Done::Ledger { rows, strays, handed, places, r#gen }) => {
                    if *r#gen == self.rows_gen {
                        self.rows = Some((rows.clone(), *strays));
                        self.rows_at = *r#gen;
                        let root = self.home.as_ref().map(|h| h.root().to_path_buf());
                        self.places_read.put((self.book_mark, *r#gen, root), places.clone());
                        self.handed = handed.clone();
                        self.office_trouble = crate::moves::office_trouble(self);
                        self.queue_follows_ledger();
                    } else {
                        self.tasks.forget(crate::task::Kind::Ledger);
                    }
                }
                Ok(Done::Submitted { .. }) | Ok(Done::Anchored { .. }) if o.earlier => {
                    if let Some(root) = self.home.as_ref().map(|h| h.root().to_path_buf()) {
                        self.leave(Keep::Queue { root });
                    }
                    self.stuck = None;
                    self.reread(Reread::Landed);
                }
                Ok(Done::Submitted { tx, chain, url, ids, gas, queue, .. }) => {
                    self.queue = queue.clone();
                    if let Some(root) = self.home.as_ref().map(|h| h.root().to_path_buf()) {
                        self.leave(Keep::Queue { root });
                    }
                    self.gas = None;
                    self.gas_lane = None;
                    self.stuck = None;
                    self.reread(Reread::Landed);
                    if !self.lock_waits() {
                        crate::action::wait_submitted(self, tx.clone(), *chain, url.clone(), ids.clone(), *gas);
                    }
                }
                Ok(d @ Done::Anchored { .. }) => {
                    let mut was = matches!(d, Done::Anchored { confirmed: false, voided: false, whole: Some((Ok(_), _)), .. }).then(|| self.queue.clone());
                    if let Done::Anchored { queue, whole, .. } = d {
                        let root = self.home.as_ref().map(|h| h.root().to_path_buf());
                        match whole {
                            Some((Ok(q), at)) => {
                                if !root.is_some_and(|root| self.take_queue(&root, &Ok(q.clone()), *at)) {
                                    was = None;
                                }
                            }
                            Some((Err(f), _)) => {
                                self.queue = crate::queue::Queue { chain: self.settings.chain_id().unwrap_or(0), items: queue.clone(), ..Default::default() };
                                self.faults.push(f.clone());
                            }
                            None => {
                                self.queue = crate::queue::Queue { chain: self.settings.chain_id().unwrap_or(0), items: queue.clone(), ..Default::default() };
                                if let Some(root) = self.home.as_ref().map(|h| h.root().to_path_buf()) {
                                    self.leave(Keep::Queue { root });
                                }
                            }
                        }
                    }
                    self.gas = None;
                    self.gas_lane = None;
                    if let Done::Anchored { stuck, confirmed, .. } = d {
                        self.stuck = if *confirmed { None } else { stuck.clone() };
                    }
                    if let Done::Anchored { voided: true, tx, .. } = d {
                        self.faults.push(crate::fault::Fault::known(crate::fault::Known::BatchVoided, tx.clone()));
                    }
                    self.sent = Some(d.clone());
                    if was.as_ref() != Some(&self.queue) {
                        self.reread(Reread::Landed);
                        self.book_changed();
                    }
                    if matches!(d, Done::Anchored { confirmed: true, .. }) {
                        crate::action::audit_after_send(self, d);
                    }
                }
                Ok(Done::Keystore(crate::task::Keystore::BackedUp { id, path, .. })) => {
                    self.leave(Keep::BackedUp { id: id.clone(), path: path.clone() });
                }
                Ok(Done::BackupMade { path, summary }) => {
                    self.backup_made = Some((path.clone(), summary.clone()));
                    self.leave(Keep::Machine);
                }
                Ok(Done::BackupSeen { path, summary }) => self.backup_peek = Some((path.clone(), summary.clone())),
                Ok(Done::Peeked(got)) => {
                    let (ask, read) = (**got).clone();
                    self.peeks.retain(|(a, _)| a.which() != ask.which());
                    self.peeks.push((ask, read));
                }
                Ok(Done::Fetched { root, tail, .. }) => {
                    self.fetch_conflict = None;
                    self.fetch_landed(root, tail);
                }
                Ok(Done::TailChecked { checked }) => {
                    for (root, tail) in checked {
                        match tail {
                            Ok(tail) => self.fetch_landed(root, tail),
                            Err(f) => self.faults.push(f.clone()),
                        }
                    }
                }
                Ok(Done::FetchConflict { root, offline, fetched, rows }) => {
                    self.fetch_conflict = Some(Conflict { root: root.clone(), offline: *offline, fetched: *fetched, rows: rows.clone() });
                }
                Ok(Done::Reconciled { label, complete, entries }) => {
                    self.reconciled = Some((label.clone(), *complete, *entries));
                    self.reconciled_at = Some(crate::when::wall_secs());
                }
                Err(f) => {
                    if o.kind.syncs() && crate::watchx::is_network(f) {
                        self.status = Some((crate::lang::Key::StatusNet, f.evidence()));
                        self.status_from = Some(o.kind);
                    }
                    self.faults.push(f.clone())
                }
            }
        }
        if got.iter().any(|o| !matches!(&o.result, Ok(Done::Looked(l)) if l.still())) {
            self.sweep();
        }
        if !self.tasks.flying().into_iter().any(|k| k.writes_local()) && crate::keybox::finish_lock() {
            self.after_lock();
        }
        crate::action::count_turn(self);
        self.turn_sync();
        self.follow_disk(now);
        if audited {
            self.note_audit_lag(now);
        }
        if std::mem::take(&mut self.tail_again) && !self.rekeying && !self.swapping && self.take_tail_due() {
            let _ = crate::action::apply(self, crate::action::Action::CheckTail { every: false });
        }
        self.keep_turn();
        self.door_turn(&got);
        if !self.held_back.is_empty() {
            let mut all = std::mem::take(&mut self.held_back);
            all.extend(got);
            return all;
        }
        got
    }

    pub fn drain_hold(&mut self) {
        let got = self.drain_at(0.0);
        self.held_back = got;
    }

    pub(crate) fn keep_back(&mut self, got: Vec<Outcome>) {
        self.held_back = got;
    }

    pub fn idle_tick(&mut self, last: f64, now: f64) -> bool {
        if self.rekeying || self.lock_waits() || !self.unlocked() || !crate::machine::idle_locks(&self.machine, last, now) {
            return false;
        }
        matches!(crate::action::apply(self, crate::action::Action::Lock), crate::action::Applied::LockedUp)
    }

    pub fn note_chain_time(&mut self, t: u64) {
        self.chain_time = Some(self.chain_time.map(|x| x.max(t)).unwrap_or(t));
    }

    pub fn chain_reading(&self) -> Result<Option<&Done>, &Fault> {
        match (crate::landing::of(crate::task::Kind::Chain).kept, self.failed.get(&crate::task::Kind::Chain)) {
            (crate::landing::Kept::Failed, Some(f)) => Err(f),
            _ => Ok(self.chain.as_ref()),
        }
    }

    pub fn chain_now(&self) -> Option<u64> {
        use galeed::tokens::Key as T;
        let ledger = self.audit.as_ref().and_then(|a| {
            crate::auditx::rows_in(&a.report, T::Anchored)
                .iter()
                .filter_map(|r| match r.member(T::Anchors.as_str()) {
                    Some(galeed::json::Value::Arr(all)) => all.first()?.member(T::BlockTimestamp.as_str())?.as_int(),
                    _ => None,
                })
                .max()
        });
        [ledger, self.chain_time].into_iter().flatten().max()
    }

    pub fn watch_rows(&self) -> Vec<crate::watchx::Row> {
        let silent = crate::own::silent(self);
        match self.settings.role {
            crate::roles::Role::Judge => crate::watchx::author(
                self.rows.as_ref().map(|(r, _)| r.as_slice()),
                self.queue.len(),
                (self.machine.backup.as_ref(), self.items_now, self.machine.backup_failed),
                self.audit.as_ref().map(|a| (a.label.as_str(), &a.report, silent.as_slice())),
                self.ledger_verdict(),
                self.chain_now(),
            ),
            crate::roles::Role::Guild | crate::roles::Role::Verifier => crate::watchx::grantee((self.machine.backup.as_ref(), self.items_now, self.machine.backup_failed)),
        }
    }


    pub fn sweep(&mut self) {
        let rows = self.watch_rows();
        let (fresh, keys) = crate::watchx::fresh(crate::watchx::to_ring(rows), &self.settings.alarmed);
        if fresh.is_empty() {
            return;
        }
        self.settings.alarmed.extend(keys.iter().cloned());
        self.notices.extend(fresh.iter().cloned());
        self.fresh.extend(fresh);
        self.attention = true;
        if let Some(root) = self.home.as_ref().map(|h| h.root().to_path_buf()) {
            self.leave(Keep::Alarmed { root, keys });
        }
    }

    pub fn note_parts(&self) -> (&'static str, crate::lang::Key, usize, usize, usize) {
        (
            build_kind(),
            match self.lock.as_ref() {
                None => crate::lang::Key::NoteNoHome,
                Some(l) => {
                    if l.mode().writable() {
                        crate::lang::Key::NoteWriter
                    } else {
                        crate::lang::Key::NoteReader
                    }
                }
            },
            trace::dropped(),
            self.fonts.faces.len(),
            fonts::Role::ALL.len(),
        )
    }
}

fn primary_reading() -> Option<(String, crate::keybox::PrimaryKind)> {
    match crate::keybox::primary() {
        Ok(p) => p,
        Err(_) => crate::keybox::primary_kind().ok().flatten().map(|k| (String::new(), k)),
    }
}

fn gas_source(s: &Settings) -> (Option<u64>, Option<crate::key::Address>, std::collections::BTreeSet<String>, std::collections::BTreeSet<String>) {
    let rest = match s.write_chain() {
        Some(w) if s.rest_on => w.rest.iter().cloned().collect(),
        _ => std::collections::BTreeSet::new(),
    };
    (s.chain_id(), s.registry(), s.endpoints().into_iter().collect(), rest)
}

pub const FOLLOW_EVERY: f64 = 1.0;

pub const FAULTS_HELD: usize = 512;

pub const AUDIT_LAG_AGAIN: f64 = 15.0;

pub const AUDIT_LAG_BOUND: f64 = 600.0;

#[derive(Clone, Debug)]
pub enum Keep {
    Machine,
    Settings { root: std::path::PathBuf },
    Register,
    Alarmed { root: std::path::PathBuf, keys: Vec<String> },
    Anchored { root: std::path::PathBuf, rows: Vec<(String, (u64, String))>, at: u64, whole: bool },
    BackedUp { id: Option<String>, path: String },
    Queue { root: std::path::PathBuf },
    Tail { root: std::path::PathBuf, tail: crate::restorex::Tail },
}

#[derive(Clone, Debug)]
pub enum Kept {
    Machine(Result<crate::machine::Machine, Fault>, u64),
    Settings { root: std::path::PathBuf, settings: Result<Settings, Fault>, at: u64 },
    Wrote(Result<(), Fault>),
    Register(Result<crate::identity::Registry, Fault>, u64),
    Queue { root: std::path::PathBuf, queue: Result<crate::queue::Queue, Fault>, at: u64 },
    Tail { root: std::path::PathBuf, mark: Result<Option<crate::restorex::State>, Fault>, entries: usize },
}

pub fn keep(all: Vec<Keep>, hand: Option<crate::lock::Hand>, writer: bool) -> Vec<Kept> {
    use crate::reads::{ticket, Copies};
    let under = |root: &std::path::Path, f: &mut dyn FnMut() -> Result<(), Fault>| -> Result<(), Fault> {
        if writer {
            crate::lock::settling(hand.as_ref(), root, f)?
        } else {
            f()
        }
    };
    let mut out = Vec::new();
    for k in all {
        let mut one: Vec<Kept> = Vec::new();
        match k {
            Keep::Machine => {
                let at = ticket(Copies::Machine);
                one.push(Kept::Machine(crate::machine::read(), at));
            }
            Keep::Settings { root } => {
                let at = ticket(Copies::Settings);
                one.push(Kept::Settings { settings: Settings::read(&crate::home::Home::bare(root.clone())), root, at });
            }
            Keep::Register => {
                let at = ticket(Copies::Register);
                one.push(Kept::Register(crate::register::view(), at));
            }
            Keep::Alarmed { .. } if !writer => {}
            Keep::Alarmed { root, keys } => {
                let h = crate::home::Home::bare(root.clone());
                one.push(Kept::Wrote(under(&root, &mut || Settings::amend(&h, |s| {
                    for k in &keys {
                        if !s.alarmed.contains(k) {
                            s.alarmed.push(k.clone());
                        }
                    }
                }).map(|_| ()))));
            }
            Keep::Anchored { root, rows, at, whole } => {
                let h = crate::home::Home::bare(root.clone());
                one.push(Kept::Wrote(under(&root, &mut || crate::lastread::save_anchored(&h, &rows, at, whole))));
            }
            Keep::BackedUp { id, path } => {
                if let Some(id) = id {
                    if let Err(f) = crate::register::change(|reg| crate::identity::mark(reg, &id, false, true, Some(&path))) {
                        one.push(Kept::Wrote(Err(f)));
                    }
                }
                let at = ticket(Copies::Register);
                one.push(Kept::Register(crate::register::view(), at));
            }
            Keep::Queue { root } => {
                let at = ticket(Copies::Queue);
                one.push(Kept::Queue { queue: crate::queue::Queue::read(&crate::home::Home::bare(root.clone())), root, at });
            }
            Keep::Tail { root, tail } => {
                let mark = crate::home::Home::open(&root).and_then(|h| match &tail {
                    crate::restorex::Tail::Pass { .. } => crate::restorex::clear(&h).map(|_| None),
                    crate::restorex::Tail::NewerElsewhere { lacks, .. } => {
                        let s = crate::restorex::State::lacking(lacks);
                        crate::restorex::write(&h, &s).map(|_| Some(s))
                    }
                });
                let entries = entry_files(&crate::home::Home::bare(root.clone()));
                one.push(Kept::Tail { root, mark, entries });
            }
        }
        if !one.is_empty() && !crate::task::land_part(Done::Kept(one.clone())) {
            out.extend(one);
        }
    }
    out
}

pub fn handed_on(report: &galeed::json::Value, broken: bool, to: Option<&str>) -> Option<usize> {
    use galeed::tokens::Key as T;
    let to = to?;
    let items = crate::auditx::items(report);
    let n = |k: T| items.iter().find(|i| i.key == k.as_str()).and_then(|i| i.count).unwrap_or(0);
    if broken || n(T::Findings) + n(T::Malformed) + n(T::Void) + n(T::Unproven) > 0 {
        return None;
    }
    let missing = crate::auditx::rows_of(report, T::Missing);
    let by_successor = |row: &galeed::json::Value| match row.member(T::Anchors.as_str()) {
        Some(galeed::json::Value::Arr(a)) => !a.is_empty() && a.iter().all(|x| x.member(T::Sender.as_str()).and_then(galeed::json::Value::as_str).is_some_and(|s| s.eq_ignore_ascii_case(to))),
        _ => false,
    };
    (!missing.is_empty() && missing.iter().all(by_successor)).then_some(missing.len())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Normal,
    HandedOn(usize),
    Abnormal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetUp {
    Create,
    Fetch,
}

#[derive(Clone, Copy, Debug)]
pub struct Base {
    pub r#gen: u64,
    pub entries: Option<usize>,
    pub queue: Option<Option<[u8; 32]>>,
    pub pens: Option<[u8; 32]>,
    pub rooted: bool,
}

#[derive(Clone, Debug)]
pub struct Looked {
    pub root: std::path::PathBuf,
    pub base: Base,
    pub now: crate::task::Seen,
    pub pens: Option<[u8; 32]>,
    pub handed: Option<(Option<String>, Vec<Fault>)>,
    pub files: Option<Files>,
    pub queue: Option<Result<crate::queue::Queue, Fault>>,
    pub queue_at: u64,
    pub settings_at: u64,
}

#[derive(Clone, Debug)]
pub struct Files {
    pub rooted: bool,
    pub queue: Result<crate::queue::Queue, Fault>,
    pub settings: Result<Settings, Fault>,
    pub mark: Result<(Option<crate::restorex::State>, bool), Fault>,
}

impl Looked {
    pub fn still(&self) -> bool {
        self.handed.is_none() && self.files.is_none() && self.queue.is_none()
    }
}

pub fn look(root: &std::path::Path, base: Base) -> Looked {
    let (queue_at, settings_at) = (crate::reads::ticket(crate::reads::Copies::Queue), crate::reads::ticket(crate::reads::Copies::Settings));
    let home = crate::home::Home::bare(root.to_path_buf());
    let now = crate::task::Seen::of(root);
    let pens = pens_mark();
    let handed = (pens != base.pens).then(|| {
        let mut troubles = Vec::new();
        let h = handed_off(&home, &mut troubles);
        (h, troubles)
    });
    let files = match base.entries {
        Some(seen) if seen != now.entries => Some(Files {
            rooted: now.entries > 0 && (base.rooted || crate::ledgerx::rooted(&home)),
            queue: crate::queue::Queue::read(&home),
            settings: Settings::read(&home),
            mark: crate::restorex::standing(&home).and_then(|s| Ok((s, crate::restorex::read(&home)?.is_some()))),
        }),
        _ => None,
    };
    let queue = (files.is_none() && base.entries.is_some() && base.queue.is_some_and(|was| was != now.queue)).then(|| crate::queue::Queue::read(&home));
    Looked { root: root.to_path_buf(), base, now, pens, handed, files, queue, queue_at, settings_at }
}

fn pens_mark() -> Option<[u8; 32]> {
    crate::reads::touch();
    let machine = crate::home::machine_dir().ok()?;
    std::fs::read(machine.join(galeed_seal::pens::FILE)).ok().map(|b| galeed::cryptox::sha256(&b))
}

fn handed_off(home: &crate::home::Home, troubles: &mut Vec<Fault>) -> Option<String> {
    let machine = crate::home::machine_dir().ok()?;
    if !machine.join(galeed_seal::pens::FILE).exists() {
        return None;
    }
    let root = crate::ledgerx::root_of(home).ok()?;
    let root: [u8; 32] = galeed::hexform::decode(&root).and_then(|b| <[u8; 32]>::try_from(b.as_slice()).ok())?;
    match galeed_seal::pens::may_write(&machine, &root) {
        Ok(()) => None,
        Err(t) if t.code == galeed_seal::Code::HandedOff => Some(t.tail),
        Err(t) => {
            troubles.push(t.into());
            None
        }
    }
}

fn queue_mark(home: &crate::home::Home) -> Option<[u8; 32]> {
    std::fs::read(home.dir(crate::home::Slot::Settings).join(crate::queue::FILE)).ok().map(|b| galeed::cryptox::sha256(&b))
}

fn entry_files(home: &crate::home::Home) -> usize {
    let dir = home.dir(crate::home::Slot::Ledger);
    std::fs::read_dir(&dir)
        .map(|d| d.flatten().filter(|e| galeed_store::layout::classify(&e.file_name().to_string_lossy()) == galeed_store::Kind::Entry).count())
        .unwrap_or(0)
}
