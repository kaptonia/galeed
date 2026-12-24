#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind {
    SelfCheck,
    Archive,
    Chain,
    Reconcile,
    Audit,
    Ledger,
    Anchor,
    Keystore,
    Vault,
    Fetch,
    Backup,
    Gate,
    Gas,
    Migrate,
    Path,
    CliPath,
    Seat,
    Look,
    Regain,
    Keep,
    UpdateCheck,
    UpdateFetch,
    Peek,
    ChainCheck,
    ChainReads,
    ChainGas,
    Genesis,
}

impl Kind {
    pub fn syncs(self) -> bool {
        matches!(self, Kind::Chain | Kind::Audit)
    }

    pub fn waited_at_quit(self) -> bool {
        match self {
            Kind::Keystore | Kind::Backup | Kind::Vault | Kind::Migrate | Kind::Seat | Kind::Keep => true,
            Kind::Chain
            | Kind::Audit
            | Kind::Reconcile
            | Kind::Anchor
            | Kind::Fetch
            | Kind::SelfCheck
            | Kind::Archive
            | Kind::Ledger
            | Kind::Gate
            | Kind::Gas
            | Kind::Path
            | Kind::CliPath
            | Kind::Look
            | Kind::Regain
            | Kind::Peek
            | Kind::ChainCheck
            | Kind::ChainReads
            | Kind::ChainGas
            | Kind::Genesis
            | Kind::UpdateCheck
            | Kind::UpdateFetch => false,
        }
    }

    pub fn writes_local(self) -> bool {
        match self {
            Kind::Fetch | Kind::Audit | Kind::Anchor | Kind::Reconcile | Kind::Keystore | Kind::Migrate | Kind::Seat | Kind::Keep => true,
            Kind::SelfCheck
            | Kind::Archive
            | Kind::Chain
            | Kind::Ledger
            | Kind::Vault
            | Kind::Backup
            | Kind::Gate
            | Kind::Gas
            | Kind::Path
            | Kind::CliPath
            | Kind::Look
            | Kind::Regain
            | Kind::Peek
            | Kind::ChainCheck
            | Kind::ChainReads
            | Kind::ChainGas
            | Kind::Genesis
            | Kind::UpdateCheck
            | Kind::UpdateFetch => false,
        }
    }

    pub const ALL: [Kind; 27] = [
        Kind::SelfCheck,
        Kind::Archive,
        Kind::Chain,
        Kind::Reconcile,
        Kind::Audit,
        Kind::Ledger,
        Kind::Anchor,
        Kind::Keystore,
        Kind::Vault,
        Kind::Fetch,
        Kind::Backup,
        Kind::Gate,
        Kind::Gas,
        Kind::Migrate,
        Kind::Path,
        Kind::CliPath,
        Kind::Seat,
        Kind::Look,
        Kind::Regain,
        Kind::Keep,
        Kind::UpdateCheck,
        Kind::UpdateFetch,
        Kind::Peek,
        Kind::ChainCheck,
        Kind::ChainReads,
        Kind::ChainGas,
        Kind::Genesis,
    ];

    pub fn cut_when_dropped(self) -> bool {
        matches!(self, Kind::Chain | Kind::Audit | Kind::Reconcile | Kind::ChainCheck | Kind::ChainReads | Kind::ChainGas)
    }

    pub fn follows_source(self) -> bool {
        match self {
            Kind::Archive
            | Kind::Chain
            | Kind::Reconcile
            | Kind::Audit
            | Kind::Ledger
            | Kind::Gate
            | Kind::Gas
            | Kind::Migrate
            | Kind::Look => true,
            Kind::Regain | Kind::Keep | Kind::UpdateCheck | Kind::UpdateFetch => false,
            Kind::SelfCheck | Kind::Anchor | Kind::Keystore | Kind::Vault | Kind::Fetch | Kind::Backup | Kind::Path | Kind::CliPath | Kind::Seat | Kind::Peek | Kind::ChainCheck | Kind::ChainReads | Kind::ChainGas | Kind::Genesis => false,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::SelfCheck => "selfcheck",
            Kind::Archive => "archive",
            Kind::Chain => "chain",
            Kind::Reconcile => "reconcile",
            Kind::Audit => "audit",
            Kind::Ledger => "ledger",
            Kind::Anchor => "anchor",
            Kind::Keystore => "keystore",
            Kind::Vault => "vault",
            Kind::Fetch => "fetch",
            Kind::Backup => "backup",
            Kind::Gate => "gate",
            Kind::Gas => "gas",
            Kind::Migrate => "migrate",
            Kind::Path => "path",
            Kind::CliPath => "clipath",
            Kind::Seat => "seat",
            Kind::Look => "look",
            Kind::Regain => "regain",
            Kind::Keep => "keep",
            Kind::UpdateCheck => "update-check",
            Kind::UpdateFetch => "update-fetch",
            Kind::Peek => "peek",
            Kind::ChainCheck => "chain-check",
            Kind::ChainReads => "chain-reads",
            Kind::ChainGas => "chain-gas",
            Kind::Genesis => "genesis",
        }
    }

    pub fn keeps_reads(self) -> bool {
        match self {
            Kind::UpdateCheck | Kind::UpdateFetch => false,
            Kind::SelfCheck
            | Kind::Archive
            | Kind::Chain
            | Kind::Reconcile
            | Kind::Audit
            | Kind::Ledger
            | Kind::Anchor
            | Kind::Keystore
            | Kind::Vault
            | Kind::Fetch
            | Kind::Backup
            | Kind::Gate
            | Kind::Gas
            | Kind::Migrate
            | Kind::Path
            | Kind::CliPath
            | Kind::Seat
            | Kind::Look
            | Kind::Regain
            | Kind::Keep
            | Kind::Peek
            | Kind::ChainCheck
            | Kind::ChainReads
            | Kind::ChainGas
            | Kind::Genesis => true,
        }
    }

    pub fn reads_logs_by_index(self) -> bool {
        match self {
            Kind::UpdateCheck | Kind::UpdateFetch => false,
            Kind::SelfCheck
            | Kind::Archive
            | Kind::Chain
            | Kind::Reconcile
            | Kind::Audit
            | Kind::Ledger
            | Kind::Anchor
            | Kind::Keystore
            | Kind::Vault
            | Kind::Fetch
            | Kind::Backup
            | Kind::Gate
            | Kind::Gas
            | Kind::Migrate
            | Kind::Path
            | Kind::CliPath
            | Kind::Seat
            | Kind::Look
            | Kind::Regain
            | Kind::Keep
            | Kind::Peek
            | Kind::ChainCheck
            | Kind::ChainReads
            | Kind::ChainGas
            | Kind::Genesis => true,
        }
    }

    pub fn reads_nodes(self) -> bool {
        matches!(self, Kind::Chain | Kind::Audit)
    }

    pub fn keeps_notices(self) -> bool {
        false
    }

    pub fn keeper() -> Option<std::sync::Arc<dyn galeed_chain::settled::Keep>> {
        Some(crate::sendx::record::settled_keeper())
    }

    pub fn carries(self) -> bool {
        matches!(self, Kind::Gas | Kind::Anchor)
    }
}
