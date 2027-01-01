use crate::actions::Refusal;
use crate::lang::Key;
use galeed_store::global::Global;
use crate::deskcore::toasts::Toast;

pub(crate) mod nav;

pub(crate) mod reads;
mod background;
pub(crate) mod outcome;
mod machine;

fn cross_shown(says: Option<&'static str>, in_flight: bool) -> Option<&'static str> {
    says.filter(|_| !in_flight)
}


pub const READ_WALLET: crate::desk_task::Read = crate::desk_task::Read::Wallet;
pub const READ_ROSTER: crate::desk_task::Read = crate::desk_task::Read::RosterHistory;

pub fn home() -> std::path::PathBuf {
    crate::platform::desk::home()
}

pub fn digits_only(p: &str) -> bool {
    !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())
}

pub type Secret = galeed_ui::secret::Secret;

pub fn secret(p: impl Into<String>) -> Secret {
    Secret::from(p.into())
}

pub fn secret_of_bytes(b: &[u8]) -> Secret {
    secret(galeed::hexform::encode(b))
}

pub fn secret_bytes(s: &Secret) -> Vec<u8> {
    galeed::hexform::decode_form(s.expose())
}

#[derive(Default)]
pub struct Pin {
    pub typed: Secret,
    pub refusals: u64,
}

impl Pin {
    pub fn clear(&mut self) {
        self.typed.clear();
    }

    pub fn refuse(&mut self) {
        self.typed.clear();
        self.refusals += 1;
    }

    pub fn full(&self) -> bool {
        self.typed.chars() == crate::keybox::PIN_LEN
    }
}

#[derive(Default)]
pub struct Words {
    pub cells: [Secret; 12],
}

impl Words {
    pub fn full(&self) -> bool {
        self.cells.iter().all(|w| !w.expose().trim().is_empty())
    }

    pub fn joined(&self) -> Secret {
        let mut out = Secret::new();
        for (i, w) in self.cells.iter().enumerate() {
            if i > 0 {
                out.push(' ');
            }
            out.push_str(w.expose().trim());
        }
        out
    }
}

pub const GREY_BROKEN_CHAIN: &str = "grey.broken-chain";
pub const GREY_BEHIND_CHAIN: &str = "grey.behind-chain";
pub const GREY_NO_KEY: &str = "grey.no-key";
pub const GREY_RETIRED: &str = "grey.key-retired";
pub const GREY_PENDING: &str = "grey.pending";
pub const GREY_HANDED: &str = "grey.handed";
pub const GREY_PEN_UNREAD: &str = "grey.pen-unread";
pub const GREY_OTHER_WINDOW: &str = "grey.other-window";
pub const GREY_NO_PEN: &str = "grey.no-pen";
pub const GREY_PEN_LOOKING: &str = "grey.pen-looking";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Writer {
    Machine(String),
    Window(String),
    Unread(String),
}

impl Writer {
    pub fn key(&self) -> &'static str {
        match self {
            Writer::Machine(_) => "banner.pen-elsewhere",
            Writer::Window(_) => "banner.pen-other-window",
            Writer::Unread(_) => "banner.mark-unread",
        }
    }

    pub fn sentence(&self) -> String {
        use crate::lang::{fill1, t, Key};
        match self {
            Writer::Machine(m) if m == crate::pen::RESTORED_ELSEWHERE => fill1(Key::BannerPenRestored, t(Key::SetTakeWriter)),
            Writer::Machine(_) => t(Key::BannerPenElsewhere).to_string(),
            Writer::Window(_) => t(Key::BannerPenOtherWindow).to_string(),
            Writer::Unread(_) => t(Key::SetMarkUnread).to_string(),
        }
    }
    pub fn detail(&self) -> String {
        match self {
            Writer::Machine(m) if m == crate::pen::RESTORED_ELSEWHERE => String::new(),
            Writer::Machine(m) => m.clone(),
            Writer::Window(holder) => holder.clone(),
            Writer::Unread(why) => why.clone(),
        }
    }
}

pub const SEATS: [&str; 3] = galeed::literals::SEATS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    Page(Page),
    Place(crate::nav::Place),
    Seat(&'static str),
    Role(crate::roles::Role),
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeaveAnswer {
    Save,
    Discard,
    Cancel,
}

pub const R_CONTEXT_MOVED: &str = "context-moved";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GateSaid(pub Refusal);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WalletRun {
    #[default]
    Idle,
    Running,
    Ended,
    Clearing,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Batch {
    pub key: Option<crate::work::KeyId>,
    pub own: bool,
    pub failed: bool,
    pub unsent: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    First(First),
    Passcode,
    Recover,
    NewPasscode,
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum First {
    Choose,
    Words,
    Import,
    Restore,
    Backup,
    Check,
    SetPasscode,
    Seat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Go {
    SetUp,
    Page(Page),
    Place(crate::nav::Place),
    Settings(crate::nav::Section),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Wizard,
    Settings,
    Cases,
    Verdicts,
    Ledger,
    Studio,
    Guild,
    Tools,
    Wallet,
    Alerts,
    Review,
    Stats,
    Tasks,
    Pass,
    Report,
    Subs,
    Book,
}

#[derive(Default)]
pub struct ConsentSheet {
    pub identity: String,
    pub pin: crate::secret::Secret,
    pub out: Option<String>,
    pub shake: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Modal {
    RotateKey,
    RetrieveClash { from: String, clashes: Vec<crate::exit::Clash> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reset {
    Warn,
    Words,
    Check,
    Passcode,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Then {
    Export(String),
    ShowWords(String),
    Delete(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerdictAt {
    Tables,
    Submission,
    Verdict,
}

#[derive(Default)]
pub struct LedgerDerived {
    pub versions: Option<Vec<crate::amanah::Version>>,
    pub mine: Option<Vec<crate::amanah::Version>>,
    pub subs: Option<Vec<crate::watch::Item>>,
    pub left: Option<Vec<(String, Vec<crate::watch::Item>)>>,
    pub venue_rows: Option<Vec<crate::watch::VenueRow>>,
    pub in_force_quotes: Option<Option<usize>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignAsked {
    Document,
    Binding,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SplitAsk {
    pub at: &'static str,
    pub frame: u64,
    pub asked: Vec<u64>,
}

pub const OFFER_BLOCKS: u64 = 256;

pub struct Shell {
    pub data: std::path::PathBuf,
    pub gate: Gate,
    pub seat: &'static str,
    pub page: Page,
    pub page_scrolled: f32,
    pub go_wanted: Option<Go>,
    pub settings_token: Option<String>,
    pub settings_aside: Option<String>,
    pub reading_old: bool,
    pub family_code: u64,
    pub owed_code: u64,
    pub rereads: u64,
    pub landings: u64,
    pub ledger_asks: crate::reads::Gen<()>,
    pub verifier_asks: crate::reads::Gen<()>,
    pub roster_asks: crate::reads::Gen<()>,
    pub carried: Option<std::sync::Arc<crate::work::Reread>>,
    pub nav: crate::desk_nav::Nav,
    pub pen_elsewhere: Option<Writer>,
    pub modal: Option<Modal>,
    pub pin: Pin,
    pub pin_first: Option<Secret>,
    pub pin_current: Option<Secret>,
    pub words: Words,
    pub fresh: Option<Secret>,
    pub path: String,
    pub pass_file: Secret,
    pub pass_file2: Secret,
    pub recover_secret: Option<Secret>,
    pub recover_by_file: bool,
    pub words_only: bool,
    pub locked_out: bool,
    pub trying: Option<Secret>,
    pub revealed: bool,
    pub gas: Option<(String, Result<u128, String>)>,
    pub check_at: [usize; 3],
    pub check_typed: [Secret; 3],
    pub net_endpoint: String,
    pub net_start: String,
    pub adopt_path: String,
    pub archive_path: String,
    pub archive_sheet: Option<usize>,
    pub archive_found: Option<(String, Vec<crate::archive::Bundle>)>,
    pub payout_typed: String,
    pub pen_path: String,
    pub pen_mode: crate::lock::Mode,
    pub pen_seen: bool,
    pub pen_holder: String,
    pub pen_trouble: Option<String>,
    pub pen_mark: Option<String>,
    pub lock_probed: Option<(std::time::Instant, Option<std::path::PathBuf>)>,
    pub pen_root: Option<std::path::PathBuf>,
    pub pen_me: Option<String>,
    pub probe_now: std::cell::Cell<bool>,
    pub exit_held: Option<(String, galeed_cli::exit::State)>,
    pub pen_handed: bool,
    pub pen_unread: Option<String>,
    pub take_over_asked: bool,
    pub rekeying: bool,
    pub noted_key: Option<String>,
    pub noted_backup: Option<String>,
    pub table_unread: bool,
    pub seated: Option<[bool; 3]>,
    pub machine: String,
    pub restored: Option<crate::archive::Restored>,
    pub unfetched: bool,
    pub lacking: Option<usize>,
    pub home_rooted: bool,
    pub retrieved: Option<(usize, usize, Option<String>)>,
    pub swapped: bool,
    pub vault: Option<KeyTable>,
    pub seat_key: Option<String>,
    pub digits_only: Option<bool>,
    pub stuck: Vec<(u64, String)>,
    pub stuck_offer: Option<(String, galeed::json::Value)>,
    pub global: Option<Global>,
    pub auto_anchor: bool,
    pub publishing: bool,
    pub pinned: bool,
    pub door_runs: crate::desk_door::Runs,
    pub held: Vec<(std::path::PathBuf, String)>,
    pub held_read: bool,
    pub line_over: Option<crate::publish::Wire>,
    pub door_job: Option<u64>,
    pub door_done: Vec<(u64, galeed::json::Value)>,
    pub refusal: Option<Refusal>,
    pub gate_said: Option<GateSaid>,
    pub refusal_seq: u64,
    pub unsaid: Vec<Refusal>,
    pub unsaid_auto: Vec<(Option<crate::desk_task::Read>, Refusal)>,
    pub net_failed: Vec<(Option<crate::desk_task::Read>, Refusal)>,
    pub net_shown: Option<String>,
    pub landing_auto: bool,
    pub landing_read: Option<crate::desk_task::Read>,
    pub chain_by_person: bool,
    pub chain_status_said: Option<String>,
    pub rereads_due: Vec<(crate::state::outcome::Reread, u64)>,
    pub faults_said: Vec<String>,
    pub state_lines: Vec<String>,
    pub refusal_states: Vec<String>,
    pub refusal_audit: u64,
    pub synced: u64,
    pub read_keys: Vec<(crate::desk_task::Read, crate::work::KeyId)>,
    pub landed_keys: Vec<(crate::work::KeyId, bool, f64)>,
    pub read_landed: Vec<(crate::work::KeyId, bool)>,
    pub read_outcome: Option<bool>,
    pub stamp_queue: Vec<crate::seat_desk::Stampable>,
    pub batch: Batch,
    pub toast: Toast,
    pub fonts: galeed_ui::fonts::Found,
    pub fonts_missing: Vec<galeed_ui::fonts::Role>,
    pub worker: crate::work::Worker,
    pub reader: crate::work::Reader,
    pub deferred: Vec<String>,
    pub bg: crate::background::Background,
    pub notify_program: crate::platform::desk::Notifier,
    pub backup_from: Option<(String, Secret, galeed_cli::vault_own::Entry)>,
    pub backup_pw: Secret,
    pub retrieve_pw: Secret,
    pub rotate_to: String,
    pub rotate_face: usize,
    pub rotate_request: Option<Vec<u8>>,
    pub rotate_declare_only: bool,
    pub rotate_cert_pick: bool,
    pub rotate_steps: Option<crate::work::Steps>,
    pub rotate_failed: Option<(u8, String)>,
    pub rotate_cost_at: Option<(std::time::Instant, usize)>,
    pub rotate_cost: Option<((String, crate::keycost::Taker), Option<Result<Vec<crate::keycost::OnChain>, String>>)>,
    pub accede_holder: String,
    pub carry_ready: Option<galeed_seal::ground::Chain>,
    pub custom_chain: Option<crate::deploy::Custom>,
    pub carry: Option<crate::align::Carry>,
    pub aligned: Option<crate::align::Shown>,
    pub owed: std::cell::RefCell<Option<crate::owed::Held>>,
    pub bridge: Option<crate::bridge::Shown>,
    pub bridge_sheet: Option<crate::bridge::Sheet>,
    pub eth_sheet: Option<crate::ethsend::Sheet>,
    pub book_q: String,
    pub book_form: Option<crate::addrbook::Form>,
    pub book_bad: Option<(String, String, String)>,
    pub book_party: Option<(String, String)>,
    pub settings_moved: bool,
    pub choosing_custom: bool,
    pub start_unfound: Option<(Vec<String>, String)>,
    pub sweeps: Vec<crate::moves::Due>,
    pub sweep_to: Vec<((u64, String), String)>,
    pub sweep_asked: Option<(crate::moves::Due, String, bool)>,
    pub sign_asked: Option<SignAsked>,
    pub rows_said: Option<crate::lang::Lang>,
    pub sign_figures: Option<Result<crate::publish::SignFigures, String>>,
    pub sweep_figures: Option<Result<crate::moves::SweepFigures, String>>,
    pub handover_asked: bool,
    pub marks_seen: u64,
    pub rotate_reason: usize,
    pub rotate_statement: String,
    pub backup_pw2: Secret,
    pub backup_dir: String,
    pub backup_file: String,
    pub restore_confirming: bool,
    pub recover_by_backup: bool,
    pub export_dir: String,

    pub ledger: Option<crate::ledger::Read>,
    pub ledger_derived: std::cell::RefCell<LedgerDerived>,
    pub note_md: String,

    pub draft: Option<crate::amanah::Draft>,
    pub draft_kept: Option<crate::amanah::Draft>,
    pub draft_disk_moved: bool,
    pub draft_unread: Option<crate::amanah::Unread>,
    pub roster_kept: Option<crate::roster::Draft>,
    pub leave_ask: Option<Leave>,
    pub close_now: bool,
    pub seat_picked: bool,
    pub seat_choice: Option<crate::roles::Role>,
    pub opened_seats: [bool; 3],
    pub role_now: Option<crate::roles::Role>,
    pub studio_tab: usize,
    pub cov_tab: usize,

    pub card: crate::amanah::Card,
    pub wire: crate::endpoints::Typed,
    pub wire_filled: crate::endpoints::Typed,
    pub registry_says: Option<Result<galeed::json::Value, (String, galeed::json::Value)>>,
    pub pipeline: crate::amanah::Pipeline,
    pub anchors: Vec<galeed::json::Value>,
    pub doc_bytes: Vec<u8>,
    pub doc_stale: Vec<&'static str>,
    pub name_cards: Vec<(String, Result<crate::namecard::Reading, String>)>,
    pub cross: crate::amanah::Cross,
    pub doc_kept_seen: u64,
    pub scroll: crate::deskcore::sheets::ScrollState,
    pub moments: crate::blocktime::Known,
    pub bare_asked: Vec<String>,
    pub templates: Vec<crate::amanah::Clause>,
    pub template_cat: String,
    pub template_title: String,
    pub template_into: Option<String>,

    pub chain_says: Option<String>,
    pub chain_now: crate::chaintime::ChainNow,
    pub block_interval: Option<galeed_chain::chaintime::Interval>,
    pub offer_spans: Vec<(u64, u64)>,
    pub chain_times: Vec<(u64, crate::chaintime::ChainNow, Option<galeed_chain::chaintime::Interval>)>,
    pub chains_unread: Vec<(u64, String, String)>,
    pub wallet_gas: Vec<(u64, String, Result<u128, String>)>,
    pub reader_chains: Option<galeed_cli::v4::ReaderChains>,
    pub consent: Option<ConsentSheet>,
    pub quote_types: Vec<((u64, String), Result<String, String>)>,
    pub chain_words: Vec<(u64, String)>,
    pub cases_read: bool,
    pub cases_unqueried: usize,
    pub seats_unread: Vec<(crate::watch::Item, String, String)>,
    pub cases_unqueried_off: usize,
    pub enter_asked: Option<crate::roles::Role>,
    pub identity_asked: Option<(String, crate::roles::Role)>,
    pub current_refused: Option<String>,
    pub register_stamps: Vec<(crate::register::Watch, Option<crate::reads::Stamp>)>,
    pub watch_landed: Option<Box<crate::desk_watch::Watched>>,
    pub vault_open: Option<bool>,
    pub register_looked: Option<std::time::Instant>,
    pub register_wrote_seen: u64,
    pub papers_stamps: Option<(std::path::PathBuf, Vec<(crate::desk_reads::Watch, Option<crate::reads::Stamp>)>)>,
    pub close_waiting: bool,
    pub verifier: crate::verifier_books::Desk,
    coins: std::cell::RefCell<Vec<crate::tokens::Coins>>,
    pub tokens_chain: Option<u64>,
    pub tokens_unread: Option<String>,
    pub net_check: Option<(Vec<(u64, Vec<String>)>, bool)>,
    pub sub_release: Option<String>,
    pub restore_from: Option<String>,
    pub chain_id: u64,
    pub home_chain: Option<u64>,
    pub watch_rows: Vec<crate::watch::Row>,
    pub seats: Vec<crate::watch::Seat>,
    pub resolved: Vec<crate::resolve::Resolved>,
    pub verdict_at: VerdictAt,
    pub verdict_tab: usize,
    pub submissions: Vec<crate::verdict::Committed>,
    pub submissions_whole: Option<bool>,
    pub committed: Vec<crate::verdict::CaseCommitted>,
    pub submission_at: Option<usize>,
    pub verdict_md: String,
    pub verdict_rung: u64,
    pub verdict_pick: crate::verdict::Pick,
    pub verdict_for: String,
    pub context_gen: u64,
    locked_gen: u64,
    pub path_gen: u64,
    pub frame_gone: bool,
    pub frame_seen: Option<crate::desk_nav::Frame>,
    pub verdict_drafts: std::collections::BTreeMap<String, (String, u64)>,
    pub reader_open: Option<(String, String, Result<crate::governing::Opened, String>)>,
    pub reader_saved: Option<(String, String, std::path::PathBuf)>,
    pub terms_asked: Vec<crate::governing::Asked>,
    pub terms_checked: Option<crate::governing::Checked>,
    pub pack_for: String,
    pub pack_sealed: Option<Option<std::path::PathBuf>>,
    pub pack: crate::deskcore::picked::Picked<(&'static str, Vec<crate::dossier::FileCheck>)>,
    pub kits_owed: Option<(u64, Vec<crate::onchain::KitOwed>)>,
    pub sealed_path: String,
    pub sealed_rows: Option<(String, Vec<(String, Option<String>)>)>,
    pub resign: crate::seat_desk::Resignation,
    pub status: crate::seat_desk::Status,
    pub stamp_asked: Option<(String, u64)>,
    pub venue_code: Option<(String, Result<Option<String>, String>)>,
    pub venue_edit: Option<crate::deskcore::studio::VenueEdit>,
    pub venue_new: crate::deskcore::studio::VenueNew,
    pub venue_on: Option<crate::deskcore::studio::VenueOn>,
    pub need: Option<crate::deskcore::studio::Need>,
    pub token_seen: Option<crate::deskcore::settings::TokenSeen>,
    pub token_decimals_open: bool,
    pub wallet_chain_at: ReadAt,
    pub gas_at: ReadAt,
    pub guilds_at: ReadAt,
    pub stuck_asked: Option<String>,
    pub cases_filter: usize,
    pub cases_search: String,
    pub case_confirm: Option<&'static str>,
    pub case_label: Option<(String, String)>,
    pub stamp_before: String,
    pub stamp_read: Option<(String, String)>,
    pub exited: Vec<String>,
    pub exit_note: String,
    pub tools_at: usize,
    pub refused_rule: Option<crate::verdict::Refused>,
    pub accepting: Option<(String, u64)>,
    pub accept_sent: Vec<(String, u64, String)>,
    pub accept_tried: Vec<(String, u64)>,
    pub accept_unsent: Vec<(String, u64, Refusal)>,
    pub accept_auto: bool,
    pub unsaid_accept: Vec<(String, u64, Refusal)>,
    pub seat_items: Vec<crate::watch::Item>,
    pub amount_cap: Vec<Option<String>>,
    pub case_rows: Vec<(String, String, String)>,
    pub seats_kept: Vec<String>,
    pub pick: crate::verdict::Pick,
    pub case_parties: Vec<String>,
    pub dispatch_steps: crate::dispatching::Steps,
    pub dispatch_draft: crate::dispatching::Draft,
    pub dispatch_pointer: Option<(String, Result<Vec<String>, String>)>,
    pub dispatch_hand_pointer: String,
    pub dispatch_serving: Option<(String, String, String)>,
    pub deadline_at: String,
    pub dispatch_table: Option<Vec<crate::protocols::TableRow>>,
    pub note_hash: String,
    pub dispatch_in_flight: Option<((String, String), String)>,
    pub dispatch_kept: Vec<((String, String), crate::dispatching::Draft, String)>,

    pub zikaron_dir: Option<String>,
    pub desk: crate::deskcore::desk::Desk,
    pub slot: Vec<crate::deskcore::Act>,
    pub slot_shown: Vec<crate::deskcore::Act>,
    pub slot_hit: Option<(u8, usize)>,
    pub token_label: String,
    pub token_remove: bool,
    pub token_address: String,
    pub token_sheet: bool,
    pub token_needs_decimals: Option<String>,
    pub token_decimals: String,
    pub tokens_filled_at: u64,
    pub archive_confirm: bool,

    pub guild_pointer: String,
    pub guild_read: Option<(String, galeed_cli::v4::GuildRead)>,
    pub guild_join_doc: Option<Vec<u64>>,
    pub guilds_now: Vec<(String, Result<(galeed_cli::v4::GuildRead, galeed_roster::Logs), String>)>,
    pub guild_follow_ask: Option<String>,
    pub copy_behind: Option<String>,
    pub kits_tried: Option<(u64, Vec<String>)>,
    pub guild_says: Option<String>,
    pub guild_miss: Option<(String, crate::publish::GuildMiss)>,
    pub guild_leaving: Option<String>,
    pub guild_leave_note: String,
    pub guild_at: Option<String>,
    pub guild_tab: usize,
    pub guild_root_tab: usize,
    pub guild_join: Option<usize>,
    pub roster: crate::roster::Desk,
    pub receipts: Vec<(crate::work::SignedKind, crate::roster::Sent)>,
    pub admission: crate::admission::Case,
    pub duty: Vec<crate::duty::Row>,
    pub engaged: crate::engaged::Kept,
    pub duty_extra: crate::duty::Extra,
    pub key_delegated: Option<(String, String)>,
    pub family_faults_read: usize,
    pub delegation_ask: bool,
    pub door: crate::deskcore::doorcheck::Form,
    pub tenure: crate::tenure::Desk,
    pub panel: crate::panel::Desk,
    pub company: crate::company::Desk,
    pub admission_tab: usize,
    pub quality: crate::quality::Desk,
    pub figures: crate::gstats::Desk,
    pub draws: Option<crate::panel::Draws>,
    pub gcases: crate::gcases::Desk,
    pub silence: crate::silence::Desk,
    pub seatreport: crate::seatreport::Desk,
    pub complaints: crate::complaints::Desk,

    pub precedent: Option<crate::precedent::Index>,
    pub precedent_words: String,
    pub precedent_kind: usize,
    pub ledger_tab: usize,
    pub ledger_kind: Option<String>,
    pub ledger_search: String,
    pub wallet_tab: usize,
    pub ghome_sheet: bool,
    pub studio_multi: std::collections::BTreeSet<String>,
    pub fees_before: Option<(String, Vec<crate::amanah::Quote>)>,
    pub precedent_venue: String,

    pub outcomes: Vec<(String, Result<crate::outcome::Read, crate::outcome::Miss>)>,
    pub venue_data: Vec<crate::venue_data::Kept>,
    pub wallet_rows: Vec<crate::wallet::Row>,
    pub wallet_unwritten: Option<String>,
    pub wallet_sent: Vec<String>,
    pub wallet_run: WalletRun,
    pub wallet_settled: Option<(String, galeed::json::Value)>,
    pub split_standards: Vec<(u64, crate::publish::payout::Standard)>,
    pub split_ask: SplitAsk,
    pub wallet_splits: Vec<crate::publish::settling::SplitRow>,
    pub wallet_splits_unread: Vec<(u64, String)>,
    pub wallet_off: Vec<(u64, String)>,
    pub wallet_goes: Option<Vec<(String, Result<crate::publish::settling::Steps, String>)>>,
    pub wallet_settling: Option<Result<crate::publish::settling::Ahead, String>>,
    pub wallet_queue: Vec<(String, bool)>,
    pub wallet_prefs: crate::wallet::Prefs,
    pub wallet_reg: crate::wallet::Session,
    pub wallet_says: Option<&'static str>,
    pub wallet_landed: bool,
    pub wallet_pushed: Vec<String>,
    pub payout_edit: galeed_ui::fields::SavedEdit,
    pub remind_edit: galeed_ui::fields::SavedEdit,
    pub router_edit: galeed_ui::fields::SavedEdit,
    pub drawer_edit: galeed_ui::fields::SavedEdit,
    pub decimals_edit: galeed_ui::fields::SavedEdit,
    pub edits_owner: Option<(Option<std::path::PathBuf>, Option<String>, String)>,

    pub audit: crate::audit::Clock,
    pub bind_pick: Option<Result<galeed_evidence::Pick, String>>,
    pub bind_held: Option<Vec<String>>,
    pub bind_at: Option<(u64, u64, u64)>,
    pub declared: Option<(String, Result<crate::moves::Standing, String>, std::time::Instant)>,
    pub declaring: Option<(String, crate::desk_task::Joined<Result<crate::moves::Standing, String>>)>,
    pub taken_up: Option<String>,
    pub decimals_asked: Vec<((u64, String), galeed_cli::units::Asked)>,
    pub key_moved: bool,
    pub awaits: Option<(String, String)>,
    pub bind_counted: Option<std::collections::BTreeSet<String>>,

    pub notified: Option<crate::notify::Book>,
    pub post_said: Option<String>,
    pub post_gen: u64,
    pub post: crate::casepost::Desk,
    pub notify_status: String,
    pub send_failed: Vec<String>,
    pub book_unread: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyTable {
    pub identities: Vec<galeed_cli::vault_own::Ident>,
}

impl KeyTable {
    pub fn read() -> Option<KeyTable> {
        if galeed_cli::vault_own::port().is_open() {
            if let Err(f) = crate::desk_port::take_untaken() {
                galeed_cli::out::tell(&format!("{}: {}", galeed_cli::names::BINARY, f.said()));
            }
        }
        galeed_cli::vault_own::port().identities().ok().map(|identities| KeyTable { identities })
    }

    pub fn of_seat(&self, seat: &str) -> Vec<&galeed_cli::vault_own::Ident> {
        self.identities.iter().filter(|i| i.seat == seat).collect()
    }

    pub fn primary(&self) -> Option<&galeed_cli::vault_own::Ident> {
        self.identities.iter().find(|i| i.primary)
    }

    pub fn find(&self, address: &str) -> Option<&galeed_cli::vault_own::Ident> {
        self.identities.iter().find(|i| i.address.eq_ignore_ascii_case(address) || i.current.eq_ignore_ascii_case(address))
    }

    pub fn retired(&self, key: &str) -> bool {
        self.identities.iter().any(|i| i.retired_of(key))
    }

    pub fn signs_for(&self, seat: &str) -> bool {
        self.of_seat(seat).iter().any(|i| !i.current_retired)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadAt {
    pub now: crate::chaintime::ChainNow,
    pub chains: Vec<u64>,
}

impl ReadAt {
    pub fn stale(&self, now: &ReadAt) -> bool {
        self.now < now.now || self.chains != now.chains
    }
}

impl Shell {
    pub fn new(data: std::path::PathBuf) -> Shell {
        #[cfg(test)]
        crate::desk_port::bench::place();
        let home = data.clone();
        let machine = crate::pen::this_machine(&data).unwrap_or_default();
        let gate = Gate::Open;
        let locked_out = galeed_cli::vault_own::port().head().is_ok_and(|h| h.locked);
        let notify_program = crate::platform::desk::notifier(&data);
        Shell {
            data,
            gate,
            seat: SEATS[0],
            page: Page::Home,
            nav: crate::desk_nav::Nav::default(),
            pen_elsewhere: None,
            modal: None,
            pin: Pin::default(),
            pin_first: None,
            pin_current: None,
            words: Words::default(),
            fresh: None,
            path: String::new(),
            pass_file: Secret::new(),
            pass_file2: Secret::new(),
            recover_secret: None,
            recover_by_file: false,
            words_only: false,
            locked_out,
            trying: None,
            revealed: false,
            gas: None,
            check_at: [0, 1, 2],
            check_typed: Default::default(),
            net_endpoint: String::new(),
            net_start: String::new(),
            adopt_path: String::new(),
            archive_path: String::new(),
            archive_sheet: None,
            archive_found: None,
            payout_typed: String::new(),
            pen_path: String::new(),
            pen_mode: crate::lock::Mode::Reader,
            pen_seen: false,
            pen_holder: String::new(),
            pen_trouble: None,
            pen_mark: None,
            lock_probed: None,
            pen_root: None,
            pen_me: None,
            probe_now: std::cell::Cell::new(false),
            exit_held: None,
            pen_handed: false,
            pen_unread: None,
            take_over_asked: false,
            page_scrolled: 0.0,
            go_wanted: None,
            settings_token: None,
            settings_aside: None,
            reading_old: false,
            family_code: 0,
            owed_code: 0,
            rereads: 0,
            landings: 0,
            ledger_asks: Default::default(),
            verifier_asks: Default::default(),
            roster_asks: Default::default(),
            carried: None,
            rekeying: false,
            noted_key: None,
            noted_backup: None,
            table_unread: false,
            seated: None,
            machine,
            restored: None,
            unfetched: false,
            lacking: None,
            home_rooted: false,
            retrieved: None,
            swapped: false,
            vault: None,
            seat_key: None,
            digits_only: None,
            stuck: Vec::new(),
            stuck_offer: None,
            global: None,
            auto_anchor: false,
            publishing: false,
            pinned: false,
            door_runs: Default::default(),
            held: Vec::new(),
            held_read: false,
            door_job: None,
            line_over: None,
            door_done: Vec::new(),
            refusal: None,
            gate_said: None,
            refusal_seq: 0,
            unsaid: Vec::new(),
            unsaid_auto: Vec::new(),
            net_failed: Vec::new(),
            net_shown: None,
            landing_read: None,
            landing_auto: false,
            chain_by_person: false,
            chain_status_said: None,
            rereads_due: Vec::new(),
            faults_said: Vec::new(),
            state_lines: Vec::new(),
            refusal_states: Vec::new(),
            refusal_audit: 0,
            synced: 0,
            read_keys: Vec::new(),
            landed_keys: Vec::new(),
            read_landed: Vec::new(),
            read_outcome: None,
            stamp_queue: Vec::new(),
            batch: Batch::default(),
            toast: Toast::default(),
            fonts: galeed_ui::fonts::Found::none(),
            fonts_missing: galeed_ui::fonts::Role::ALL.to_vec(),
            worker: crate::work::Worker::for_home(home.clone()),
            reader: crate::work::Reader::for_home(home),
            deferred: Vec::new(),
            bg: crate::background::Background::default(),
            notify_program,
            post_said: None,
            post_gen: 0,
            post: crate::casepost::Desk::default(),
            export_dir: String::new(),
            backup_from: None,
            backup_pw: Secret::new(),
            retrieve_pw: Secret::new(),
            rotate_to: String::new(),
            rotate_face: 0,
            rotate_request: None,
            rotate_declare_only: false,
            rotate_cert_pick: false,
            rotate_steps: None,
            rotate_failed: None,
            rotate_cost_at: None,
            rotate_cost: None,
            accede_holder: String::new(),
            carry_ready: None,
            custom_chain: None,
            carry: None,
            settings_moved: false,
            aligned: None,
            owed: std::cell::RefCell::new(None),
            bridge: None,
            bridge_sheet: None,
            eth_sheet: None,
            book_q: String::new(),
            book_form: None,
            book_bad: None,
            book_party: None,
            choosing_custom: false,
            start_unfound: None,
            sweeps: Vec::new(),
            sweep_to: Vec::new(),
            sweep_asked: None,
            sign_asked: None,
            rows_said: None,
            sign_figures: None,
            sweep_figures: None,
            handover_asked: false,
            marks_seen: 0,
            rotate_reason: 0,
            rotate_statement: String::new(),
            backup_pw2: Secret::new(),
            backup_dir: String::new(),
            backup_file: String::new(),
            restore_confirming: false,
            recover_by_backup: false,
            ledger: None,
            ledger_derived: Default::default(),
            note_md: String::new(),
            draft: None,
            draft_kept: None,
            draft_disk_moved: false,
            draft_unread: None,
            roster_kept: None,
            leave_ask: None,
            close_now: false,
            seat_picked: false,
            seat_choice: None,
            opened_seats: [false; 3],
            role_now: None,
            studio_tab: 0,
            cov_tab: 0,
            card: crate::amanah::Card::default(),
            wire: crate::endpoints::Typed::default(),
            wire_filled: crate::endpoints::Typed::default(),
            registry_says: None,
            pipeline: crate::amanah::Pipeline::default(),
            anchors: Vec::new(),
            doc_bytes: Vec::new(),
            doc_stale: Vec::new(),
            name_cards: Vec::new(),
            cross: crate::amanah::Cross::default(),
            doc_kept_seen: 0,
            scroll: crate::deskcore::sheets::ScrollState::default(),
            moments: crate::blocktime::Known::default(),
            bare_asked: Vec::new(),
            templates: Vec::new(),
            template_cat: String::new(),
            template_title: String::new(),
            template_into: None,
            chain_says: None,
            chain_now: crate::chaintime::ChainNow::default(),
            block_interval: None,
            offer_spans: Vec::new(),
            chain_times: Vec::new(),
            chains_unread: Vec::new(),
            wallet_gas: Vec::new(),
            reader_chains: None,
            consent: None,
            quote_types: Vec::new(),
            chain_words: Vec::new(),
            cases_read: false,
            cases_unqueried: 0,
            seats_unread: Vec::new(),
            cases_unqueried_off: 0,
            enter_asked: None,
            identity_asked: None,
            current_refused: None,
            register_stamps: Vec::new(),
            watch_landed: None,
            vault_open: None,
            register_looked: None,
            register_wrote_seen: 0,
            papers_stamps: None,
            close_waiting: false,
            verifier: crate::verifier_books::Desk::default(),
            coins: Default::default(),
            tokens_chain: None,
            tokens_unread: None,
            net_check: None,
            sub_release: None,
            restore_from: None,
            chain_id: 0,
            home_chain: None,
            watch_rows: Vec::new(),
            seats: Vec::new(),
            resolved: Vec::new(),
            verdict_at: VerdictAt::Tables,
            verdict_tab: 0,
            submissions: Vec::new(),
            submissions_whole: None,
            committed: Vec::new(),
            submission_at: None,
            verdict_md: String::new(),
            verdict_rung: 0,
            verdict_pick: crate::verdict::Pick::default(),
            verdict_for: String::new(),
            context_gen: 0,
            locked_gen: 0,
            path_gen: 0,
            frame_gone: false,
            frame_seen: None,
            verdict_drafts: std::collections::BTreeMap::new(),
            reader_open: None,
            reader_saved: None,
            terms_asked: Vec::new(),
            terms_checked: None,
            pack_for: String::new(),
            pack: crate::deskcore::picked::Picked::default(),
            pack_sealed: None,
            kits_owed: None,
            sealed_path: String::new(),
            sealed_rows: None,
            refused_rule: None,
            resign: crate::seat_desk::Resignation::default(),
            status: crate::seat_desk::Status::default(),
            stamp_asked: None,
            venue_code: None,
            venue_edit: None,
            venue_new: Default::default(),
            venue_on: None,
            need: None,
            token_seen: None,
            token_decimals_open: false,
            wallet_chain_at: ReadAt::default(),
            gas_at: ReadAt::default(),
            guilds_at: ReadAt::default(),
            stuck_asked: None,
            cases_filter: 1,
            cases_search: String::new(),
            case_confirm: None,
            case_label: None,
            stamp_before: String::new(),
            stamp_read: None,
            exited: Vec::new(),
            exit_note: String::new(),
            tools_at: 0,
            accepting: None,
            accept_sent: Vec::new(),
            accept_tried: Vec::new(),
            accept_unsent: Vec::new(),
            accept_auto: false,
            unsaid_accept: Vec::new(),
            seat_items: Vec::new(),
            amount_cap: Vec::new(),
            case_rows: Vec::new(),
            seats_kept: Vec::new(),
            pick: crate::verdict::Pick::default(),
            case_parties: Vec::new(),
            dispatch_steps: crate::dispatching::Steps::default(),
            dispatch_draft: crate::dispatching::Draft::default(),
            dispatch_pointer: None,
            dispatch_hand_pointer: String::new(),
            dispatch_serving: None,
            deadline_at: String::new(),
            dispatch_table: None,
            note_hash: String::new(),
            dispatch_in_flight: None,
            dispatch_kept: Vec::new(),
            zikaron_dir: None,
            desk: Default::default(),
            slot: Vec::new(),
            slot_shown: Vec::new(),
            slot_hit: None,
            token_label: String::new(),
            token_remove: false,
            token_address: String::new(),
            token_sheet: false,
            token_needs_decimals: None,
            token_decimals: String::new(),
            tokens_filled_at: 0,
            archive_confirm: false,
            guild_pointer: String::new(),
            guild_read: None,
            guild_join_doc: None,
            guilds_now: Vec::new(),
            guild_follow_ask: None,
            copy_behind: None,
            kits_tried: None,
            guild_says: None,
            guild_miss: None,
            guild_leaving: None,
            guild_leave_note: String::new(),
            guild_at: None,
            guild_tab: 0,
            guild_root_tab: 0,
            guild_join: None,
            roster: crate::roster::Desk::default(),
            receipts: Vec::new(),
            admission: crate::admission::Case::default(),
            duty: Vec::new(),
            engaged: crate::engaged::Kept::default(),
            key_delegated: None,
            family_faults_read: 0,
            delegation_ask: false,
            duty_extra: crate::duty::Extra::default(),
            door: crate::deskcore::doorcheck::Form::default(),
            tenure: crate::tenure::Desk::default(),
            panel: crate::panel::Desk::default(),
            company: crate::company::Desk::default(),
            admission_tab: 0,
            quality: crate::quality::Desk::default(),
            figures: crate::gstats::Desk { period: 3, ..crate::gstats::Desk::default() },
            draws: None,
            gcases: crate::gcases::Desk::default(),
            silence: crate::silence::Desk::default(),
            seatreport: crate::seatreport::Desk::default(),
            complaints: crate::complaints::Desk::default(),
            precedent: None,
            precedent_words: String::new(),
            precedent_kind: 0,
            ledger_tab: 0,
            ledger_kind: None,
            ledger_search: String::new(),
            wallet_tab: 0,
            ghome_sheet: false,
            studio_multi: std::collections::BTreeSet::new(),
            fees_before: None,
            precedent_venue: String::new(),
            outcomes: Vec::new(),
            venue_data: Vec::new(),
            wallet_rows: Vec::new(),
            wallet_unwritten: None,
            wallet_sent: Vec::new(),
            wallet_run: WalletRun::Idle,
            wallet_settled: None,
            split_standards: Vec::new(),
            split_ask: SplitAsk::default(),
            wallet_splits: Vec::new(),
            wallet_splits_unread: Vec::new(),
            wallet_off: Vec::new(),
            wallet_goes: None,
            wallet_settling: None,
            wallet_queue: Vec::new(),
            wallet_prefs: crate::wallet::Prefs::default(),
            wallet_reg: Default::default(),
            wallet_says: None,
            wallet_landed: false,
            wallet_pushed: Vec::new(),
            payout_edit: Default::default(),
            remind_edit: Default::default(),
            router_edit: Default::default(),
            drawer_edit: Default::default(),
            decimals_edit: Default::default(),
            edits_owner: None,
            audit: crate::audit::Clock::default(),
            bind_pick: None,
            bind_held: None,
            bind_at: None,
            declared: None,
            declaring: None,
            taken_up: None,
            decimals_asked: Vec::new(),
            key_moved: false,
            awaits: None,
            bind_counted: None,
            notified: None,
            notify_status: String::new(),
            send_failed: Vec::new(),
            book_unread: false,
        }
    }

    pub fn pick_seat(&mut self, seat: &'static str) {
        if self.worker.busy() {
            self.fail(Refusal::Busy);
            return;
        }
        if seat != self.seat && self.unsaved() {
            self.leave_ask = Some(Leave::Seat(seat));
            return;
        }
        self.pick_seat_now(seat);
    }

    fn pick_seat_now(&mut self, seat: &'static str) {
        self.path_gen += 1;
        let ready = self.seat_ready(seat);
        self.seat = seat;
        if ready {
            self.page = Page::Home;
        } else {
            self.page = Page::Wizard;
        }
        self.nav.entered();
        self.context_gen += 1;
        self.nav.lines.clear();
        self.settings_token = None;
        self.settings_aside = None;
        self.refusal = None;
        self.ledger = None;
        self.ledger_derived = Default::default();
        self.drop_draft();
        self.status = crate::seat_desk::Status::default();
        self.pipeline = crate::amanah::Pipeline::default();
        crate::deskcore::cases::clear_chain(self);
        self.refresh();
        self.forget_duty();
        crate::desk_trace::mark(galeed::marks::Feature::H1);
    }

    pub fn payout_to(&self) -> String {
        self.stored_payout()
    }


    pub fn edits_follow(&mut self, home: Option<std::path::PathBuf>) {
        let owner = (home, self.key().map(str::to_string), self.seat.to_string());
        if self.edits_owner.as_ref() != Some(&owner) {
            for e in [&mut self.payout_edit, &mut self.remind_edit, &mut self.router_edit, &mut self.drawer_edit, &mut self.decimals_edit] {
                *e = galeed_ui::fields::SavedEdit::default();
            }
            self.edits_owner = Some(owner);
        }
    }

    pub fn stored_payout(&self) -> String {
        self.account().map(|a| crate::actions::payout_held(&self.data, &a)).unwrap_or_default()
    }

    pub fn switch_identity(&mut self, address: &str) -> Result<(), crate::actions::Refusal> {
        self.set_current(address)?;
        crate::desk_trace::mark(galeed::marks::Feature::H1);
        Ok(())
    }

    pub fn elsewhere(&self) -> Option<(String, String, crate::roles::Role)> {
        let key = self.key()?;
        let (id, label, seat) = crate::moves::seat_of_record(&self.data, key)?;
        if seat.as_str() != self.seat || crate::register::now_row_listed().ok().flatten().is_some_and(|(r, _)| r.id == id) {
            return None;
        }
        let name = if label.trim().is_empty() { crate::deskcore::rail::short(&id) } else { label };
        Some((id, name, seat))
    }

    pub fn go_to_record(&mut self, id: &str, name: &str, seat: crate::roles::Role) {
        match crate::moves::go_to_record(id, seat) {
            Ok(()) => {
                self.identity_asked = Some((id.to_string(), seat));
                self.toast.say(crate::lang::fill1(crate::lang::Key::SeatElsewhereGone, name));
            }
            Err(f) => self.fail(Refusal::of(&f)),
        }
    }

    pub fn follow_register(&mut self) {
        if let Some(now) = crate::register::read().ok().flatten().and_then(|r| r.current) {
            self.identity_asked = Some(now);
        }
    }

    pub fn set_current(&mut self, address: &str) -> Result<(), crate::actions::Refusal> {
        if self.worker.busy() {
            return Err(Refusal::Busy);
        }
        let address = address.to_ascii_lowercase();
        let role = crate::roles::Role::ALL.into_iter().find(|r| r.as_str() == self.seat).ok_or_else(|| Refusal::named("no-key".into()))?;
        let reg = crate::register::read().ok().flatten();
        let address = reg.as_ref().and_then(|reg| reg.rows.iter().find_map(|r| r.address(role).filter(|a| a.hex() == address).and(r.current(role)))).map_or(address, |a| a.hex());
        if crate::actions::seat_key(self.seat).as_deref() != Some(address.as_str()) {
            let id = reg
                .as_ref()
                .and_then(|reg| reg.rows.iter().find(|r| r.address(role).is_some_and(|a| a.hex() == address) || r.current(role).is_some_and(|a| a.hex() == address)).map(|r| r.id.clone()))
                .ok_or_else(|| Refusal::named("no-key".into()))?;
            self.identity_asked = Some((id, role));
            return Ok(());
        }
        self.work_as(&address);
        Ok(())
    }

    pub fn work_as(&mut self, address: &str) {
        let address = address.to_ascii_lowercase();
        let address = address.as_str();
        self.seat_key = Some(address.to_string());
        self.bed_and_seed(address);
        for dir in std::iter::once(self.data.clone()).chain(galeed_store::places::identity_dir(&self.data, address)) {
            match galeed_os::keep_owner_only(&dir) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => crate::local::note_trouble(crate::fault::classify(&e, &dir.display().to_string())),
                _ => {}
            }
        }
        self.card = crate::amanah::Card::read(&self.data, address);
        self.path_gen += 1;
        self.context_gen += 1;
        crate::desk_task::new_epoch(&self.data);
        self.audit.drop_running();
        self.status = crate::seat_desk::Status::default();
        self.pipeline = crate::amanah::Pipeline::default();
        self.own_dispatch_steps();
        crate::deskcore::cases::clear_chain(self);
        self.wire = crate::endpoints::Typed::default();
        self.wire_filled = crate::endpoints::Typed::default();
        self.registry_says = None;
        self.nav.lines.clear();
        self.settings_token = None;
        self.settings_aside = None;
        self.ledger = None;
        self.ledger_derived = Default::default();
        self.verifier = crate::verifier_books::Desk::default();
        self.drop_draft();
        self.verdict_md.clear();
        self.verdict_rung = 0;
        self.verdict_drafts.clear();
        self.verdict_for.clear();
        self.refresh();
        self.forget_duty();
    }

    pub fn own_dispatch_steps(&mut self) {
        let owner = (self.account().unwrap_or_default(), self.pick.key());
        if self.dispatch_steps.owner != owner {
            if self.dispatch_steps.owner != Default::default() {
                let left = (std::mem::take(&mut self.dispatch_draft), std::mem::take(&mut self.deadline_at));
                self.dispatch_kept.retain(|(o, _, _)| *o != self.dispatch_steps.owner);
                self.dispatch_kept.push((self.dispatch_steps.owner.clone(), left.0, left.1));
            }
            if let Some(i) = self.dispatch_kept.iter().position(|(o, _, _)| *o == owner) {
                (_, self.dispatch_draft, self.deadline_at) = self.dispatch_kept.swap_remove(i);
            }
            self.dispatch_steps = crate::dispatching::Steps { owner, ..crate::dispatching::Steps::default() };
            self.note_hash.clear();
        }
    }

    pub fn dispatch_at(&self) -> ((String, String), String) {
        (self.dispatch_steps.owner.clone(), self.note_hash.clone())
    }

    pub fn dispatch_again(&mut self) {
        if self.dispatch_steps.state[0] == crate::amanah::StepState::Done {
            let owner = self.dispatch_steps.owner.clone();
            self.dispatch_steps = crate::dispatching::Steps { owner, ..crate::dispatching::Steps::default() };
            self.note_hash.clear();
        }
    }

    pub fn dispatch_resume(&mut self, r: &crate::dispatching::Signed) {
        use crate::amanah::StepState::Done;
        let mut steps = crate::dispatching::Steps { owner: self.dispatch_steps.owner.clone(), ..crate::dispatching::Steps::default() };
        steps.state[0] = Done;
        steps.note[0] = r.hash.clone();
        if let Some(e) = &r.entry {
            steps.state[1] = Done;
            steps.note[1] = e.clone();
            steps.entry_id = e.clone();
            if r.anchored {
                steps.state[2] = Done;
            }
        }
        self.dispatch_steps = steps;
        self.note_hash = r.hash.clone();
    }

    pub fn drop_in_flight(&mut self) {
        self.accepting = None;
        self.dispatch_in_flight = None;
        for st in self.dispatch_steps.state.iter_mut().chain(self.pipeline.state.iter_mut()) {
            if *st == crate::amanah::StepState::Running {
                *st = crate::amanah::StepState::Failed;
            }
        }
    }

    pub fn resign_declines(&self) -> bool {
        self.seats.iter().find(|x| x.case_id.eq_ignore_ascii_case(&self.resign.case_id) && x.seat == self.resign.seat).is_some_and(crate::seat_desk::declines)
    }

    pub fn drop_draft(&mut self) {
        self.draft = None;
        self.draft_kept = None;
    }

    pub fn fail(&mut self, r: Refusal) {
        self.note_key_code(&r.fault().evidence());
        if self.landing_auto {
            self.unsaid_auto.push((self.landing_read, r.clone()));
        } else {
            self.unsaid.push(r.clone());
        }
        self.refusal = Some(r);
        self.refusal_audit = self.audit.landed;
        self.refusal_seq += 1;
    }

    pub fn accept_failed(&mut self, case: String, seat: u64, why: Refusal) {
        self.accept_unsent.retain(|(c, n, _)| !(*c == case && *n == seat));
        self.accept_unsent.push((case.clone(), seat, why.clone()));
        if self.accept_auto {
            self.note_key_code(&why.fault().evidence());
            self.unsaid_accept.push((case, seat, why));
        } else {
            self.fail(why);
        }
    }

    pub fn note_key_code(&mut self, said: &str) {
        let word = galeed_chain::delegation::Refusal::Delegated { to: [0; 20] }.name();
        let Some(at) = said.find(word) else { return };
        let Some(key) = self.key().map(str::to_string) else { return };
        let rest = &said[at + word.len()..];
        let to = rest.match_indices("0x").map(|(i, _)| &rest[i..]).find(|a| a.len() >= 42 && a[2..42].bytes().all(|b| b.is_ascii_hexdigit())).map_or_else(String::new, |a| a[..42].to_ascii_lowercase());
        self.key_delegated = Some((key, to));
    }

    pub fn key_sent(&mut self) {
        if self.key_delegated.as_ref().is_some_and(|(k, _)| Some(k.as_str()) == self.key()) {
            self.key_delegated = None;
        }
    }

    pub fn delegated_now(&self) -> Option<&str> {
        self.key_delegated.as_ref().filter(|(k, _)| Some(k.as_str()) == self.key()).map(|(_, to)| to.as_str())
    }

    pub fn gate_fail(&mut self, r: Refusal) {
        self.gate_said = Some(GateSaid(r));
    }

    pub fn working(&self) -> bool {
        self.worker.busy() || !self.read_keys.is_empty()
    }

    pub fn read_async(&mut self, ctx: Option<&dyn crate::work::Window>, pressed: bool, key: crate::desk_task::Read, read: impl FnOnce() -> crate::work::Apply + Send + 'static) -> bool {
        let read = self.as_seat(read);
        if self.reader.inline {
            let apply = read();
            apply(self);
            return true;
        }
        let born = self.context_gen;
        let claimed = if pressed { ctx.and_then(|c| c.claim_press()) } else { None };
        let guarded = move || -> crate::work::Apply {
            let apply = read();
            Box::new(move |s: &mut Shell| {
                if s.context_gen == born {
                    if pressed {
                        s.faults_said.clear();
                    }
                    let was = std::mem::replace(&mut s.landing_auto, !pressed);
                    let was_read = s.landing_read.replace(key);
                    let seq = s.refusal_seq;
                    s.read_outcome = None;
                    apply(s);
                    s.landing_auto = was;
                    s.landing_read = was_read;
                    let outcome = if s.refusal_seq != seq { Some(false) } else { s.read_outcome.take() };
                    s.net_landed(key, outcome != Some(false));
                    if let (Some(id), Some(ok)) = (claimed, outcome) {
                        s.read_landed.push((id, ok));
                    }
                } else if pressed && s.locked_gen <= born {
                    s.fail(Refusal::named(R_CONTEXT_MOVED.into()));
                }
            })
        };
        let running = self.reader.running(key);
        if let Some(id) = claimed {
            self.read_keys.retain(|(k, _)| *k != key);
            self.read_keys.push((key, id));
        }
        let spawned = self.reader.spawn(ctx, key, pressed, false, guarded);
        if !spawned && pressed {
            let why = if running { crate::actions::Refusal::Busy } else { crate::actions::Refusal::named(crate::work::READ_BROKE.to_string()) };
            self.unsaid.push(why);
        }
        spawned
    }

    pub fn reading_now(&self, key: crate::desk_task::Read) -> bool {
        self.reader.running(key)
    }

    pub fn shutdown(&mut self) -> Vec<crate::desk_task::Reaped> {
        let until = crate::desk_task::quit_deadline();
        vec![self.worker.shutdown(until), self.reader.shutdown(until), self.audit.shutdown(until)]
    }

    pub fn rows_gen(&self) -> u64 {
        self.rereads.wrapping_mul(1_000_003).wrapping_add(self.landings).wrapping_add(self.context_gen.wrapping_mul(7_919))
    }

    pub fn settle_reads(&mut self) {
        for (key, serial, apply) in self.reader.drain() {
            apply(self);
            self.landings += 1;
            if key.writes() {
                self.probe_now.set(true);
            }
            if key.writes() {
                self.read_verifier_behind(crate::verifier_books::AFTER_READ_OR_DOOR);
            }
            self.reread_landed(key, serial);
        }
    }

    pub fn net_down(&mut self, read: Option<crate::desk_task::Read>, why: Refusal) {
        self.net_failed.retain(|(k, _)| *k != read);
        self.net_failed.push((read, why));
    }

    fn net_landed(&mut self, read: crate::desk_task::Read, answered: bool) {
        let why = self.chain_says.clone().filter(|w| read == crate::deskcore::cases::READ_CHAIN && !crate::deskcore::cases::is_state(w));
        match why {
            Some(why) if !self.chain_by_person => self.chain_down(why),
            Some(_) => {}
            None if answered => self.net_failed.retain(|(k, _)| *k != Some(read)),
            None => {}
        }
    }

    pub fn chain_down(&mut self, why: String) {
        if self.chain_status_said.as_deref() == Some(why.as_str()) {
            return;
        }
        self.net_down(Some(crate::deskcore::cases::READ_CHAIN), Refusal::named(crate::lang::with_detail(crate::desk_fault::Name::ChainUnreadable.as_str(), &why)));
        self.chain_status_said = Some(why);
    }

    pub fn net_said(&self) -> Option<&Refusal> {
        self.net_failed.last().map(|(_, r)| r)
    }

    pub fn net_turn(&mut self, status: Option<(crate::lang::Key, String)>) -> Option<(crate::lang::Key, String)> {
        if self.net_shown.is_some() && status.is_none() {
            self.net_failed.clear();
            self.net_shown = None;
        }
        let now = self.net_said().map(|r| r.fault().evidence());
        if now == self.net_shown {
            return status;
        }
        let was = std::mem::replace(&mut self.net_shown, now.clone());
        match now {
            Some(why) => Some((crate::lang::Key::StatusNet, why)),
            None => status.filter(|(k, said)| !(*k == crate::lang::Key::StatusNet && Some(said) == was.as_ref())),
        }
    }

    pub(crate) fn reread_after_receipt(&mut self, r: crate::state::outcome::Reread) {
        let key = r.first_read();
        if let Some(n) = self.reader.in_flight_serial(key) {
            if !self.rereads_due.iter().any(|(x, _)| *x == r) {
                self.rereads_due.push((r, n));
            }
            return;
        }
        self.read_again(r);
    }

    fn reread_landed(&mut self, key: crate::desk_task::Read, serial: u64) {
        let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.rereads_due).into_iter().partition(|(r, _)| r.first_read() == key);
        self.rereads_due = rest;
        for (r, at) in mine {
            if serial <= at {
                self.read_again(r);
            }
        }
    }

    pub fn read_verifier(&mut self, books: &[crate::verifier_books::Book]) {
        let _ = self.verifier_asks.ask();
        let key = self.key().map(str::to_ascii_lowercase);
        let account = self.account();
        let carried = self.carried.as_ref().filter(|c| self.seat == SEATS[2] && key.as_deref() == Some(c.key.as_str())).and_then(|c| c.books.lock().ok().and_then(|mut b| b.take_if(|f| books.iter().all(|x| f.books.contains(x)))));
        if let Some(f) = carried {
            if self.verifier.holds(&f.for_seat) {
                self.verifier.take(f);
                return;
            }
        }
        match (self.seat == SEATS[2], account) {
            (true, Some(me)) => self.verifier.read(&self.data.clone(), &me, books),
            _ => self.verifier = crate::verifier_books::Desk::default(),
        }
    }

    pub fn inbox_queue(&self, now: u64) -> std::sync::Arc<Vec<crate::inbox::InRow>> {
        self.verifier.queue(&self.data, now)
    }

    pub fn inbox_checks(&self, hash: &str, now: u64) -> Option<galeed::json::Value> {
        self.verifier.checks_of(&self.data, now, hash)
    }

    pub fn note_moment(&self, hash: &str) -> Option<u64> {
        self.verifier.facts_of(hash).and_then(|f| f.moment)
    }

    pub fn note_relation(&self, hash: &str) -> crate::inbox::Relation {
        self.verifier.relation_of(hash)
    }

    pub fn refusal_facts(&self) -> std::sync::Arc<Vec<crate::verifier_books::RefusalFacts>> {
        self.verifier.refusal_facts.clone()
    }

    pub fn pass_facts(&self) -> std::sync::Arc<Vec<crate::verifier_books::PassFacts>> {
        self.verifier.pass_facts.clone()
    }

    pub fn inbox(&self) -> std::sync::Arc<Result<crate::inbox::Read, String>> {
        self.verifier.inbox.clone()
    }

    pub fn reports_signed(&self) -> std::sync::Arc<Result<Vec<(String, String, u64)>, String>> {
        self.verifier.reports.clone()
    }

    pub fn passes_all(&self) -> std::sync::Arc<Result<Vec<(String, crate::passes::Issued, String)>, String>> {
        self.verifier.passes.clone()
    }

    pub fn served_listed(&self) -> std::sync::Arc<Option<crate::served::Listed>> {
        self.verifier.listed.clone()
    }

    pub fn served_rows(&self) -> std::sync::Arc<Result<Vec<crate::served::Row>, String>> {
        self.verifier.rows.clone()
    }

    pub fn served_cited(&self) -> std::sync::Arc<Result<(Vec<String>, Vec<crate::served::Cited>), String>> {
        self.verifier.cited.clone()
    }

    pub fn protocols_table(&self) -> std::sync::Arc<Result<Vec<(crate::protocols::Row, bool)>, String>> {
        self.verifier.library.clone()
    }

    pub fn protocol(&self, hash: &str) -> Result<crate::protocols::Protocol, String> {
        match self.verifier.library.as_ref() {
            Ok(rows) => rows.iter().find(|(r, _)| r.hash.eq_ignore_ascii_case(hash)).map(|(r, _)| r.protocol.clone()).ok_or_else(|| crate::protocols::R_UNKNOWN.to_string()),
            Err(e) => Err(e.clone()),
        }
    }

    pub fn protocol_in_use(&self, hash: &str) -> bool {
        self.verifier.library.as_ref().as_ref().is_ok_and(|rows| rows.iter().any(|(r, used)| *used && r.hash.eq_ignore_ascii_case(hash)))
    }

    pub fn zikaron_saved(&self) -> Option<String> {
        self.zikaron_saved_of(&self.account()?)
    }

    pub fn zikaron_saved_of(&self, account: &str) -> Option<String> {
        crate::kept::held("zikaron.dir", account, || crate::zikaron::settings_dir(&self.data, account))
    }

    pub fn writing_now(&self) -> Vec<String> {
        let jobs = self.worker.kinds().into_iter().map(|k| k.as_str());
        let reads = self.reader.writing().into_iter().map(|r| crate::desk_task::Kind::Read(r).as_str());
        let door = self.door_runs.running().then(|| "door-verb".to_string());
        jobs.chain(reads).chain(door).map(|k| k.to_string()).collect()
    }

    pub fn rekey_held(&self) -> Option<crate::fault::Fault> {
        let writing = self.writing_now();
        (!writing.is_empty()).then(|| crate::fault::Fault::known(crate::fault::Known::BusyForRekey, writing.join(" ")))
    }

    pub fn hold_back(&self, a: &crate::action::Action) -> Option<crate::fault::Fault> {
        use crate::action::Action;
        if !matches!(a, Action::SetPrimary { .. } | Action::RestoreBackup { .. }) {
            return None;
        }
        if let Some(f) = self.rekey_held() {
            return Some(f);
        }
        if !matches!(a, Action::RestoreBackup { .. }) {
            return None;
        }
        crate::home::machine_dir().and_then(|m| crate::pen::restoring(&m).map_err(|r| crate::fault::Fault::unknown(r.name()))).err()
    }

    pub fn tokens_on(&self, chain: u64) -> crate::tokens::Coins {
        let chain = if chain == 0 { self.seat_chain().unwrap_or(0) } else { chain };
        if let Some(c) = self.coins.borrow().iter().find(|c| c.chain() == chain) {
            return c.clone();
        }
        let c = crate::tokens::coins_in(self.global.as_ref(), chain);
        self.coins.borrow_mut().push(c.clone());
        c
    }

    pub fn reread_tokens(&mut self) {
        self.global = galeed_store::global::read(&self.data).ok();
        self.forget_tokens();
    }

    pub fn forget_tokens(&mut self) {
        self.coins.borrow_mut().clear();
    }

    pub fn tokens_page_chain(&self) -> u64 {
        let acct = self.account();
        let key = format!("{}:{:?}", acct.as_deref().unwrap_or_default(), self.tokens_chain);
        crate::kept::held(crate::endpoints::CHAINS_HELD[0], &key, || crate::tokens::chain_here(&self.data, acct.as_deref(), self.tokens_chain).ok()).or(self.seat_chain()).unwrap_or(0)
    }

    pub fn zone(&self) -> crate::clock::Zone {
        crate::when::zone()
    }

    pub fn time_text(&self, secs: u64) -> String {
        crate::clock::time_text(secs, self.zone())
    }

    pub fn duration_text(&self, secs: u64) -> String {
        crate::clock::duration_text(secs)
    }

    pub fn subscription_rows(&self) -> Vec<crate::watch::VenueRow> {
        if let Some(r) = self.ledger_derived.borrow().venue_rows.clone() {
            return r;
        }
        let left: Vec<crate::watch::Item> = self.left_watch().into_iter().flat_map(|(_, items)| items).collect();
        let rows = crate::watch::by_venue(&self.my_subscriptions().unwrap_or_default(), &left);
        if self.ledger.is_some() {
            self.ledger_derived.borrow_mut().venue_rows = Some(rows.clone());
        }
        rows
    }

    pub fn my_subscriptions(&self) -> Result<Vec<crate::watch::Item>, String> {
        let Some(read) = self.ledger.as_ref() else { return Err(crate::cli_app::R_LEDGER_UNREAD.to_string()) };
        let rows = read.rows()?;
        Ok(self.ledger_derived.borrow_mut().subs.get_or_insert_with(|| crate::watch::subscribed(rows)).clone())
    }

    pub fn left_watch(&self) -> Vec<(String, Vec<crate::watch::Item>)> {
        let Some(Ok(rows)) = self.ledger.as_ref().map(crate::ledger::Read::rows) else { return Vec::new() };
        if let Some(l) = self.ledger_derived.borrow().left.clone() {
            return l;
        }
        let left: Vec<(String, Vec<crate::watch::Item>)> = crate::amanah::left_tracks(&self.all_versions(), rows).iter().map(|v| (v.track.clone(), crate::watch::subscriptions(std::slice::from_ref(v)))).collect();
        self.ledger_derived.borrow_mut().left = Some(left.clone());
        left
    }


    pub fn all_versions(&self) -> Vec<crate::amanah::Version> {
        match self.ledger.as_ref().map(crate::ledger::Read::rows) {
            Some(Ok(rows)) => {
                if let Some(v) = self.ledger_derived.borrow().versions.clone() {
                    return v;
                }
                let v = crate::amanah::versions(rows);
                self.ledger_derived.borrow_mut().versions = Some(v.clone());
                v
            }
            _ => Vec::new(),
        }
    }

    pub fn locked(&self) -> bool {
        match self.vault_open {
            Some(open) => !open,
            None => !crate::keybox::state().is_ok_and(|s| s.keys_ready()),
        }
    }


    pub fn lock(&mut self) {
        crate::casepost::hold(crate::deskcore::now());
        crate::keybox::lock();
        self.vault_open = Some(false);
        self.pen_seen = false;
        self.context_gen += 1;
        self.locked_gen = self.context_gen;
        crate::desk_task::locked(&self.data);
        self.audit.drop_running();
        crate::kept::forget();
        self.vault = None;
        self.seat_key = None;
        self.digits_only = None;
        self.fresh = None;
        self.words = Words::default();
        self.recover_secret = None;
        self.trying = None;
        self.revealed = false;
        self.path.clear();
        self.pass_file.clear();
        self.pass_file2.clear();
        self.pin.clear();
        self.pin_first = None;
        self.pin_current = None;
        self.modal = None;
        self.path_gen += 1;
        self.ledger = None;
        self.ledger_derived = Default::default();
        self.verifier = crate::verifier_books::Desk::default();
        if !self.covenant_unsaved() {
            self.drop_draft();
        }
        self.note_md.clear();
        self.bridge_sheet = None;
        self.eth_sheet = None;
        self.book_q.clear();
        self.book_form = None;
        self.book_bad = None;
        self.book_party = None;
        crate::roster::forget_labels();
        self.gate = Gate::Passcode;
        self.gate_said = None;
        self.forget_local_key();
        crate::account::forget();
        crate::desk_trace::mark(galeed::marks::Feature::H1);
    }

    fn forget_local_key(&self) {
        crate::keybox::lock();
    }



    pub fn opened(&mut self) {
        self.gate = Gate::Open;
        self.gate_said = None;
        self.digits_only = crate::keybox::pin_digits_only();
        self.pin.clear();
        self.refresh();
        self.read_opened();
        let opened: Vec<&str> = SEATS.iter().zip(self.opened_seats).filter(|(s, o)| *o || **s == self.seat).map(|(s, _)| *s).collect();
        let keys: Vec<String> = self.vault.as_ref().map(|v| v.identities.iter().filter(|i| opened.contains(&i.seat)).map(|i| i.address.clone()).collect()).unwrap_or_default();
        for k in keys {
            self.bed_and_seed(&k);
        }
        self.load_card();
        let waiting = std::mem::take(&mut self.deferred);
        if !waiting.is_empty() {
            self.toast.say(waiting.join(" · "));
        }
        crate::casepost::back();
        self.catch_up(crate::deskcore::now());
        crate::desk_trace::mark(galeed::marks::Feature::H1);
    }

    pub fn catch_up(&mut self, now: u64) -> Vec<crate::background::Chore> {
        let held = std::mem::take(&mut self.bg.held);
        for c in &held {
            self.chore(*c, now, None, true);
        }
        crate::desk_trace::mark(galeed::marks::Feature::P2);
        self.bg.caught = held.clone();
        held
    }


    pub fn refresh(&mut self) {
        crate::account::forget();
        self.vault = KeyTable::read();
        if !self.pinned {
            let held = |s: &Self, a: &str| s.vault.as_ref().is_none_or(|v| v.of_seat(s.seat).iter().any(|i| i.address.eq_ignore_ascii_case(a) || i.current.eq_ignore_ascii_case(a)));
            match self.seat_key.clone() {
                Some(a) if held(self, &a) => {}
                _ => self.seat_key = crate::actions::seat_key(self.seat),
            }
        }
        self.reread_tokens();
        self.refresh_lock();
        self.load_wire();
        self.tokens_unread = crate::tokens::table_unread(&self.data);
        if self.vault.is_none() {
            self.sweeps.clear();
        }
        let was = std::mem::take(&mut self.stuck);
        self.stuck = self.account().map(|a| galeed_cli::net::in_flight_of(&self.data, &crate::moves::record_of(&self.data, &a))).unwrap_or_default();
        if was.iter().any(|w| !self.stuck.contains(w)) {
            self.reread_after_receipt(crate::state::outcome::Reread::Seats);
            self.reread_after_receipt(crate::state::outcome::Reread::Roster);
        }
        if self.stuck_offer.as_ref().is_some_and(|(tx, _)| !self.stuck.iter().any(|(_, h)| h.eq_ignore_ascii_case(tx))) {
            self.stuck_offer = None;
        }
    }

    pub fn load_wire(&mut self) {
        self.home_chain = self.account().and_then(|a| crate::endpoints::home_chain(&self.data, &a));
        let Some(addr) = self.account() else { return };
        let Some((chain, registry)) = crate::endpoints::registry(&self.data, &addr) else { return };
        let follows = |now: &str, filled: &str| now.trim().is_empty() || now == filled;
        if follows(&self.wire.registry, &self.wire_filled.registry) {
            self.wire.registry = registry.clone();
            self.wire_filled.registry = registry;
        }
        if self.wire.chain_id == 0 || self.wire.chain_id == self.wire_filled.chain_id {
            self.wire.chain_id = chain;
            self.wire_filled.chain_id = chain;
        }
        if follows(&self.wire.endpoint, &self.wire_filled.endpoint) {
            let endpoint = crate::endpoints::listed(&self.data, &addr).into_iter().find(|(c, _)| *c == self.wire.chain_id).map(|(_, e)| e.join(crate::endpoints::SEP)).unwrap_or_default();
            self.wire.endpoint = endpoint.clone();
            self.wire_filled.endpoint = endpoint;
        }
    }

    pub fn publish_again(&mut self) -> bool {
        if self.pipeline.next().is_some() {
            return false;
        }
        self.pipeline = crate::amanah::Pipeline::default();
        true
    }

    pub fn write_endpoints(&mut self, section: &galeed::json::Value) -> Result<(), String> {
        let addr = self.account().ok_or_else(|| crate::audit::NO_KEY.to_string())?;
        crate::endpoints::write(&self.data, &addr, section)?;
        self.load_wire();
        self.roster.estimate = None;
        Ok(())
    }

    pub fn save_registry(&mut self) {
        let Some(addr) = self.account() else { return };
        let (data, chain, registry) = (self.data.clone(), self.wire.chain_id, self.wire.registry.clone());
        let ctx = self.reader.ctx.clone();
        crate::desk_action::read(self, crate::work::of(&ctx), true, crate::desk_task::Read::RegistrySave, move || {
            let got = crate::endpoints::save_registry(&data, &addr, chain, &registry, None).map_err(|(why, face)| (why.to_string(), face));
            Box::new(move |s: &mut Shell| {
                s.registry_says = Some(got);
                s.load_wire();
            })
        });
    }

    pub fn refresh_lock(&mut self) {
        self.locked_out = galeed_cli::vault_own::port().head().is_ok_and(|h| h.locked);
    }

    pub fn face(&self) -> crate::prefs::Face {
        if self.locked() {
            crate::prefs::Face::Gate
        } else if self.page == Page::Wizard {
            crate::prefs::Face::Wizard
        } else {
            crate::prefs::Face::Main
        }
    }

    pub fn key(&self) -> Option<&str> {
        self.seat_key.as_deref()
    }

    pub fn seat_chain(&self) -> Option<u64> {
        self.home_chain
    }

    pub fn load_card(&mut self) {
        if let Some(addr) = self.account() {
            self.card = crate::amanah::Card::read(&self.data, &addr);
        }
    }

    pub fn line_first(&self) -> crate::publish::Wire {
        if let Some(w) = &self.line_over {
            return w.clone();
        }
        crate::endpoints::given(&self.data, &self.account().unwrap_or_default(), &self.wire)
    }

    pub fn reader_line(&self) -> crate::publish::Wire {
        let w = self.line_first();
        match self.account() {
            Some(a) => w.with_home_nodes(&self.data, &a),
            None => w,
        }
    }

    pub fn first_chain(&self) -> u64 {
        if self.wire.chain_id != 0 {
            return self.wire.chain_id;
        }
        self.home_chain.unwrap_or(0)
    }

    pub fn line_on(&self, chain: u64) -> crate::publish::Wire {
        if chain == 0 || chain == self.first_chain() {
            return self.line_first();
        }
        if let Some(w) = self.line_over.as_ref().filter(|w| w.chain_id == chain) {
            return w.clone();
        }
        let acct = self.account().unwrap_or_default();
        crate::endpoints::press_line(&self.data, &acct, chain, "").unwrap_or_else(|_| crate::endpoints::line(&self.data, &acct, chain, ""))
    }

    pub fn case_chain(&self, case_id: &str, at: &str) -> u64 {
        let hits: Vec<u64> = self.seats.iter().zip(self.seat_items.iter()).filter(|(x, it)| x.case_id.eq_ignore_ascii_case(case_id) && (at.is_empty() || x.venue_at(it).eq_ignore_ascii_case(at) || x.at.eq_ignore_ascii_case(at))).map(|(_, it)| it.chain_id).collect();
        for picked in [self.verdict_pick.chain, self.pick.chain] {
            if picked != 0 && hits.contains(&picked) {
                return picked;
            }
        }
        hits.first().copied().unwrap_or_else(|| self.first_chain())
    }

    pub fn now_on(&self, chain: u64) -> crate::chaintime::ChainNow {
        self.chain_times.iter().find(|(c, _, _)| *c == chain).map_or(self.chain_now, |(_, t, _)| *t)
    }

    pub fn chain_words(&self, chains: &[u64]) -> String {
        crate::own::chain_words(&self.data, &self.account().unwrap_or_default(), chains)
    }

    pub fn chains_now(&self) -> Vec<u64> {
        let acct = self.account().unwrap_or_default();
        crate::kept::held(crate::endpoints::CHAINS_HELD[3], &acct, || crate::endpoints::home_chains(&self.data, &acct).unwrap_or_default())
    }

    pub fn read_at(&self) -> ReadAt {
        ReadAt { now: self.chain_now, chains: self.chains_now() }
    }

    pub fn stage_at(&self, i: usize) -> crate::stage::Stage {
        let now = self.now_on(self.seat_items.get(i).map_or(0, |it| it.chain_id));
        self.seats.get(i).map_or(crate::stage::Stage::Ended, |x| crate::stage::Stage::of(x, now))
    }

    pub fn case_ended(&self, case_id: &str) -> bool {
        let mut mine = (0..self.seats.len()).filter(|i| self.seats[*i].case_id.eq_ignore_ascii_case(case_id)).peekable();
        mine.peek().is_some() && mine.all(|i| self.stage_at(i).ended())
    }

    pub fn interval_on(&self, chain: u64) -> Option<galeed_chain::chaintime::Interval> {
        self.chain_times.iter().find(|(c, _, _)| *c == chain).and_then(|(_, _, i)| *i).or(self.block_interval)
    }

    pub fn offer_floor(&self, chain: u64) -> Option<u64> {
        galeed_cli::chain::row(chain).map(|r| galeed_chain::deploy::secs_of(galeed_chain::deploy::block_ms(r.id) * OFFER_BLOCKS)).or_else(|| self.offer_spans.iter().find(|(c, _)| *c == chain).map(|(_, s)| *s))
    }

    pub fn keep_time(&mut self, chain: u64, now: crate::chaintime::ChainNow, interval: Option<galeed_chain::chaintime::Interval>) {
        match self.chain_times.iter_mut().find(|(c, _, _)| *c == chain) {
            Some(x) => {
                x.1 = now;
                if interval.is_some() {
                    x.2 = interval;
                }
            }
            None => self.chain_times.push((chain, now, interval)),
        }
        if chain == self.first_chain() || self.chain_times.len() == 1 {
            self.chain_now = now;
            if interval.is_some() {
                self.block_interval = interval;
            }
        }
    }

    pub fn no_ledger_here(&self) -> bool {
        self.ledger_empty() && (self.unfetched || matches!(self.pen_elsewhere, Some(Writer::Machine(_) | Writer::Unread(_))))
    }

    pub fn not_set_up(&self) -> bool {
        !self.home_rooted && !self.unfetched && !matches!(self.pen_elsewhere, Some(Writer::Machine(_) | Writer::Unread(_)))
    }


    pub fn seat_unopened(&self, judge: bool) -> bool {
        self.key().is_some() && if judge { self.not_set_up() } else { !self.seat_ready(self.seat) }
    }

    pub fn awaited(&self) -> bool {
        let Some(who) = self.key() else { return false };
        self.declared.as_ref().is_some_and(|(asked, got, _)| matches!(got, Ok(crate::moves::Standing::Awaited { .. })) && asked.split('|').next().is_some_and(|k| k.eq_ignore_ascii_case(who)))
    }

    fn ledger_empty(&self) -> bool {
        self.ledger.as_ref().and_then(|l| l.rows().ok()).is_some_and(|r| r.is_empty())
    }

    pub fn rooted(&self) -> bool {
        self.ledger.as_ref().and_then(|l| l.rows().ok()).is_some_and(|r| !r.is_empty())
    }

    pub fn account(&self) -> Option<String> {
        self.key().map(|k| crate::account::root_of(&self.data, k))
    }

    pub fn as_seat(&self, run: impl FnOnce() -> crate::work::Apply + Send + 'static) -> impl FnOnce() -> crate::work::Apply + Send + 'static {
        let seat = self.account().map(|a| (self.data.clone(), a));
        let page = self.page;
        move || {
            let _acting = seat.as_ref().map(|(d, a)| galeed_cli::net::acting_as(Some((d.as_path(), a.as_str()))));
            let before = galeed_cli::v4::reader_chains_take();
            let applied = run();
            let got = galeed_cli::v4::reader_chains_take();
            if let Some(b) = before {
                galeed_cli::v4::reader_chains_put(b);
            }
            match got {
                None => applied,
                Some(rc) => Box::new(move |s: &mut Shell| {
                    applied(s);
                    galeed_cli::v4::reader_chains_put(rc.clone());
                    if s.page == page {
                        s.reader_chains = Some(match s.reader_chains.take() {
                            Some(mut was) => {
                                was.merge(rc);
                                was
                            }
                            None => rc,
                        });
                    }
                }),
            }
        }
    }

    pub fn company_setting(&self) -> Option<crate::company::Setting> {
        (self.seat == SEATS[1]).then(|| self.account()).flatten().map(|a| crate::company::setting(&self.data, &a))
    }

    pub fn company_mode(&self) -> Option<crate::company::Setting> {
        (self.seat == SEATS[1]).then(|| self.account()).flatten().and_then(|a| crate::company::mode(&self.data, &a))
    }

    pub fn guild_chain(&self) -> Option<String> {
        let acct = self.account()?;
        Some(self.company_mode().map_or_else(|| crate::moves::last_kept(&self.data, &acct), |m| m.company))
    }

    pub fn guild_covenant(&self, chain: u64, guild: &str) -> crate::panel::CovenantNow {
        let at = self.guild_chain().unwrap_or_else(|| guild.to_string());
        let pool = self.panel.pool.iter().find(|(_, c, _)| *c == chain).and_then(|(_, _, r)| r.as_ref().ok());
        crate::panel::covenant_now(&[self.panel.logs.as_ref(), pool, self.roster.logs.as_ref()], chain, &at)
    }

    pub fn signer(&self) -> Option<crate::account::Signer> {
        self.key().map(|k| crate::account::Signer::of(&self.data, k))
    }

    pub fn cross_said(&self) -> Option<&'static str> {
        cross_shown(self.cross.says, self.pipeline.in_flight())
    }

    pub fn chain_checked(&self) -> bool {
        self.audit.report.is_some() && self.audit.says.is_none()
    }

        pub fn seat_ready(&self, seat: &str) -> bool {
        crate::roles::Role::ALL.iter().position(|r| r.as_str() == seat).is_some_and(|i| self.opened_seats[i])
    }

    pub fn seat_opened_now(&self, seat: &str) -> bool {
        let held = match self.seated {
            Some(held) => crate::roles::Role::ALL.iter().position(|r| r.as_str() == seat).is_some_and(|i| held[i]),
            None => self.vault.as_ref().is_some_and(|v| v.signs_for(seat)),
        };
        let key = if seat == self.seat { self.key().map(str::to_string) } else { crate::actions::seat_key(seat) };
        if !held {
            return false;
        }
        if seat != crate::roles::Role::Judge.as_str() {
            return key.is_some_and(|k| crate::moves::record_of(&self.data, &crate::account::root_of(&self.data, &k)).iter().any(|k| crate::desk_port::opened_unsigned(k).unwrap_or(false)));
        }
        key.and_then(|k| crate::publish::ledger_at(&self.data, &k)).is_some_and(|(_, dir)| crate::publish::rooted_at(&dir))
    }

    pub fn open_unsigned_now(&mut self) -> Result<(), crate::actions::Refusal> {
        let Some(key) = self.key().map(str::to_string) else { return Err(crate::actions::Refusal::named(crate::lang::t(crate::lang::Key::SetNoKey).to_string())) };
        crate::desk_port::open_unsigned(&key).map_err(|f| crate::actions::Refusal::named(f.said().to_string()))?;
        self.read_opened();
        Ok(())
    }

    pub fn read_opened(&mut self) {
        let table: Vec<(&str, &str, bool)> = self.vault.iter().flat_map(|v| v.identities.iter()).map(|i| (i.address.as_str(), i.current.as_str(), i.current_retired)).collect();
        let of = format!("{:?}", (self.seat, self.key(), self.seated, table));
        (self.opened_seats, self.key_moved) = crate::kept::held(crate::desk_port::OPENED_HELD, &of, || (SEATS.map(|s| self.seat_opened_now(s)), self.account().is_some_and(|a| crate::moves::record_of(&self.data, &a).len() > 1)));
    }

    pub fn office(&self) -> crate::moves::Office {
        use crate::moves::Office;
        let Some(key) = self.key() else { return Office::Holds };
        if self.vault.as_ref().is_some_and(|v| v.retired(key)) {
            return Office::Retired(crate::kept::held("moves.in-office", key, || crate::moves::in_office(&self.data, key)));
        }
        match &self.awaits {
            Some((of, to)) if of.eq_ignore_ascii_case(key) => Office::Awaits(to.clone()),
            _ => Office::Holds,
        }
    }

    pub fn seat_keys(&self) -> Vec<galeed_cli::vault_own::Ident> {
        self.vault.as_ref().map(|v| v.of_seat(self.seat).into_iter().cloned().collect()).unwrap_or_default()
    }


    fn becomes_current(&mut self, address: &str) {
        if let Err(r) = self.set_current(address) {
            self.fail(r);
        }
    }


    pub fn background_key_action(&mut self, note: &str) -> bool {
        if self.locked() {
            self.deferred.push(format!("{note}:{}", crate::lang::t(Key::CommonLockedNote)));
            crate::desk_trace::mark(galeed::marks::Feature::H2);
            return false;
        }
        true
    }

}

fn after_judge_chain(s: &mut Shell, ctx: Option<&dyn crate::work::Window>, pressed: bool) {
    s.cases_seen();
    s.wallet_read_async(ctx, pressed);
    crate::deskcore::verdicts::read_submissions(s, ctx, pressed);
    s.duty_landed();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_passcode_state_fills_refuses_and_clears() {
        let mut pin = Pin::default();
        pin.typed.push_str("4928503");
        assert!(!pin.full());
        pin.typed.push('7');
        assert!(pin.full());
        pin.refuse();
        assert!(pin.typed.is_empty() && pin.refusals == 1, "错了即清,抖一次");
        pin.typed.push_str("ab");
        pin.clear();
        assert!(pin.typed.is_empty() && pin.refusals == 1);
    }

    #[test]
    fn locking_leaves_no_typed_address_book_text_and_no_bridge_sheet() {
        let (_turn, d) = crate::desk_port::bench::empty();
        let mut s = Shell::new(d);
        s.book_q = "0xab".into();
        s.book_form = Some(crate::addrbook::Form::of(crate::addrbook::Mode::Add, "甲"));
        s.book_bad = Some(("label".into(), "addrbook.label".into(), "x".into()));
        s.book_party = Some(("0x11".into(), "甲".into()));
        s.bridge_sheet = Some(crate::bridge::Sheet::new(1, 10));
        s.lock();
        assert!(s.book_q.is_empty() && s.book_form.is_none() && s.book_bad.is_none() && s.book_party.is_none() && s.bridge_sheet.is_none(), "victim: whoever unlocks next sees the search, the half-filled form and the amount someone else typed");
    }

    #[test]
    fn the_word_cells_join_and_have_no_reveal() {
        let mut w = Words::default();
        assert!(!w.full());
        for (i, c) in w.cells.iter_mut().enumerate() {
            c.push_str(if i == 11 { " about " } else { "abandon" });
        }
        assert!(w.full());
        assert_eq!(w.joined().expose().split(' ').count(), 12);
        assert!(w.joined().expose().ends_with(" about"));
    }

    #[test]
    fn leaving_a_covenant_draft_with_unsaved_changes_asks_save_discard_or_cancel() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0u8; 16], "judge");
        let mut s = Shell::new(d.clone());
        s.opened();
        s.set_current(&me).unwrap();
        s.bed_and_seed(&me);
        s.seat = SEATS[0];
        s.go(Page::Studio);
        assert_eq!(s.page, Page::Studio);
        assert!(!s.unsaved(), "刚读回即无改动");
        s.go(Page::Home);
        assert_eq!((s.page, s.leave_ask), (Page::Home, None), "没改动即直接离开,不问");
        s.go(Page::Studio);
        let edit = |s: &mut Shell, text: &str| s.draft.as_mut().unwrap().text_md = text.to_string();
        edit(&mut s, "甲");
        assert!(s.unsaved());
        s.go(Page::Home);
        assert_eq!((s.page, s.leave_ask), (Page::Studio, Some(Leave::Page(Page::Home))), "有改动即先问,不离开");
        s.answer_leave(LeaveAnswer::Cancel);
        assert_eq!((s.page, s.leave_ask, s.draft.as_ref().unwrap().text_md.as_str()), (Page::Studio, None, "甲"), "取消即留在原页、改动还在");
        s.go(Page::Home);
        s.answer_leave(LeaveAnswer::Discard);
        assert_eq!(s.page, Page::Home, "不保存即照所问离开");
        assert_eq!(s.go_wanted, Some(Go::Page(Page::Home)), "窗口随本家换到那一页");
        assert_eq!(crate::amanah::Draft::read(&d, &me).unwrap().text_md, "", "不保存即盘上不动");
        s.go(Page::Studio);
        edit(&mut s, "乙");
        s.go(Page::Home);
        s.answer_leave(LeaveAnswer::Save);
        assert_eq!(s.page, Page::Home, "保存之后照所问离开");
        assert_eq!(crate::amanah::Draft::read(&d, &me).unwrap().text_md, "乙", "保存即写盘");
        s.go(Page::Studio);
        edit(&mut s, "丙");
        assert!(s.covenant_unsaved());
        s.leave_ask = Some(Leave::Close);
        s.answer_leave(LeaveAnswer::Save);
        assert!(s.close_now && !s.covenant_unsaved(), "关窗时保存即写盘并放行关窗");
    }

    #[test]
    fn a_seat_is_opened_by_its_own_genesis_entry() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0u8; 16], "judge");
        let mut s = Shell::new(d.clone());
        s.opened();
        s.set_current(&me).unwrap();
        s.bed_and_seed(&me);
        s.seat = SEATS[0];
        s.read_opened();
        assert!(!s.seat_ready(SEATS[0]), "有钥无创世条即未开设");
        let key = crate::publish::signing_key(&d, &s.signer().unwrap()).unwrap();
        let (root, dir) = crate::publish::ledger_at(&d, &me).unwrap();
        let body = galeed::json::Value::Obj(vec![(galeed_cli::names::B_STATEMENT_MD.to_string(), galeed::json::Value::Str("创世".into()))]);
        let minted = galeed_cli::v1::mint(galeed_cli::v1::Mint { key, root, dir, entry_type: galeed::body::GENESIS, body });
        assert_eq!(minted.get(galeed_cli::names::K_OK), Some(&galeed::json::Value::Bool(true)), "{minted:?}");
        assert!(s.seat_opened_now(SEATS[0]), "有了自己的创世条即开设");
        s.read_opened();
        assert!(s.seat_ready(SEATS[0]), "就绪读开设");
    }

    #[test]
    fn picking_another_seat_with_unsaved_changes_asks_first() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0u8; 16], "judge");
        let mut s = Shell::new(d.clone());
        s.opened();
        s.set_current(&me).unwrap();
        s.bed_and_seed(&me);
        s.seat = SEATS[0];
        s.go(Page::Studio);
        s.draft.as_mut().unwrap().text_md = "甲".into();
        s.pick_seat(SEATS[2]);
        assert_eq!((s.seat, s.leave_ask), (SEATS[0], Some(Leave::Seat(SEATS[2]))), "席位不变,先问");
        s.answer_leave(LeaveAnswer::Discard);
        assert_eq!((s.seat, s.leave_ask), (SEATS[2], None), "答了之后才换席");
        s.go(Page::Studio);
        s.draft.as_mut().unwrap().text_md = "乙".into();
        s.leave_ask = Some(Leave::Role(crate::roles::Role::Guild));
        s.answer_leave(LeaveAnswer::Save);
        assert_eq!((s.role_now, s.leave_ask), (Some(crate::roles::Role::Guild), None), "保存之后交回窗口去切席");
    }

    #[test]
    fn an_unsaved_roster_draft_is_asked_about_on_any_guild_page() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0u8; 16], "judge");
        let mut s = Shell::new(d.clone());
        s.opened();
        s.set_current(&me).unwrap();
        s.seat = SEATS[1];
        s.page = Page::Home;
        let kept = crate::roster::Draft::read(&d, &me).unwrap();
        let mut now = kept.clone();
        now.protocols = "甲".into();
        s.roster_kept = Some(kept.clone());
        s.roster.draft = Some(now);
        assert!(s.unsaved(), "名册草稿有改动,首页上也算");
        s.go(Page::Review);
        assert_eq!((s.page, s.leave_ask), (Page::Home, Some(Leave::Page(Page::Review))));
        s.answer_leave(LeaveAnswer::Discard);
        assert_eq!(s.roster.draft.as_ref(), Some(&kept), "不保存即回到上次存的那一份");
    }

    #[test]
    fn going_to_a_place_lands_on_its_tab_and_asks_first_over_unsaved_changes() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[3u8; 16], "judge");
        let mut s = Shell::new(d.clone());
        s.opened();
        s.set_current(&me).unwrap();
        s.seat = SEATS[0];
        let health = crate::nav::Place::View(crate::nav::View::Log, crate::nav::tab::LOG_HEALTH);
        s.go_place(health);
        assert_eq!((s.page, s.leave_ask, s.go_wanted), (Page::Ledger, None, Some(Go::Place(health))), "nothing unsaved: straight to the tab");
        s.go_wanted = None;
        s.go_place(health);
        assert_eq!((s.page, s.go_wanted), (Page::Ledger, Some(Go::Place(health))), "already on the page: the tab is still asked for");
        s.opened();
        s.set_current(&me).unwrap();
        s.seat = SEATS[1];
        s.page = Page::Home;
        s.go_wanted = None;
        let kept = crate::roster::Draft::read(&d, &me).unwrap();
        let mut now = kept.clone();
        now.protocols = "甲".into();
        s.roster_kept = Some(kept.clone());
        s.roster.draft = Some(now);
        assert!(s.unsaved());
        s.go_place(health);
        assert_eq!((s.page, s.leave_ask, s.go_wanted), (Page::Home, Some(Leave::Place(health)), None), "unsaved: asked first, not moved");
        s.answer_leave(LeaveAnswer::Cancel);
        assert_eq!((s.page, s.leave_ask, s.go_wanted), (Page::Home, None, None), "cancelled: stays");
        s.go_place(health);
        s.answer_leave(LeaveAnswer::Discard);
        assert_eq!((s.page, s.go_wanted), (Page::Ledger, Some(Go::Place(health))), "answered: goes on to the tab");
    }

    #[test]
    fn a_desk_setting_rows_typing_belongs_to_whose_values_it_edits() {
        let _turn = crate::desk_port::bench::turn();
        let mut s = Shell::new(std::path::PathBuf::from("/nonexistent/edits-follow"));
        let home = Some(std::path::PathBuf::from("/nonexistent/home"));
        s.seat_key = Some("0x00000000000000000000000000000000000000aa".into());
        s.edits_follow(home.clone());
        s.payout_edit.edited("0x00000000000000000000000000000000000000cd".into(), "");
        s.remind_edit.land();
        s.router_edit.edited("0x01".into(), "");
        s.edits_follow(home.clone());
        assert!(s.payout_edit.typed.is_some() && s.remind_edit.landed && s.router_edit.typed.is_some(), "同家同钥同席:所填与「已保存」都在");
        s.seat_key = Some("0x00000000000000000000000000000000000000bb".into());
        s.edits_follow(home.clone());
        let none = galeed_ui::fields::SavedEdit::default();
        assert!([&s.payout_edit, &s.remind_edit, &s.router_edit, &s.drawer_edit, &s.decimals_edit].iter().all(|e| **e == none), "换了身份:各行都清");
        s.payout_edit.edited("0x00000000000000000000000000000000000000cd".into(), "");
        s.seat = SEATS[1];
        s.edits_follow(home.clone());
        assert_eq!(s.payout_edit, none, "换了席:清");
        s.payout_edit.edited("0x00000000000000000000000000000000000000cd".into(), "");
        s.edits_follow(Some(std::path::PathBuf::from("/nonexistent/other-home")));
        assert_eq!(s.payout_edit, none, "换了家:清");
    }

    #[test]
    fn registering_a_payout_sends_the_one_kept_in_the_settings_and_nothing_typed_and_unsaved() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0u8; 16], "judge");
        let mut s = Shell::new(d.clone());
        s.opened();
        s.set_current(&me).unwrap();
        s.bed_and_seed(&me);
        assert_eq!(s.payout_to(), "", "设置里没有即空");
        crate::actions::set_payout(&d, &me, "0x00000000000000000000000000000000000000AB").unwrap();
        assert_eq!(s.payout_to(), "0x00000000000000000000000000000000000000ab");
        let stored = s.stored_payout();
        s.payout_edit.edited("0x00000000000000000000000000000000000000cd".into(), &stored);
        assert_eq!(s.payout_to(), "0x00000000000000000000000000000000000000ab", "填了没存的不发");
        let mut again = Shell::new(d.clone());
        again.opened();
        again.set_current(&me).unwrap();
        assert_eq!(again.payout_to(), "0x00000000000000000000000000000000000000ab", "重启后读的仍是设置里那一份");
    }

    #[test]
    fn taking_another_current_key_drops_the_pages_and_reads_of_the_last_one() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0u8; 16], "judge");
        let mut s = Shell::new(d.clone());
        s.opened();
        s.go(Page::Ledger);
        s.push(crate::desk_nav::Frame::LedgerRow("1".into()));
        s.settings_token = Some(me.clone());
        let born = s.context_gen;
        s.set_current(&me).unwrap();
        assert!(s.nav.top(Page::Ledger).is_none(), "页栈清了");
        assert!(s.settings_token.is_none(), "the settings page's token was the last key's");
        assert_eq!(s.context_gen, born + 1, "在途读数作废");
    }

    #[test]
    fn locking_drops_everything_it_was_holding() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0u8; 16], "judge");
        let mut s = Shell::new(d.clone());
        s.opened();
        assert!(!s.locked());
        assert!(s.vault.is_some() && galeed_cli::vault_own::port().is_open());
        s.lock();
        assert!(s.locked());
        assert!(s.vault.is_none(), "手上那一份库丢了");
        assert!(!galeed_cli::vault_own::port().is_open(), "锁了即取不到主钥");
        assert!(galeed_cli::vault_own::port().key(&me).is_err(), "用钥动作一处取钥,锁了即拒");
    }

    #[test]
    fn locking_drops_the_local_key_and_the_background_holds_then_catches_up_once() {
        let (_turn, d, _) = crate::desk_port::bench::vault(&[1u8; 16], "judge");
        let mut s = Shell::new(d.clone());
        s.opened();
        let settings = galeed_store::places::global_settings_path(&d);
        galeed_store::local::write(&settings, b"{}").unwrap();
        assert!(galeed_store::local::read(&settings).is_ok(), "开着读得到");
        s.lock();
        let e = galeed_store::local::read(&settings).unwrap_err();
        assert_eq!(galeed_store::local::refusal_of(&e), Some(galeed_store::local::LOCKED), "锁定清 D:本机数据拒「已锁定」");
        assert!(s.background_tick(10, None).is_empty(), "锁着一件不跑");
        assert_eq!(s.bg.held.len(), crate::background::Chore::ALL.len());
        s.background_tick(20, None);
        assert_eq!(s.bg.held.len(), crate::background::Chore::ALL.len(), "同一件只记一次");
        galeed_cli::vault_own::port().unlock(crate::desk_port::bench::PIN.as_bytes()).unwrap();
        s.opened();
        assert!(s.bg.held.is_empty(), "解锁即补做,账清");
        assert_eq!(s.bg.caught.len(), crate::background::Chore::ALL.len());
    }

    #[test]
    fn a_background_key_action_is_held_not_skipped_while_locked() {
        let (_turn, d, _) = crate::desk_port::bench::vault(&[0u8; 16], "judge");
        galeed_cli::vault_own::port().lock();
        let mut s = Shell::new(d.clone());
        assert!(!s.background_key_action("发锚"), "锁着不发");
        assert_eq!(s.deferred.len(), 1, "攒着,不是丢掉");
        assert!(s.deferred[0].contains("发锚"));
        galeed_cli::vault_own::port().unlock(crate::desk_port::bench::PIN.as_bytes()).unwrap();
        s.opened();
        assert!(s.deferred.is_empty(), "解锁即补齐");
        assert!(s.toast.text.contains("发锚"), "补齐那一句说得出是哪一件");
        assert!(s.background_key_action("发锚"), "开着就发");
    }

    #[test]
    fn the_seats_come_from_the_registry_not_from_here() {
        assert_eq!(SEATS, galeed::literals::SEATS);
        assert_eq!(SEATS.len(), 3);
    }

    fn landed(s: &mut Shell, key: &str) {
        if let Some((id, role)) = s.identity_asked.take() {
            crate::register::change(|reg| crate::identity::switch(reg, &id, role)).expect("the register moves");
            s.set_current(key).expect("the desk works as the key");
        }
    }

    #[test]
    fn after_a_key_rotation_the_account_stays_the_lineage_root() {
        use galeed::json::Value;
        use galeed_cli::names as n;
        let (_turn, d, root) = crate::desk_port::bench::vault(&[0u8; 16], SEATS[0]);
        let new = galeed_cli::vault_own::port().add_words(&[5u8; 16], SEATS[0], "", 2).unwrap();
        let mut s = Shell::new(d.clone());
        s.opened();
        s.set_current(&root).unwrap();
        landed(&mut s, &root);
        let who = s.signer().unwrap();
        assert_eq!((who.key(), who.account()), (root.as_str(), root.as_str()));
        crate::archive::bed(&d, &root).unwrap();
        let mint = |entry_type: &str, body: Value| {
            let key = crate::publish::signing_key(&d, &who).unwrap();
            let (root, dir) = crate::publish::ledger_at(&d, who.account()).unwrap();
            let minted = galeed_cli::v1::mint(galeed_cli::v1::Mint { key, root, dir, entry_type, body });
            assert_eq!(minted.get(n::K_OK), Some(&Value::Bool(true)), "{minted:?}");
        };
        mint(galeed::body::GENESIS, Value::Obj(vec![(n::B_STATEMENT_MD.to_string(), Value::Str("open".into()))]));
        let body = Value::Obj(vec![
            (n::B_EFFECTIVE.to_string(), Value::Int(3)),
            (n::B_KIND.to_string(), Value::Str(n::SUCCESSION_REASONS[0].into())),
            (n::B_STATEMENT_MD.to_string(), Value::Str("rotate".into())),
            (n::B_TO.to_string(), Value::Str(new.clone())),
        ]);
        mint(galeed::body::SUCCESSION, body);
        s.read_ledger();
        let before = s.ledger.as_ref().map(|l| l.rows().map(<[_]>::len)).unwrap().unwrap();
        s.set_current(&new).unwrap();
        landed(&mut s, &new);
        assert_eq!(s.key(), Some(new.as_str()));
        assert_eq!(s.account().as_deref(), Some(root.as_str()), "新钥落的仍是旧账那一本");
        let who = s.signer().unwrap();
        assert_eq!((who.key(), who.account()), (new.as_str(), root.as_str()));
        s.read_ledger();
        assert_eq!(s.ledger.as_ref().map(|l| l.rows().map(<[_]>::len)).unwrap().unwrap(), before, "换钥前后同一本账");
        assert!(crate::publish::signing_key(&d, &who).is_ok(), "取的是新钥那一把");
    }

    #[test]
    fn the_resignation_in_hand_declines_by_the_seat_as_read() {
        let (_turn, d, _me) = crate::desk_port::bench::vault(&[0u8; 16], SEATS[0]);
        let mut s = Shell::new(d);
        let case = format!("0x{}", "ab".repeat(32));
        s.seats.push(crate::watch::Seat { case_id: case.clone(), seat: 0, accepted: 0, state_name: galeed_venue::seat::STATES[0].to_string(), ..crate::watch::Seat::default() });
        s.resign = crate::seat_desk::Resignation { case_id: case.to_ascii_uppercase().replacen("0X", "0x", 1), seat: 0, venue_form: crate::seat_desk::VENUE_FORMS[2].to_string(), ..Default::default() };
        assert!(s.resign_declines(), "席没接过即拒单,不看辞任书带的形");
        s.seats[0].accepted = 1;
        assert!(!s.resign_declines(), "接过的席即辞任");
        s.seats[0].accepted = 0;
        s.resign.seat = 1;
        assert!(!s.resign_declines(), "没读到的席不称拒单");
    }

    #[test]
    fn switching_seats_drops_the_last_seats_duty_table() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0u8; 16], SEATS[0]);
        let mut s = Shell::new(d.clone());
        s.opened();
        s.set_current(&me).unwrap();
        s.seats.push(crate::watch::Seat { state_name: galeed_venue::seat::STATES[0].to_string(), ..crate::watch::Seat::default() });
        s.seat_items.push(crate::watch::Item::default());
        s.amount_cap.push(None);
        s.duty = crate::duty::rows(&s, None, 1);
        s.notify_status = "judge".into();
        let judges: Vec<crate::duty::Row> = s.duty.clone();
        assert!(!judges.is_empty(), "判官席有一行待接单");
        s.pick_seat(SEATS[2]);
        assert!(s.key().is_some_and(|k| k != me), "一套词三席钥俱在:换到验证人席即验证人那一把");
        assert!(!s.duty.iter().any(|r| judges.contains(r)) && s.seats.is_empty() && s.notify_status.is_empty(), "上一席的值守行与读数一并作废");
    }
}

#[cfg(test)]
mod rekey_tests {
    #[test]
    fn changing_the_master_key_waits_for_this_desks_own_writes_with_the_familys_words() {
        let _turn = crate::desk_port::bench::turn();
        let mut s = super::Shell::new(std::env::temp_dir().join(format!("rekey-held-{}", std::process::id())));
        assert!(s.rekey_held().is_none() && s.writing_now().is_empty(), "无在飞即放行");
        s.worker.hold_for_test(crate::desk_task::Kind::Signed);
        let f = s.rekey_held().expect("签名作业在飞即拦");
        assert_eq!(f.which(), Some(crate::fault::Known::BusyForRekey));
        assert!(f.tail().contains(&crate::desk_task::Kind::Signed.as_str()), "{}", f.tail());
    }
}

#[cfg(test)]
mod set_up_tests {
    #[test]
    fn every_seat_without_a_first_entry_is_not_set_up() {
        let _turn = crate::desk_port::bench::turn();
        let d = std::env::temp_dir().join(format!("gl-set-up-{}", std::process::id()));
        for seat in super::SEATS {
            let mut s = super::Shell::new(d.clone());
            s.seat = seat;
            s.home_rooted = false;
            assert!(s.not_set_up(), "{seat}: no first entry is not set up");
            s.home_rooted = true;
            assert!(!s.not_set_up(), "{seat}: rooted");
        }
    }
}

#[cfg(test)]
mod cross_said_tests {
    #[test]
    fn the_check_is_silent_while_a_version_is_being_published() {
        let _turn = crate::desk_port::bench::turn();
        let mut s = super::Shell::new(std::env::temp_dir().join(format!("gl-cross-said-{}", std::process::id())));
        s.cross = crate::amanah::Cross { says: Some(crate::amanah::CROSS_ENTRY), ..crate::amanah::Cross::default() };
        assert_eq!(s.cross_said(), Some(crate::amanah::CROSS_ENTRY), "no publication: said");
        s.pipeline.state[0] = crate::amanah::StepState::Done;
        s.pipeline.entry_id = "0x01".into();
        assert_eq!(s.cross_said(), None, "minted, in flight: silent");
        s.pipeline.state = [crate::amanah::StepState::Done; 4];
        assert_eq!(s.cross_said(), Some(crate::amanah::CROSS_ENTRY), "finished: said again");
    }
}

#[cfg(test)]
mod other_seat_tests {
    #[test]
    fn a_seat_taken_up_after_another_shows_none_of_its_split_rows() {
        let _turn = crate::desk_port::bench::turn();
        let mut s = super::Shell::new(std::path::PathBuf::from("/nonexistent/galeed-other-seat"));
        s.wallet_splits.push(crate::publish::settling::SplitRow::default());
        s.wallet_splits_unread.push((1, "x".into()));
        s.forget_duty();
        assert!(s.wallet_splits.is_empty() && s.wallet_splits_unread.is_empty(), "victim: a judge who pays to settle the split of another seat, listed as its own");
    }
}

#[cfg(test)]
mod case_chain_tests {
    #[test]
    fn a_case_is_found_on_the_chain_the_open_pick_names_and_times_are_kept_per_chain() {
        let _turn = crate::desk_port::bench::turn();
        let mut s = super::Shell::new(std::path::PathBuf::from("/nonexistent/galeed-case-chain"));
        let seat = crate::watch::Seat { case_id: "0xc1".into(), at: "0xv1".into(), ..crate::watch::Seat::default() };
        for c in [1, 10] {
            s.seats.push(seat.clone());
            s.seat_items.push(crate::watch::Item { chain_id: c, contract: "0xv1".into(), ..crate::watch::Item::default() });
        }
        assert_eq!(s.case_chain("0xc1", "0xv1"), 1, "nothing picked: the first found");
        s.verdict_pick = crate::verdict::Pick::of(&s.seats[1], s.seat_items.get(1));
        assert_eq!(s.case_chain("0xc1", "0xv1"), 10, "the pick names the chain");
        s.keep_time(10, crate::chaintime::ChainNow::at(500), None);
        s.keep_time(1, crate::chaintime::ChainNow::at(100), None);
        assert_eq!(s.now_on(10).secs(), 500);
        assert_eq!(s.now_on(1).secs(), 100);
        assert_eq!(s.now_on(11), s.chain_now, "a chain with no time of its own reads the first");
    }
}

#[cfg(test)]
mod net_status_tests {
    use super::*;
    use crate::desk_task::Read;
    use crate::lang::Key;

    #[test]
    fn the_red_line_goes_when_the_read_that_failed_answers_and_leaves_another_s_alone() {
        let (_turn, d) = crate::desk_port::bench::empty();
        let mut s = Shell::new(d);
        let net = |n: &str| Refusal::named(crate::lang::with_detail(crate::desk_fault::Name::ChainUnreadable.as_str(), n));
        s.net_down(Some(Read::GuildFollow), net("a"));
        let shown = s.net_turn(None);
        assert!(matches!(&shown, Some((Key::StatusNet, w)) if w.contains('a')), "{shown:?}");
        assert_eq!(s.net_turn(shown.clone()), shown, "the same failure is told once");
        s.net_landed(Read::WalletGas, true);
        assert_eq!(s.net_turn(shown.clone()), shown, "another read answering does not clear it");
        s.net_landed(Read::GuildFollow, true);
        assert_eq!(s.net_turn(shown.clone()), None, "victim: one who reads the page and is still told the sync failed");
        s.net_down(Some(Read::GuildFollow), net("b"));
        let ours = s.net_turn(None);
        s.net_landed(Read::GuildFollow, true);
        let theirs = Some((Key::StatusNet, "the shell's own".to_string()));
        assert_eq!(s.net_turn(theirs.clone()), theirs, "one the shell set itself stays");
        s.net_down(Some(Read::GuildFollow), net("c"));
        assert_ne!(s.net_turn(ours), None);
        assert_eq!(s.net_turn(None), None, "cleared by the shell: not put back");
        assert!(s.net_failed.is_empty());
    }
}

#[cfg(test)]
mod pick_chain_tests {
    use crate::verdict::*;

    #[test]
    fn two_chains_with_the_same_venue_address_and_case_number_are_two_cases() {
        let seat = crate::watch::Seat { case_id: "0xc1".into(), seat: 0, at: "0xv1".into(), ..crate::watch::Seat::default() };
        let on = |c: u64| crate::watch::Item { chain_id: c, contract: "0xv1".into(), ..crate::watch::Item::default() };
        let (a, b) = (Pick::of(&seat, Some(&on(1))), Pick::of(&seat, Some(&on(10))));
        assert_ne!(a, b);
        assert_ne!(a.key(), b.key());
        assert_eq!(Pick::of_key(&b.key()), Some(b.clone()));
        assert_eq!(Pick::case_in(&b.key()), "0xc1");
        let items = [on(1), on(10)];
        let seats = [seat.clone(), seat.clone()];
        assert_eq!(pick_seat(&seats, &items, &b), Some(1));
        assert_eq!(pick_seat(&seats, &items, &a), Some(0));
        let old = Pick { at: "0xv1".into(), case_id: "0xc1".into(), seat: 0, chain: 0 };
        assert_eq!(old.key(), "0xv1/0xc1/0", "a pick with no chain keeps the three-part key");
    }
}
