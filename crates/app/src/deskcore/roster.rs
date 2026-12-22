use crate::deskcore::now;
use crate::lang::{t, Key};
use crate::roster;
use crate::state::Shell;

pub fn removal_landed(s: &mut Shell) {
    match s.roster.remove_due.take() {
        Some(roster::RemoveDue::Roster { guild, listed }) => roster_remove_now(s, &guild, &listed),
        Some(roster::RemoveDue::Watch { guild, listed }) => {
            if let Some(mut d) = s.roster.draft.clone() {
                super::tenure::watch_remove_now(s, &guild, &mut d, listed);
                s.roster.draft = Some(d);
            }
        }
        None => {}
    }
}

pub fn removal_waits(s: &mut Shell, due: roster::RemoveDue) -> bool {
    let (roster::RemoveDue::Roster { guild, listed } | roster::RemoveDue::Watch { guild, listed }) = &due;
    if s.roster.logs.is_some() || !crate::complaints::removal_stands(&s.data, guild, listed, &crate::complaints::keys_here(s, listed)) {
        return false;
    }
    let reading = s.roster.remove_due.is_some();
    s.roster.remove_due = Some(due);
    if !reading {
        s.read_roster_history(true);
    }
    true
}

pub(crate) fn roster_remove_now(s: &mut Shell, g: &str, listed: &str) {
    if let Some(d) = s.roster.draft.clone() {
        match crate::desk_action::remove_listed(s, g.to_string(), d, listed.to_string()) {
            Ok((d, _)) => {
                draft_moved(s, g, &d);
                s.roster_kept = Some(d.clone());
                s.roster.draft = Some(d);
            }
            Err(e) => {
                s.fail(crate::actions::Refusal::named(e));
                return;
            }
        }
    }
    if matches!(s.nav.top(crate::state::Page::Guild), Some(crate::desk_nav::Frame::RosterMember(_))) {
        s.back();
    }
    s.toast.say(t(Key::RosterRemoved));
    crate::desk_trace::mark(galeed::marks::Feature::G1);
}

pub fn draft_moved(s: &mut Shell, guild: &str, draft: &roster::Draft) {
    if s.roster.built.is_some() {
        s.roster.built = Some(roster::build(draft, guild, s.wire.chain_id, now()));
        s.roster.estimate = None;
    }
}

pub const SECTION_PUBLISH: usize = 4;
