use crate::lang::{t, Key};
use crate::roster;
use crate::state::Shell;
use crate::tenure;
use galeed::json::Value;
use crate::ledger::Lamp;

fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}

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

const READ_SUCCESSIONS: crate::desk_task::Read = crate::desk_task::Read::Successions;

enum Press {
    Vouch { listed: String, mark: String },
    Update { listed: String, fin: String, mark: String },
    Remove(String),
    Admit(String),
}

pub fn watch_card(ui: &mut egui::Ui, s: &mut Shell, guild: &str, draft: &mut roster::Draft) {
    let mut read = false;
    let mut press: Option<Press> = None;
    let resolving = s.reading_now(READ_SUCCESSIONS);
    let rows = s.tenure.rows.clone();
    let facts_of = |r: &Value| {
        let listed = str_of(r, tenure::key::LISTED).to_string();
        let waiting = super::roster::removal_waiting(s, &listed);
        (listed, str_of(r, tenure::key::FINAL).to_string(), str_of(r, tenure::key::MARK).to_string(), waiting)
    };
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let row_of = |i: usize| {
        let r = &rows[i];
        let (listed, fin, _, waiting) = facts_of(r);
        let state = str_of(r, tenure::key::STATE).to_string();
        let pending = r.get(tenure::key::PENDING).and_then(Value::as_str).map(str::to_string);
        let moved = !fin.eq_ignore_ascii_case(&listed);
        let badge = crate::window::desk::member(crate::lang::Key::of_tenure_state(&state)).to_string();
        let open = state == tenure::STATE_OPEN && !resolving;
        let key = |on: bool, k: Key| if on { galeed_ui::own::table::Cell::Key(t(k).to_string()) } else { galeed_ui::own::table::Cell::Empty };
        vec![
            crate::window::desk::cases::party_cell(&labels, &listed),
            crate::window::desk::cases::party_cell(&labels, &fin),
            pending.as_deref().map_or_else(|| galeed_ui::own::table::Cell::Short("—".to_string()), |p| crate::window::desk::cases::party_cell(&labels, p)),
            galeed_ui::own::table::Cell::Pill(crate::window::desk::common::tone_of(if state == tenure::STATE_OPEN { Lamp::Warn } else { Lamp::Off }), badge),
            key(open, Key::TenureVouch),
            key(open && moved, Key::TenureKeep),
            key(open, if waiting { Key::PeekReading } else { Key::KitRemove }),
            key(open, Key::TenureGoAdmission),
        ]
    };
    let cols = [
        galeed_ui::own::table::Col::new(t(Key::TenureColListed)),
        galeed_ui::own::table::Col::new(t(Key::TenureColFinal)),
        galeed_ui::own::table::Col::new(t(Key::TenureColPending)),
        galeed_ui::own::table::Col::new(t(Key::ColState)),
        galeed_ui::own::table::Col::new(""),
        galeed_ui::own::table::Col::new(""),
        galeed_ui::own::table::Col::new(""),
        galeed_ui::own::table::Col::new(""),
    ];
    let empty = t(if resolving { Key::Resolving } else if s.tenure.logs.is_none() { Key::SetNotRead } else { Key::TenureWatchNone });
    let generation = crate::window::desk::common::gen_of(s, (guild, rows.len(), resolving));
    let pressed = crate::window::desk::common::section(ui, t(Key::TenureWatch), "", |ui| {
        if let Some(why) = &s.tenure.says {
            super::fault(ui, &super::refusal_sentence(&crate::actions::Refusal::named(why.clone())), "", why);
        }
        crate::window::desk::common::rows(ui, "tenure.watch", &cols, true, false, empty, generation, rows.len(), row_of).key
    });
    if let Some((i, col)) = pressed {
        let (listed, fin, mark, waiting) = facts_of(&rows[i]);
        press = match col {
            4 => Some(Press::Vouch { listed, mark }),
            5 => Some(Press::Update { listed, fin, mark }),
            6 if !waiting => Some(Press::Remove(listed)),
            7 => Some(Press::Admit(fin)),
            _ => None,
        };
    }
    if crate::window::desk::common::keys_row(ui, |ui| crate::window::desk::keys::key(ui, t(Key::GuildRead), galeed_ui::button::Role::Secondary, true).clicked()) {
        read = true;
    }
    if read {
        read_watch(s, guild, draft, true);
    }
    match press {
        Some(Press::Vouch { listed, mark }) => match crate::desk_action::vouch_listed(s, guild.to_string(), listed, mark) {
            Ok(()) => read_watch(s, guild, draft, false),
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        },
        Some(Press::Update { listed, fin, mark }) => match crate::desk_action::keep_listed(s, guild.to_string(), draft.clone(), listed, fin, mark) {
            Ok((d, true)) => {
                *draft = d;
                s.roster_kept = Some(draft.clone());
                s.toast.say(t(Key::TenureUpdated));
                read_watch(s, guild, draft, false);
            }
            Ok((_, false)) => s.fail(crate::actions::Refusal::named(tenure::NOT_LISTED.to_string())),
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        },
        Some(Press::Admit(fin)) => {
            s.admission = Default::default();
            s.admission.candidate = fin;
            s.admission_tab = 1;
            s.go(crate::state::Page::Review);
        }
        Some(Press::Remove(listed)) => {
            if !super::roster::removal_waits(s, roster::RemoveDue::Watch { guild: guild.to_string(), listed: listed.clone() }) {
                watch_remove_now(s, guild, draft, listed);
            }
        }
        None => {}
    }
}

pub fn watch_remove_now(s: &mut Shell, guild: &str, draft: &mut roster::Draft, listed: String) {
    let got = crate::desk_action::remove_listed(s, guild.to_string(), draft.clone(), listed).map(|(d, gone)| {
        *draft = d;
        gone
    });
    match got {
        Ok(true) => {
            s.roster_kept = Some(draft.clone());
            s.toast.say(t(Key::TenureRemoved));
            s.roster.section = crate::window::desk::roster::SECTION_PUBLISH;
            read_watch(s, guild, draft, false);
        }
        Ok(false) => s.fail(crate::actions::Refusal::named(tenure::NOT_LISTED.to_string())),
        Err(e) => s.fail(crate::actions::Refusal::named(e)),
    }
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
