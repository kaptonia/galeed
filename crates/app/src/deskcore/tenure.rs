use crate::lang::{t, Key};
use crate::roster;
use crate::state::Shell;
use crate::tenure;

pub fn read_watch(s: &mut Shell, guild: &str, draft: &roster::Draft, pressed: bool) {
    let w = s.line_first();
    let (judges, g, data) = (draft.judges.clone(), guild.to_string(), s.data.clone());
    crate::desk_action::read(s, None, pressed, READ_SUCCESSIONS, move || {
        let got = crate::moves::successions_kept(&data, &g, &crate::publish::Line::Wire(&w), w.chain_id, &w.registry, &judges);
        let seen: Vec<roster::Seen> = match (&got, crate::publish::Line::Wire(&w).open(w.chain_id)) {
            (Ok(logs), Ok((net, eps))) => {
                let ats: Vec<String> = judges.iter().map(|j| galeed_roster::resolve_identity(logs, &roster::written_address(&j.addr)).final_addr).collect();
                let codes = galeed_cli::v4::codes_of(Some((&net, &eps)), w.chain_id, &ats);
                judges.iter().zip(codes).map(|(j, code)| roster::seen_of(logs, &j.addr, code)).collect()
            }
            (Ok(logs), Err(_)) => judges.iter().map(|j| roster::seen_of(logs, &j.addr, galeed_cli::v4::CodeState::Unread)).collect(),
            _ => Vec::new(),
        };
        Box::new(move |s: &mut Shell| {
            let data = s.data.clone();
            if s.tenure.land(&data, &g, &judges, got).is_ok() {
                s.tenure.seen = seen;
            }
        })
    });
}

pub(crate) fn read_own(s: &mut Shell, at: &str, pressed: bool) {
    let (w, at) = (s.line_first(), at.to_string());
    crate::desk_action::read(s, None, pressed, crate::desk_task::Read::OwnRecord, move || {
        let got = crate::roster::record_of(&w, &at);
        Box::new(move |s: &mut Shell| match got {
            Ok(l) => s.tenure.own = Some(l),
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        })
    });
}

pub(crate) const READ_SUCCESSIONS: crate::desk_task::Read = crate::desk_task::Read::Successions;

pub fn watch_remove_now(s: &mut Shell, guild: &str, draft: &mut roster::Draft, listed: String) {
    let got = crate::desk_action::remove_listed(s, guild.to_string(), draft.clone(), listed).map(|(d, gone)| {
        *draft = d;
        gone
    });
    match got {
        Ok(true) => {
            s.roster_kept = Some(draft.clone());
            s.toast.say(t(Key::TenureRemoved));
            s.roster.section = crate::deskcore::roster::SECTION_PUBLISH;
            read_watch(s, guild, draft, false);
        }
        Ok(false) => s.fail(crate::actions::Refusal::named(tenure::NOT_LISTED.to_string())),
        Err(e) => s.fail(crate::actions::Refusal::named(e)),
    }
}
