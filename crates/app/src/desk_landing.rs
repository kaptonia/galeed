use crate::desk_task::{Kind, Read};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Back {
    Asker,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnOk {
    Toast,
    Quiet,
    Back(Back),
    Own,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnErr {
    Said,
    Back(Back),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    Nothing,
    Reread,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Landing {
    pub kind: Kind,
    pub ok: OnOk,
    pub err: OnErr,
    pub then: Then,
}

const fn job(kind: Kind, ok: OnOk, err: OnErr) -> Landing {
    Landing { kind, ok, err, then: Then::Reread }
}

#[cfg(test)]
const ASKER: OnOk = OnOk::Back(Back::Asker);
#[cfg(test)]
const BACK: OnErr = OnErr::Back(Back::Asker);
const TOAST: OnOk = OnOk::Toast;
const QUIET: OnOk = OnOk::Quiet;
const SAID: OnErr = OnErr::Said;

pub const fn of(k: Kind) -> Landing {
    match k {
        Kind::Signed => job(k, TOAST, SAID),
        Kind::Desk => job(k, TOAST, SAID),
        Kind::LongRead => job(k, QUIET, SAID),
        Kind::Read(r) => read(r),
        Kind::Audit => own(k),
        Kind::Path => own(k),
        Kind::Drain => own(k),
    }
}

const fn own(kind: Kind) -> Landing {
    Landing { kind, ok: OnOk::Own, err: SAID, then: Then::Nothing }
}

const fn read(r: Read) -> Landing {
    let k = Kind::Read(r);
    match r {
        Read::ArchiveRestore
        | Read::ArchiveExport
        | Read::HandOver
        | Read::CompanySave
        | Read::RegistrySave
        | Read::NotifySend
        | Read::SilenceDeliver
        | Read::TokenAdd
        | Read::ExitRetrieve
        | Read::DutyUncommitted
        | Read::DutyChainTime
        | Read::DutyProfiles
        | Read::DutySubscriptions
        | Read::DutyServed
        | Read::EngagedCheck
        | Read::Wallet
        | Read::RosterHistory
        | Read::RosterMembers
        | Read::NameCard
        | Read::GuildCard
        | Read::GuildFollow
        | Read::CardLookup
        | Read::SeatStatus
        | Read::KitsKeep
        | Read::DropKind
        | Read::CaseChain
        | Read::Stuck
        | Read::RosterEstimate
        | Read::EngageEstimate
        | Read::LedgerBare
        | Read::Submissions
        | Read::CommittedAll
        | Read::Successions
        | Read::SweepFigures
        | Read::SignFigures
        | Read::MovedOn
        | Read::Admission
        | Read::SubsChain
        | Read::ComplaintSix
        | Read::ComplaintCompare
        | Read::Guild
        | Read::GuildFigures
        | Read::GuildDraw
        | Read::NewCases
        | Read::GuildCase
        | Read::QuoteType
        | Read::VenueCode
        | Read::NoteExport
        | Read::AuditInput
        | Read::VerdictExport
        | Read::KitFetch
        | Read::ArchiveAudit
        | Read::ReportPair
        | Read::RefusalPair
        | Read::InboxScan
        | Read::ReferralList
        | Read::PayoutCases
        | Read::PayoutVerify
        | Read::PayoutCode
        | Read::ReferralEstimate
        | Read::SplitEstimate
        | Read::SplitStandard
        | Read::WalletGoes
        | Read::Outcome
        | Read::PanelPaper
        | Read::PackArrival
        | Read::PanelPool
        | Read::PanelLanded
        | Read::NetCheck
        | Read::TokenFill
        | Read::CompanyProgress
        | Read::DeskSubsChain
        | Read::DeskTracksCheck
        | Read::DispatchPointer
        | Read::DispatchServing
        | Read::Watch
        | Read::Ledger
        | Read::VerifierBooks
        | Read::RosterBook
        | Read::ChainAlign
        | Read::CarryPlan
        | Read::WalletGas
        | Read::CarryNeed
        | Read::DraftCarry
        | Read::TokenList
        | Read::Bridge
        | Read::BridgeTrial
        | Read::EthSendTrial
        | Read::RotateCost
        | Read::CasePost
        | Read::CasePostSend => own(k),
    }
}

pub fn table() -> Vec<Landing> {
    Kind::all().into_iter().map(of).collect()
}

pub fn goes_back(k: Kind, back: Back) -> bool {
    of(k).err == OnErr::Back(back)
}

pub fn rereads(k: Kind) -> bool {
    of(k).then == Then::Reread
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_one_row_naming_it() {
        let t = table();
        assert_eq!(t.len(), Kind::all().len());
        for (r, k) in t.iter().zip(Kind::all()) {
            assert_eq!(r.kind, k);
        }
    }

    #[test]
    fn what_goes_back_on_failure_went_back_on_success() {
        for r in table() {
            if r.err == BACK {
                assert_eq!(r.ok, ASKER, "{:?}", r.kind);
            }
        }
    }
}
