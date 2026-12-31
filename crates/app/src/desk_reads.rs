use crate::state::Page;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    Ledger,
    Verifier,
    Roster,
    Studio,
    Papers,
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
        Cause::Watched(Watch::Papers),
    ];
    fn stales(self) -> &'static [Reading] {
        match self {
            Cause::EnteredLedger | Cause::Landed => &[Reading::Ledger],
            Cause::EnteredVerifier | Cause::Wrote => &[Reading::Verifier],
            Cause::EnteredRoster => &[Reading::Roster],
            Cause::Watched(Watch::Papers) => &[Reading::Verifier, Reading::Roster, Reading::Papers],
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
    Papers,
}

impl crate::reads::Watched for Watch {
    const ALL: &'static [Watch] = &[Watch::Papers];
    fn path(self, papers: &std::path::Path) -> std::path::PathBuf {
        papers.to_path_buf()
    }
    fn stamp(self, papers: &std::path::Path) -> Option<crate::reads::Stamp> {
        use std::hash::{Hash, Hasher};
        let mut files: Vec<(String, u64, Option<std::time::SystemTime>)> = galeed_store::local::list(papers)
            .ok()?
            .into_iter()
            .filter(|c| !c.dir)
            .map(|c| {
                let p = papers.join(&c.name);
                (c.name, galeed_store::local::len(&p).unwrap_or(0), galeed_store::local::modified(&p).ok())
            })
            .collect();
        files.sort();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        files.hash(&mut h);
        Some(crate::reads::Stamp { len: h.finish(), modified: files.iter().filter_map(|(_, _, at)| *at).max() })
    }
}
