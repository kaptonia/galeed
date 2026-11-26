use crate::state::Page;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    Ledger,
    Verifier,
    Roster,
    Studio,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    EnteredLedger,
    EnteredVerifier,
    EnteredRoster,
    EnteredStudio,
    Who,
    Landed,
    Wrote,
    Watched(Watch),
}

impl crate::reads::Cause for Cause {
    type Reading = Reading;
    const ALL: &'static [Cause] = &[
        Cause::EnteredLedger,
        Cause::EnteredVerifier,
        Cause::EnteredRoster,
        Cause::EnteredStudio,
        Cause::Who,
        Cause::Landed,
        Cause::Wrote,
        Cause::Watched(Watch::RosterDraft),
        Cause::Watched(Watch::RosterBook),
    ];
    fn stales(self) -> &'static [Reading] {
        match self {
            Cause::EnteredLedger | Cause::Landed => &[Reading::Ledger],
            Cause::EnteredVerifier | Cause::Wrote => &[Reading::Verifier],
            Cause::EnteredRoster | Cause::Watched(_) => &[Reading::Roster],
            Cause::EnteredStudio => &[Reading::Studio],
            Cause::Who => &[Reading::Ledger, Reading::Verifier, Reading::Roster],
        }
    }
}

pub fn entered(page: Page, seat: &str) -> Option<Cause> {
    use crate::state::SEATS;
    match page {
        Page::Ledger => Some(Cause::EnteredLedger),
        Page::Studio | Page::Guild | Page::Review | Page::Stats | Page::Cases | Page::Home if seat == SEATS[1] => Some(Cause::EnteredRoster),
        Page::Studio => Some(Cause::EnteredStudio),
        Page::Home | Page::Tasks | Page::Pass | Page::Report | Page::Subs | Page::Settings if seat == SEATS[2] => Some(Cause::EnteredVerifier),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Watch {
    RosterDraft,
    RosterBook,
}

impl crate::reads::Watched for Watch {
    const ALL: &'static [Watch] = &[Watch::RosterDraft, Watch::RosterBook];
    fn path(self, papers: &std::path::Path) -> std::path::PathBuf {
        match self {
            Watch::RosterDraft => papers.join(crate::roster::DRAFT_FILE),
            Watch::RosterBook => papers.join(galeed_store::places::fixed::ROSTER_BOOK),
        }
    }
    fn stamp(self, papers: &std::path::Path) -> Option<crate::reads::Stamp> {
        let p = self.path(papers);
        galeed_store::local::is_file(&p).then(|| crate::reads::Stamp { len: galeed_store::local::len(&p).unwrap_or(0), modified: galeed_store::local::modified(&p).ok() })
    }
}
