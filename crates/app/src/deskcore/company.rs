use crate::company::self as co;
use crate::lang::{t, Key};
use crate::state::Shell;
use galeed::json::Value;
use galeed_cli::names as n;

pub fn refresh(ctx: Option<&dyn crate::work::Window>, s: &mut Shell, pressed: bool) {
    let Some(acct) = s.account() else { return };
    let (data, wire) = (s.data.clone(), s.line_first());
    let now = super::now();
    crate::desk_action::read(s, ctx, pressed, co::READ_PROGRESS, move || {
        let got = co::refresh(&data, &acct, &crate::publish::Line::Wire(&wire), wire.chain_id, now);
        Box::new(move |s: &mut Shell| s.company.read_says = got.err())
    });
}

pub fn asks_time(face: &Value) -> bool {
    face.get(n::K_REASON).and_then(Value::as_str).map(galeed_cli::codes::word_of_str) == Some(n::R_COMPANY_TIME_ASK)
}

pub fn landed(s: &mut Shell, ok: bool, face: &Value) -> bool {
    let route = face.get(n::K_ROUTE).and_then(Value::as_str).unwrap_or_default();
    if !ok && asks_time(face) {
        s.company.asking = Some(co::shorts_of(face));
        return true;
    }
    if !ok || ![n::ROUTE_EXPORT, n::ROUTE_PROPOSE, co::key::PARTS].contains(&route) {
        return false;
    }
    let word = match route {
        r if r == n::ROUTE_PROPOSE => Key::CompanyProposed,
        r if r == co::key::PARTS => Key::CompanyDrafted,
        _ => Key::CompanyExported,
    };
    s.toast.say(t(word));
    if face.get(n::K_AFTER_SEND).is_some() {
        s.fail(crate::actions::Refusal::named(co::R_AFTER_SEND.to_string()));
    }
    if face.get(n::K_WHAT).is_some() {
        s.fail(crate::actions::Refusal::named(co::R_BOOK.to_string()));
    }
    true
}
