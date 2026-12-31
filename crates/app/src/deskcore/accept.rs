use crate::state::{Shell, SEATS};
use crate::{offers, watch};

pub fn material_of(s: &Shell, i: usize) -> Option<(galeed::json::Value, Option<Vec<crate::amanah::Quote>>)> {
    let r = s.resolved.get(i)?;
    let (body, quotes) = material_raw(s, i)?;
    Some((body, frozen_quotes(&quotes.unwrap_or(galeed::json::Value::Null), r.quote_type.as_deref())))
}

pub fn material_raw(s: &Shell, i: usize) -> Option<(galeed::json::Value, Option<galeed::json::Value>)> {
    let r = s.resolved.get(i)?;
    let h = r.hit.as_ref()?;
    let body = s.all_versions().into_iter().find(|v| v.entry_id.eq_ignore_ascii_case(&h.entry_id))?.body;
    let quotes = if h.track == galeed_cli::names::TRACK_PERSONAL { body.get(crate::amanah::member::QUOTES).cloned() } else { r.covenant.clone() };
    Some((body, quotes))
}

pub(crate) fn frozen_quotes(quotes: &galeed::json::Value, quote_type: Option<&str>) -> Option<Vec<crate::amanah::Quote>> {
    quote_type.map(|ty| crate::amanah::quotes_typed(quotes, ty))
}

pub fn fees_of(s: &Shell, i: usize) -> Option<offers::Fees> {
    let seat = s.seats.get(i)?;
    Some(offers::fees(seat, s.amount_cap.get(i).cloned().flatten()))
}

pub(crate) struct OfferReading {
    pub decision: offers::Decision,
    pub contract: String,
    pub fees: offers::Fees,
    pub lapse: Option<String>,
}

pub fn seat_standard(s: &Shell, i: usize) -> bool {
    s.seats.get(i).is_some_and(|x| crate::standards::of(&x.code).is_some_and(|k| k.lapse_split && k.fits(&x.parties)))
}

pub fn frozen_lapse(s: &Shell, i: usize) -> Option<String> {
    let (body, quotes) = material_of(s, i).map(|(b, q)| (b, q.unwrap_or_default()))?;
    let seat = s.seats.get(i)?;
    let it = s.seat_items.get(i)?;
    let (chain, contract, code) = (it.chain_id, seat.venue_at(it).to_string(), it.code_hash.clone());
    let keys = crate::resolve::quote_keys_of(&body, chain, &code, it.standard);
    crate::amanah::pick(&quotes, chain, &contract, &code, &seat.token, &keys).and_then(|q| q.lapse()).map(str::to_string)
}

pub fn offer_decision(s: &Shell, i: usize) -> Option<offers::Decision> {
    offer_reading(s, i).map(|r| r.decision)
}

pub(crate) fn offer_reading(s: &Shell, i: usize) -> Option<OfferReading> {
    let (body, quotes) = material_of(s, i).map(|(b, q)| (b, q.unwrap_or_default())).unwrap_or((galeed::json::Value::Null, Vec::new()));
    let seat = s.seats.get(i)?;
    let it = s.seat_items.get(i).cloned();
    let (chain, contract, code) = it.as_ref().map_or((0, String::new(), String::new()), |x: &watch::Item| (x.chain_id, seat.venue_at(x).to_string(), x.code_hash.clone()));
    let standard = it.as_ref().is_some_and(|x| x.standard);
    let keys = crate::resolve::quote_keys_of(&body, chain, &code, standard);
    let pool = s.resolved.get(i).and_then(|r| r.hit.as_ref()).is_some_and(|h| h.track != galeed_cli::names::TRACK_PERSONAL);
    let picked = crate::amanah::pick(&quotes, chain, &contract, &code, &seat.token, &keys);
    let unoffered = s.resolved.get(i).is_some_and(|r| r.not_offered);
    let mode = if unoffered {
        galeed_cli::names::MODE_MANUAL.to_string()
    } else if pool {
        if picked.and_then(|q| q.cell(&[crate::amanah::field::AUTO_ACCEPT])).is_some_and(|v| v.trim() == "true") { galeed_cli::names::MODE_VENUE.to_string() } else { galeed_cli::names::MODE_MANUAL.to_string() }
    } else {
        crate::resolve::mode_of(&body, chain, &contract, &code, standard)
    };
    let cap = crate::resolve::cap_of(&body, chain, &contract, &code, standard);
    let open = it.as_ref().map_or(0, |x| offers::open_on_item(&s.seats, &s.seat_items, &s.seats_unread, x, seat));
    let guild_copy = s.resolved.get(i).is_some_and(|r| r.guild_copy);
    let now = s.now_on(chain);
    let clock = offers::Clock { now, block_secs: s.interval_on(chain).map(|i| i.secs) };
    let stage = crate::stage::Stage::of(seat, now);
    let not_own = s.resolved.get(i).map_or(Some(offers::SAYS_QUOTE_UNPROVEN), |r| offers::not_own(r.locked(), r.quote_type.as_deref()));
    let decision = match material_raw(s, i).map(|(_, q)| q) {
        _ if guild_copy && stage == crate::stage::Stage::Offer => offers::Decision::GuildCopy,
        Some(None) if pool && stage == crate::stage::Stage::Offer => offers::Decision::Unread,
        raw => offers::decide(seat, clock, &mode, open, cap, &offers::keys_of(&raw.flatten().unwrap_or(galeed::json::Value::Null)), chain, &contract, &code, &keys, not_own),
    };
    let fees = fees_of(s, i)?;
    let lapse = picked.and_then(|q| q.lapse()).map(crate::amanah::lapse_words);
    Some(OfferReading { decision, contract, fees, lapse })
}

pub(crate) fn auto_accept_due(decision: &offers::Decision, busy: bool, sent: bool, tried: &[(String, u64)], case: &str, seat: u64) -> bool {
    *decision == offers::Decision::SendNow && !busy && !sent && !tried.iter().any(|(c, n)| c == case && *n == seat)
}

pub(crate) fn send_accept(ctx: &dyn crate::work::Window, s: &mut Shell, seat: &watch::Seat, contract: &str, auto: bool) {
    s.accept_auto = auto;
    let wire = match crate::endpoints::press_line(&s.data, &s.account().unwrap_or_default(), s.case_chain(&seat.case_id, contract), "") {
        Ok(w) => w,
        Err(why) => {
            s.accept_failed(seat.case_id.clone(), seat.seat, crate::actions::Refusal::named(why));
            return;
        }
    };
    if crate::desk_action::signing(ctx, s, crate::work::Signing::AcceptSeat { wire, contract: contract.to_string(), case_id: seat.case_id.clone(), seat: seat.seat, auto }) {
        s.accepting = Some((seat.case_id.clone(), seat.seat));
    }
    crate::desk_trace::mark(galeed::marks::Feature::J6);
}

pub(crate) fn try_again(s: &mut Shell) {
    s.accept_tried.clear();
    s.accept_unsent.clear();
}

pub(crate) fn why_unsent<'a>(s: &'a Shell, seat: &watch::Seat) -> Option<&'a crate::actions::Refusal> {
    s.accept_unsent.iter().find(|(c, n, _)| *c == seat.case_id && *n == seat.seat).map(|(_, _, why)| why)
}

fn rows_read(s: &Shell) -> (u64, usize, usize, usize) {
    (s.rows_gen(), s.seats.len(), s.accept_tried.len(), s.accept_sent.len())
}

pub(crate) fn accept_waiting(s: &mut Shell, wake: Option<&dyn crate::work::Window>) -> bool {
    if s.seat != SEATS[0] || s.locked() || s.seats.is_empty() || s.accepting.is_some() || s.worker.busy() || s.bg.offers_seen == Some(rows_read(s)) {
        return false;
    }
    if s.grey().is_some() || !s.accept_sent.is_empty() {
        return false;
    }
    let waiting = (0..s.seats.len()).find_map(|i| {
        let seat = &s.seats[i];
        if crate::deskcore::cases::kept_at(s, i) {
            return None;
        }
        if crate::stage::Stage::of(seat, s.now_on(s.seat_items.get(i).map_or(0, |it| it.chain_id))) != crate::stage::Stage::Offer {
            return None;
        }
        let r = offer_reading(s, i)?;
        let key = crate::verdict::Pick::of(seat, s.seat_items.get(i)).key();
        auto_accept_due(&r.decision, false, false, &s.accept_tried, &key, seat.seat).then(|| (seat.clone(), r.contract, key))
    });
    let Some((seat, contract, key)) = waiting else {
        s.bg.offers_seen = Some(rows_read(s));
        return false;
    };
    s.accept_tried.push((key, seat.seat));
    send_accept(wake.unwrap_or(&crate::work::NoWindow), s, &seat, &contract, true);
    true
}
