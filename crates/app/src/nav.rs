use crate::lang::Key;
use crate::roles::Role;
use galeed_ui::icons::Glyph;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Page {
    #[default]
    FirstRun,
    Identity,
    Archive,
    Mirror,
    Ledger,
    Audit,
    Watch,
    Queue,
    Cases,
    Verdicts,
    Studio,
    Guild,
    Tools,
    Wallet,
    Review,
    Stats,
    Tasks,
    Pass,
    Report,
    Subs,
    Book,
    Skeleton,
    About,
}

impl Page {
    pub const ALL: [Page; 23] = [
        Page::Ledger,
        Page::Queue,
        Page::Audit,
        Page::Watch,
        Page::Cases,
        Page::Verdicts,
        Page::Studio,
        Page::Guild,
        Page::Tools,
        Page::Wallet,
        Page::Review,
        Page::Stats,
        Page::Tasks,
        Page::Pass,
        Page::Report,
        Page::Subs,
        Page::Book,
        Page::FirstRun,
        Page::Identity,
        Page::Archive,
        Page::Mirror,
        Page::Skeleton,
        Page::About,
    ];

    pub fn title(self) -> &'static str {
        crate::lang::t(self.key())
    }

    pub fn key(self) -> crate::lang::Key {
        match self {
            Page::FirstRun => crate::lang::Key::PageFirstRun,
            Page::Identity => crate::lang::Key::PageIdentity,
            Page::Archive => crate::lang::Key::PageArchive,
            Page::Mirror => crate::lang::Key::PageMirror,
            Page::Ledger => crate::lang::Key::PageLedger,
            Page::Audit => crate::lang::Key::PageAudit,
            Page::Watch => crate::lang::Key::PageWatch,
            Page::Queue => crate::lang::Key::PageQueue,
            Page::Cases => crate::lang::Key::ColCase,
            Page::Verdicts => crate::lang::Key::RailVerdicts,
            Page::Studio => crate::lang::Key::GuildTabTerms,
            Page::Guild => crate::lang::Key::IdSeatGrantee,
            Page::Tools => crate::lang::Key::RailTools,
            Page::Wallet => crate::lang::Key::RailWallet,
            Page::Review => crate::lang::Key::RailReview,
            Page::Stats => crate::lang::Key::QualityNumbers,
            Page::Tasks => crate::lang::Key::RailTasks,
            Page::Pass => crate::lang::Key::RailPass,
            Page::Report => crate::lang::Key::RailReport,
            Page::Subs => crate::lang::Key::RailSubs,
            Page::Book => crate::lang::Key::NavAddrbook,
            Page::Skeleton => crate::lang::Key::PageSkeleton,
            Page::About => crate::lang::Key::PageAbout,
        }
    }

    pub fn icon(self) -> galeed_ui::icons::Icon {
        use galeed_ui::icons::Icon;
        match self {
            Page::Ledger | Page::Queue | Page::Audit | Page::Watch => Icon::Ledger,
            Page::Cases | Page::Verdicts | Page::Studio | Page::Guild | Page::Review | Page::Stats => Icon::Grant,
            Page::Wallet | Page::Tools => Icon::Anchor,
            Page::Tasks | Page::Pass | Page::Report | Page::Subs | Page::Book => Icon::Kit,
            Page::FirstRun | Page::Identity | Page::Archive | Page::Mirror | Page::Skeleton | Page::About => Icon::Gear,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Language,
    Appearance,
    Keys,
    Network,
    Notify,
    Data,
    Tokens,
    Company,
    Zikaron,
    Cli,
    About,
    Token,
    OldData,
}

impl Section {
    pub const ALL: [Section; 11] = [
        Section::Language,
        Section::Appearance,
        Section::Keys,
        Section::Network,
        Section::Notify,
        Section::Data,
        Section::Tokens,
        Section::Company,
        Section::Zikaron,
        Section::Cli,
        Section::About,
    ];

    pub fn parent(self) -> Option<Section> {
        match self {
            Section::Token => Some(Section::Tokens),
            Section::OldData => Some(Section::Data),
            _ => None,
        }
    }

    pub fn key(self) -> Key {
        match self {
            Section::Language => Key::SetLangTime,
            Section::Appearance => Key::SetAppearance,
            Section::Keys => Key::SetKeys,
            Section::Network => Key::SetChain,
            Section::Notify => Key::SetCadence,
            Section::Data => Key::SetData,
            Section::Tokens | Section::Token => Key::SettingsHomeTokens,
            Section::Company => Key::SettingsHomeCompany,
            Section::Zikaron => Key::SettingsHomeZikaron,
            Section::Cli => Key::SetCliGroup,
            Section::About => Key::PageAbout,
            Section::OldData => Key::OldDataTitle,
        }
    }

    pub fn title(self, role: Role) -> Key {
        match (self, role) {
            (Section::Notify, Role::Judge) => Key::SetSecMessages,
            _ => self.key(),
        }
    }

    pub fn glyph(self) -> galeed_ui::icons::Glyph {
        use galeed_ui::icons::Glyph;
        match self {
            Section::Language => Glyph::Lang,
            Section::Appearance => Glyph::Sun,
            Section::Keys => Glyph::Key,
            Section::Network => Glyph::Globe,
            Section::Notify => Glyph::Watch,
            Section::Data => Glyph::Data,
            Section::Cli => Glyph::Terminal,
            Section::About => Glyph::Info,
            Section::Tokens | Section::Token => Glyph::Vault,
            Section::Company => Glyph::Others,
            Section::Zikaron => Glyph::Shield,
            Section::OldData => Glyph::Data,
        }
    }

    pub fn note(self, role: Role) -> Key {
        match self {
            Section::Language => Key::SetNoteLang,
            Section::Appearance => Key::SetNoteAppearance,
            Section::Keys => Key::SetNoteKeys,
            Section::Network => Key::SetNoteNetwork,
            Section::Notify => match role {
                Role::Judge => Key::SetNoteNotifyAuthor,
                Role::Guild | Role::Verifier => Key::SetNoteNotifyGrantee,
            },
            Section::Data | Section::OldData => match role {
                Role::Guild => Key::SettingsNoteGuild,
                Role::Judge | Role::Verifier => Key::SetNoteData,
            },
            Section::Tokens | Section::Token => Key::SettingsNoteTokens,
            Section::Company => Key::SettingsNoteCompany,
            Section::Zikaron => Key::SettingsNoteZikaron,
            Section::Cli => Key::SetNoteCli,
            Section::About => Key::SetNoteAbout,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Section::Language => "language",
            Section::Appearance => "appearance",
            Section::Keys => "keys",
            Section::Network => "network",
            Section::Notify => "notify",
            Section::Data => "data",
            Section::Tokens => "tokens",
            Section::Company => "company",
            Section::Zikaron => "zikaron",
            Section::Cli => "cli",
            Section::About => "about",
            Section::Token => "token",
            Section::OldData => "old-data",
        }
    }
}

pub fn sections(role: Role) -> Vec<Section> {
    Section::ALL.into_iter().filter(|s| crate::deskcore::settings::seat_has(s.as_str(), role.as_str())).collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
pub enum View {
    Cases,
    Verdicts,
    Log,
    Studio,
    Guild,
    Tools,
    Wallet,
    Review,
    Stats,
    Tasks,
    Pass,
    Report,
    Subs,
    Book,
    Alerts,
}

impl View {
    pub const ALL: [View; 15] = [
        View::Cases,
        View::Verdicts,
        View::Log,
        View::Studio,
        View::Guild,
        View::Tools,
        View::Wallet,
        View::Review,
        View::Stats,
        View::Tasks,
        View::Pass,
        View::Report,
        View::Subs,
        View::Book,
        View::Alerts,
    ];

    pub fn page(self) -> Page {
        match self {
            View::Cases => Page::Cases,
            View::Verdicts => Page::Verdicts,
            View::Log => Page::Ledger,
            View::Studio => Page::Studio,
            View::Guild => Page::Guild,
            View::Tools => Page::Tools,
            View::Wallet => Page::Wallet,
            View::Review => Page::Review,
            View::Stats => Page::Stats,
            View::Tasks => Page::Tasks,
            View::Pass => Page::Pass,
            View::Report => Page::Report,
            View::Subs => Page::Subs,
            View::Book => Page::Book,
            View::Alerts => Page::Watch,
        }
    }

    pub fn key(self) -> Key {
        self.page().key()
    }

    pub fn as_str(self) -> &'static str {
        match self {
            View::Cases => "Cases",
            View::Verdicts => "Verdicts",
            View::Log => "Log",
            View::Studio => "Studio",
            View::Guild => "Guild",
            View::Tools => "Tools",
            View::Wallet => "Wallet",
            View::Review => "Review",
            View::Stats => "Stats",
            View::Tasks => "Tasks",
            View::Pass => "Pass",
            View::Report => "Report",
            View::Subs => "Subs",
            View::Book => "Book",
            View::Alerts => "Alerts",
        }
    }
}

pub mod tab {
    pub const LOG_ENTRIES: u8 = 0;
    pub const LOG_PENDING: u8 = 1;
    pub const LOG_HEALTH: u8 = 2;
    pub const LOG_PRECEDENT: u8 = 3;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Home,
    View(View, u8),
    SettingsHome,
    Settings(Section),
    Page(Page),
}

pub type Item = galeed_ui::nav::Item<Place, Key>;

pub type Group = galeed_ui::nav::Group<Place, Key>;

pub type History = galeed_ui::nav::History<Route>;

const fn it(place: Place, name: Key, glyph: Glyph) -> Item {
    Item { place, name, glyph }
}

const fn view(v: View, name: Key, glyph: Glyph) -> Item {
    it(Place::View(v, 0), name, glyph)
}

const HOME: Item = it(Place::Home, Key::NavHome, Glyph::Home);
const ALERTS: Item = view(View::Alerts, Key::NavAlertsView, Glyph::Watch);

pub const JUDGE: [Group; 1] = [Group {
    title: None,
    items: &[
        HOME,
        view(View::Cases, Key::ColCase, Glyph::Folder),
        view(View::Verdicts, Key::RailVerdicts, Glyph::Check),
        view(View::Log, Key::NavLogView, Glyph::Ledger),
        view(View::Studio, Key::GuildTabTerms, Glyph::Receipt),
        view(View::Guild, Key::IdSeatGrantee, Glyph::Others),
        view(View::Tools, Key::RailTools, Glyph::Kit),
        view(View::Wallet, Key::RailWallet, Glyph::Vault),
        ALERTS,
    ],
}];

pub const GUILD: [Group; 1] = [Group {
    title: None,
    items: &[
        HOME,
        view(View::Guild, Key::IdSeatGrantee, Glyph::Others),
        view(View::Log, Key::NavLogView, Glyph::Ledger),
        view(View::Studio, Key::GuildTabTerms, Glyph::Receipt),
        view(View::Cases, Key::ColCase, Glyph::Folder),
        view(View::Stats, Key::QualityNumbers, Glyph::Data),
        view(View::Review, Key::RailReview, Glyph::Verify),
        view(View::Tools, Key::RailTools, Glyph::Kit),
        ALERTS,
    ],
}];

pub const VERIFIER: [Group; 1] = [Group {
    title: None,
    items: &[
        HOME,
        view(View::Tasks, Key::RailTasks, Glyph::Inbox),
        view(View::Log, Key::NavLogView, Glyph::Ledger),
        view(View::Pass, Key::RailPass, Glyph::Key),
        view(View::Report, Key::RailReport, Glyph::File),
        view(View::Subs, Key::RailSubs, Glyph::Delivery),
        view(View::Book, Key::NavAddrbook, Glyph::Person),
        ALERTS,
    ],
}];

pub fn rail(role: Role) -> &'static [Group] {
    match role {
        Role::Judge => &JUDGE,
        Role::Guild => &GUILD,
        Role::Verifier => &VERIFIER,
    }
}

pub fn count(role: Role) -> usize {
    rail(role).iter().map(|g| g.items.len()).sum()
}

pub fn tabs(view: View, _role: Role) -> &'static [u8] {
    match view {
        View::Log => &[tab::LOG_ENTRIES, tab::LOG_PENDING, tab::LOG_HEALTH, tab::LOG_PRECEDENT],
        _ => &[],
    }
}

pub fn home_of(page: Page, role: Role) -> Place {
    match page {
        Page::FirstRun | Page::Skeleton | Page::About => Place::Settings(Section::About),
        Page::Identity => Place::Settings(Section::Keys),
        Page::Archive | Page::Mirror => Place::Settings(Section::Data),
        Page::Ledger | Page::Audit => Place::View(View::Log, tab::LOG_ENTRIES),
        Page::Queue => Place::View(View::Log, tab::LOG_PENDING),
        Page::Watch => Place::View(View::Alerts, 0),
        Page::Cases => Place::View(View::Cases, 0),
        Page::Verdicts => Place::View(View::Verdicts, 0),
        Page::Studio => Place::View(View::Studio, 0),
        Page::Guild => Place::View(View::Guild, 0),
        Page::Tools => Place::View(View::Tools, 0),
        Page::Wallet => Place::View(View::Wallet, 0),
        Page::Review => Place::View(View::Review, 0),
        Page::Stats => Place::View(View::Stats, 0),
        Page::Tasks => Place::View(View::Tasks, 0),
        Page::Pass => Place::View(View::Pass, 0),
        Page::Report => Place::View(View::Report, 0),
        Page::Subs => Place::View(View::Subs, 0),
        Page::Book => match role {
            Role::Verifier => Place::View(View::Book, 0),
            Role::Judge | Role::Guild => Place::View(View::Tools, 0),
        },
    }
}

pub fn settle(place: Place, role: Role) -> Place {
    let place = match place {
        Place::Page(p) => home_of(p, role),
        other => other,
    };
    match place {
        Place::View(v, t) => {
            let on_rail = rail(role).iter().flat_map(|g| g.items.iter()).any(|i| matches!(i.place, Place::View(x, _) if x == v));
            if !on_rail {
                return Place::Home;
            }
            let ts = tabs(v, role);
            if !ts.is_empty() && !ts.contains(&t) {
                Place::View(v, ts[0])
            } else {
                Place::View(v, t)
            }
        }
        other => other,
    }
}

pub fn lit(place: Place, role: Role) -> Option<Place> {
    match settle(place, role) {
        Place::Settings(_) | Place::SettingsHome | Place::Page(_) => None,
        Place::Home => Some(Place::Home),
        Place::View(v, _) => rail(role)
            .iter()
            .flat_map(|g| g.items.iter())
            .find(|i| matches!(i.place, Place::View(x, _) if x == v))
            .map(|i| i.place),
    }
}

pub const HOME_NAME: &str = "Home";
pub const SETTINGS_NAME: &str = "Settings";
pub const WIZARD_NAME: &str = "Wizard";

const OLD_SECTIONS: [(&str, Section); 6] = [
    ("chain", Section::Network),
    ("cadence", Section::Notify),
    ("mirror", Section::Data),
    ("backup", Section::Data),
    ("seat", Section::Data),
    ("guild", Section::Data),
];

pub fn place_named(name: &str) -> Option<(Place, bool)> {
    let n = name.to_ascii_lowercase();
    if n == HOME_NAME.to_ascii_lowercase() {
        return Some((Place::Home, false));
    }
    if n == WIZARD_NAME.to_ascii_lowercase() {
        return Some((Place::Home, true));
    }
    if n == SETTINGS_NAME.to_ascii_lowercase() {
        return Some((Place::SettingsHome, false));
    }
    if let Some(v) = View::ALL.iter().find(|v| v.as_str().to_ascii_lowercase() == n) {
        return Some((Place::View(*v, 0), false));
    }
    let rest = n.strip_prefix(&format!("{}.", SETTINGS_NAME.to_ascii_lowercase()))?;
    if let Some(s) = Section::ALL.iter().find(|s| s.as_str() == rest) {
        return Some((Place::Settings(*s), false));
    }
    OLD_SECTIONS.iter().find(|(o, _)| *o == rest).map(|(_, s)| (Place::Settings(*s), false))
}

pub fn section_name(s: Section) -> String {
    format!("{SETTINGS_NAME}.{}", s.as_str())
}

pub fn alias_names() -> Vec<String> {
    let mut v = vec![HOME_NAME.to_string(), WIZARD_NAME.to_string(), SETTINGS_NAME.to_string()];
    v.extend(View::ALL.iter().map(|x| x.as_str().to_string()));
    v.extend(Section::ALL.iter().map(|s| section_name(*s)));
    v
}

pub use crate::steps::{prev, Progress, Step, Sub};

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash, Default)]
pub enum Stack {
    #[default]
    Home,
    View(View),
    Settings,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Route {
    Root(Place),
    Pending(String),
    Entry(String),
    Section(Section),
    Desk(String),
}

impl Route {
    pub fn name(&self) -> String {
        match self {
            Route::Root(Place::Home) => HOME_NAME.to_string(),
            Route::Root(Place::SettingsHome) => SETTINGS_NAME.to_string(),
            Route::Root(Place::Settings(s)) | Route::Section(s) => section_name(*s),
            Route::Root(Place::View(v, t)) => format!("{}.{t}", v.as_str()),
            Route::Root(Place::Page(p)) => format!("{p:?}"),
            Route::Pending(_) => "Pending".into(),
            Route::Entry(_) => "Entry".into(),
            Route::Desk(f) => format!("Desk:{f}"),
        }
    }

    pub fn is_root(&self) -> bool {
        matches!(self, Route::Root(_))
    }
}

pub fn stack_of(place: Place) -> Stack {
    match place {
        Place::Home | Place::Page(_) => Stack::Home,
        Place::View(v, _) => Stack::View(v),
        Place::Settings(_) | Place::SettingsHome => Stack::Settings,
    }
}

pub fn history_of(place: Place, role: Role) -> (Stack, History) {
    let place = settle(place, role);
    let h = match place {
        Place::Settings(s) => {
            let mut back = vec![Route::Root(Place::SettingsHome)];
            back.extend(s.parent().map(Route::Section));
            History { back, cur: Route::Section(s), fwd: Vec::new() }
        }
        other => History::at(Route::Root(other)),
    };
    (stack_of(place), h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_goes_to_the_page_before_then_the_step_before() {
        assert_eq!(prev(Step::Key, Sub::Check), Some((Step::Key, Sub::First)));
        assert_eq!(prev(Step::Pin, Sub::First), None);
        for pair in Step::ALL.windows(2) {
            assert_eq!(prev(pair[1], Sub::First), Some((pair[0], Sub::First)), "{:?}", pair[1]);
            assert_eq!(prev(pair[1], Sub::Check), Some((pair[1], Sub::First)), "{:?}", pair[1]);
        }
    }
}
