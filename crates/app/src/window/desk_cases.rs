use galeed_ui::mark::Mark;
use galeed_ui::own::table::{Cell, Col};
use crate::lang::{t, fill1, Key};
use crate::desk_nav::Frame;
use crate::state::{Page, Shell};
use crate::{dispatching, offers, watch};

pub fn show(ui: &mut egui::Ui, s: &mut Shell) {
    if s.draft.is_none() {
        s.read_studio();
    }
    match s.nav.top(Page::Cases).cloned() {
        Some(Frame::Case(key)) => return case_detail(ui, s, &key),
        Some(Frame::CaseLocked(key)) => return crate::window::desk::covpages::case_locked(ui, s, &key),
        Some(Frame::CaseReader(key)) => return crate::window::desk::reader::reader(ui, s, &key),
        Some(Frame::QuoteOf(which)) => return crate::window::desk::covpages::quote(ui, s, &which),
        Some(Frame::DispatchDraft(key)) => return dispatch_page(ui, s, &key),
        _ => {}
    }
    let counts: Vec<Option<usize>> = (0..FILTERS.len()).map(|f| Some(s.seats.iter().filter(|x| filter_of(x) == f).count())).collect();
    let labels: Vec<&str> = FILTERS.iter().map(|k| t(*k)).collect();
    let at = s.cases_filter.min(FILTERS.len() - 1);
    if let Some(i) = super::toolbar_segment(s, &labels, &counts, at) {
        s.cases_filter = i;
    }
    let expired = crate::window::desk::seats::batch(s).len();
    let settle = fill1(Key::CasesSettle, &(expired).to_string());
    let mut keys = vec![(t(Key::GuildRefresh), galeed_ui::button::Role::Secondary)];
    if expired > 0 {
        keys.push((settle.as_str(), galeed_ui::button::Role::Guide));
    }
    match super::head_as(ui, s, &keys) {
        Some(0) => {
            s.accept_tried.clear();
            read_chain_then(s, Some(ui.ctx()), true, None)
        }
        Some(1) => crate::window::desk::seats::open_batch(ui.ctx(), s),
        _ => {}
    }
    crate::window::desk::seats::batch_confirm(ui.ctx(), s);
    if super::versions_or_say(ui, s).is_none() {
        return;
    }
    say_chain(ui, s);
    if no_ledger_banner(ui, s) {
        return;
    }
    if s.cases_unqueried > 0 {
        crate::window::desk::common::fault_line(ui, &fill1(Key::QualityUnqueried, &s.cases_unqueried.to_string()));
    }
    let zone = s.zone();
    let (from, to) = super::search_row(ui, zone, "cases.search", &mut s.cases_search, t(Key::CasesSearch));
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let (labels, labels_bad) = match party_labels(s) {
        Ok(l) => (l, None),
        Err(e) => (Vec::new(), Some(e)),
    };
    let at: Vec<super::OnChain> = (0..s.seats.len()).map(|i| case_at(s, i)).collect();
    let mut rows: Vec<usize> = (0..s.seats.len())
        .filter(|i| filter_of(&s.seats[*i]) == s.cases_filter)
        .filter(|i| {
            crate::sift::held(zone, || hay_of(&labels, &s.seats[*i], s.seat_items.get(*i)), at[*i].secs(), &s.cases_search, &from, &to)
        })
        .collect();
    if let Some(e) = &labels_bad {
        super::fault(ui, &super::refusal_sentence(&crate::actions::Refusal::named(e.clone())), "", e);
    }
    let ended = s.cases_filter == 2;
    let total = rows.len();
    if ended {
        rows.truncate(galeed_ui::own::more::shown(ui, ENDED_MORE, total, ENDED_FIRST));
    }
    let cols = [Col::new(t(Key::ColParties)), Col::new(t(Key::ColOnChain)), Col::new(t(Key::DispatchDeadlineAt)), Col::new(t(Key::ColAmount)), Col::new(t(Key::ColState))];
    let row_of = |i: usize| {
        let x = &s.seats[i];
        let mark = if x.disputed() { Mark::Warn } else if galeed_venue::seat::is_final(&x.state_name) { Mark::Todo } else { Mark::Ok };
        let state = state_word(x, s.now_on(s.seat_items.get(i).map_or(0, |it| it.chain_id)));
        let deadline = if x.window_end == 0 { "—".to_string() } else { s.time_text(x.window_end) };
        vec![Cell::Text(parties_line(&labels, x)), Cell::Mono(super::chain_at(zone, at[i])), Cell::Mono(deadline), { let a = amount_line(s, x); Cell::Money(a.shown, a.whole) }, crate::window::desk::common::pill(mark, state), Cell::Empty]
    };
    let empty = if s.cases_read { t(Key::CasesTableNone) } else { t(Key::U4ChainUnread) };
    let list = galeed_ui::own::table::List { cols: &cols, head: true, clickable: true, empty, wide: false, generation: s.rows_gen() ^ (rows.len() as u64) };
    if let Some(k) = galeed_ui::own::table::list(ui, "cases.table", list, rows.len(), |k| row_of(rows[k])).row {
        open_case(s, rows[k]);
        return;
    }
    if ended {
        let left = galeed_ui::own::more::left(ui, ENDED_MORE, total, ENDED_FIRST);
        galeed_ui::own::more::foot(ui, ENDED_MORE, total, ENDED_FIRST, crate::window::desk::common::PAST_STEP, &fill1(Key::MoreLeft, &left.to_string()), t(Key::MoreLoad));
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::seats::stamp_read_card(ui, s);
    let unread = unread_places(&s.watch_rows);
    if !unread.is_empty() {
        super::fault(ui, t(Key::CasesChainUnread), "", &crate::lang::with_detail(crate::publish::CHAIN_UNREAD, unread.join(", ")));
    }
    let cap_unread: Vec<&str> = s.watch_rows.iter().filter(|r| r.says == crate::publish::CAP_UNREAD).map(|r| r.about.as_str()).collect();
    if !cap_unread.is_empty() {
        super::fault(ui, t(Key::CasesCapUnread), "", &crate::lang::with_detail(crate::publish::CAP_UNREAD, cap_unread.join(", ")));
    }
    let rows = s.subscription_rows();
    let raw: Vec<(&str, galeed_ui::kv::Val)> = rows
        .iter()
        .map(|r| (t(if r.standard { Key::StudioItemCodeHash } else { Key::StudioItemContract }), galeed_ui::kv::Val::mono(r.key.clone())))
        .collect();
    let can_label = s.key().is_some() && labels_bad.is_none();
    let mut name_it: Option<String> = None;
    crate::window::desk::common::section(ui, &fill1(Key::CasesSubscriptions, &(rows.len()).to_string()), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            if rows.is_empty() {
                fm.row_with(ui, None, t(Key::CasesSubscriptionsNone), "", galeed_ui::card::Value::None, |_| {});
            }
            for r in &rows {
                let words = venue_tracks(r);
                let name = crate::venues::name_of(&labels, r.chain_id, &r.key);
                if fm.row_with(ui, None, &name, "", galeed_ui::card::Value::Text(&words), |_| {}).clicked() && can_label {
                    name_it = Some(r.key.clone());
                }
            }
            if !rows.is_empty() {
                crate::window::common::details_row(ui, fm, "cases.subscriptions.raw", &raw);
            }
        });
    });
    if let Some(who) = name_it {
        let known = noted(&labels, &who).unwrap_or_default();
        s.case_label = Some((who, known));
    }
    label_sheet(ui.ctx(), s, &labels);
}

pub fn venue_tracks(r: &crate::watch::VenueRow) -> String {
    let mut parts = vec![t(if r.standard { Key::StudioItemStandard } else { Key::StudioItemAddress }).to_string()];
    if r.personal {
        parts.push(t(Key::CasesTrackPersonal).to_string());
    }
    match r.guilds {
        0 => {}
        1 => parts.push(t(Key::CasesTrackGuild).to_string()),
        n => parts.push(fill1(Key::CasesTrackGuildN, &n.to_string())),
    }
    if r.left {
        parts.push(t(Key::CasesTrackLeft).to_string());
    }
    parts.join(" · ")
}

pub fn amount_line(s: &Shell, x: &watch::Seat) -> galeed_ui::layer::Amount {
    match x.amount.value() {
        Some(_) => crate::money::amount(&s.token_rows, &x.token, &x.amount),
        None => galeed_ui::layer::Amount::new("—", "—"),
    }
}

const ENDED_MORE: &str = "cases.ended";
const ENDED_FIRST: usize = crate::window::desk::common::PAST_FIRST;

const FILTERS: [Key; 3] = [Key::WatchGroupOffers, Key::GuildColInFlight, Key::CasesFilterEnded];

fn filter_of(x: &watch::Seat) -> usize {
    if galeed_venue::seat::is_final(&x.state_name) {
        2
    } else if x.accepted == 0 {
        0
    } else {
        1
    }
}

pub fn hay_of<'a>(labels: &'a [(String, String)], x: &watch::Seat, item: Option<&watch::Item>) -> crate::sift::Hay<'a> {
    let hay = x.parties.iter().fold(crate::sift::Hay::of(labels).full(&x.case_id), |hay, a| hay.full(a));
    let hay = item.map(|i| x.venue_at(i)).into_iter().fold(hay, |hay, v| hay.full(&v));
    hay.shown(x.parties.iter().map(|a| party_name(labels, a))).shown([parties_line(labels, x)])
}

fn seat_index(s: &Shell, x: &watch::Seat) -> Option<usize> {
    s.seats.iter().position(|y| y.case_id.eq_ignore_ascii_case(&x.case_id) && y.seat == x.seat)
}

fn venue_key(s: &Shell, i: usize) -> Option<(u64, String)> {
    let item = s.seat_items.get(i)?;
    Some((item.chain_id, s.seats.get(i)?.venue_at(item).to_ascii_lowercase()))
}

pub fn quote_seen(s: &Shell, x: &watch::Seat) -> Option<String> {
    let i = seat_index(s, x)?;
    if let Some(q) = x.quote.clone().or_else(|| s.resolved.get(i).and_then(|r| r.quote_type.clone())) {
        return Some(q);
    }
    let k = venue_key(s, i)?;
    s.quote_types.iter().find(|(x, _)| *x == k).and_then(|(_, r)| r.clone().ok())
}

pub fn want_quote(ctx: &egui::Context, s: &mut Shell, i: usize) {
    let Some(x) = s.seats.get(i).cloned() else { return };
    let Some(k) = venue_key(s, i) else { return };
    if quote_seen(s, &x).is_some() || s.quote_types.iter().any(|(y, _)| *y == k) || s.reading_now(crate::desk_task::Read::QuoteType) {
        return;
    }
    let (addr, data) = (s.account().unwrap_or_default(), s.data.clone());
    crate::desk_action::read(s, Some(ctx), false, crate::desk_task::Read::QuoteType, move || {
        let got = crate::publish::read_type_strings(&crate::endpoints::read_line(&data, &addr, k.0), &k.1).map(|(qt, _)| qt);
        Box::new(move |s: &mut Shell| {
            if let Ok(q) = &got {
                for j in 0..s.seats.len() {
                    if venue_key(s, j).as_ref() == Some(&k) {
                        s.seats[j].quote = Some(q.clone());
                    }
                }
            }
            s.quote_types.retain(|(y, _)| *y != k);
            s.quote_types.push((k, got));
        })
    });
}

pub fn parties_line(labels: &[(String, String)], x: &watch::Seat) -> String {
    if let Some(note) = noted(labels, &x.case_id) {
        return note;
    }
    if let Some(roles) = crate::seat_desk::party_roles(x.quote.as_deref(), &x.parties) {
        let two: Vec<String> = roles.iter().filter(|(r, _)| matches!(r, crate::seat_desk::PartyRole::BuyerKey | crate::seat_desk::PartyRole::SellerKey)).map(|(_, a)| party_name(labels, a)).collect();
        return two.join(" × ");
    }
    let mut seen: Vec<String> = Vec::new();
    for a in &x.parties {
        let a = crate::roster::written_address(a);
        if !seen.contains(&a) {
            seen.push(a);
        }
    }
    if seen.is_empty() {
        return crate::window::desk::rail::short(&x.case_id);
    }
    seen.iter().map(|a| party_name(labels, a)).collect::<Vec<_>>().join(" × ")
}

pub fn venue_word(s: &Shell, chain: u64, key: &str) -> String {
    crate::venues::name_of(&party_labels(s).unwrap_or_default(), chain, key)
}

pub fn venue_named(s: &Shell, chain: u64, key: &str) -> Option<String> {
    crate::venues::named(&party_labels(s).unwrap_or_default(), chain, key)
}

pub fn chain_named(s: &Shell, chain: u64) -> String {
    let acct = s.account().unwrap_or_default();
    crate::kept::held(crate::endpoints::CHAINS_HELD[2], &format!("{acct}:{chain}"), || crate::own::chain_word(&s.data, &acct, chain))
}

pub fn venue_titled(s: &Shell, chain: u64, key: &str) -> String {
    let acct = s.account().unwrap_or_default();
    let home = crate::kept::held(crate::endpoints::CHAINS_HELD[3], &acct, || crate::endpoints::home_chains(&s.data, &acct).unwrap_or_default());
    crate::venues::on_chain(venue_word(s, chain, key), &home, || chain_named(s, chain))
}

pub fn venue_of_quote_key(s: &Shell, key: &str) -> String {
    crate::venues::key_parts(key).map(|(chain, v)| venue_titled(s, chain, v)).unwrap_or_default()
}

pub fn noted(labels: &[(String, String)], case_id: &str) -> Option<String> {
    let k = crate::roster::written_address(case_id);
    labels.iter().find(|(a, _)| *a == k).map(|(_, l)| l.clone())
}

pub fn party_name(labels: &[(String, String)], addr: &str) -> String {
    let a = crate::roster::written_address(addr);
    labels.iter().find(|(k, _)| *k == a).map(|(_, l)| l.clone()).unwrap_or_else(|| crate::window::desk::rail::short(addr))
}

pub fn party_cell(labels: &[(String, String)], addr: &str) -> galeed_ui::own::table::Cell {
    let a = crate::roster::written_address(addr);
    match labels.iter().find(|(k, _)| *k == a) {
        Some((_, l)) => galeed_ui::own::table::Cell::Text(l.clone()),
        None => galeed_ui::own::table::Cell::Short(crate::window::desk::rail::short(addr)),
    }
}

pub fn party_labels(s: &Shell) -> Result<Vec<(String, String)>, String> {
    match s.account() {
        Some(me) => crate::roster::labels_now(&s.data, &me).map(|l| l.to_vec()),
        None => Ok(Vec::new()),
    }
}

pub fn state_word(x: &watch::Seat, now: crate::chaintime::ChainNow) -> String {
    if x.state_name == galeed_venue::seat::STATES[3] && crate::seat_desk::declines(x) {
        return t(Key::ResignRefused).to_string();
    }
    if crate::seat_desk::window_passed(x, now) {
        return t(Key::BoardExpiresPast).to_string();
    }
    state_word_of(&x.state_name)
}

pub fn state_word_of(name: &str) -> String {
    super::said_in(Key::of_seat_state(name), name)
}

pub fn open_case(s: &mut Shell, i: usize) {
    let Some(x) = s.seats.get(i) else { return };
    let key = crate::verdict::Pick::of(x, s.seat_items.get(i)).key();
    if s.page != Page::Cases {
        s.go(Page::Cases);
    }
    s.case_confirm = None;
    s.push(Frame::Case(key));
}

fn case_detail(ui: &mut egui::Ui, s: &mut Shell, key: &str) {
    let Some(i) = (0..s.seats.len()).find(|i| crate::verdict::Pick::of(&s.seats[*i], s.seat_items.get(*i)).key() == key) else {
        let reading = s.reading_now(READ_CHAIN) || !s.cases_read;
        kit_empty(ui, t(if reading { Key::PeekReading } else { Key::CasesDetailGone }));
        return;
    };
    let x = s.seats[i].clone();
    let (labels, labels_bad) = match party_labels(s) {
        Ok(l) => (l, None),
        Err(e) => (Vec::new(), Some(e)),
    };
    let fin = galeed_venue::seat::is_final(&x.state_name);
    let offer = x.accepted == 0 && !fin;
    let disputed = !offer && !fin && x.disputed();
    let state_tone = if disputed { galeed_ui::palette::Tone::Warn } else if fin { galeed_ui::palette::Tone::Grey } else { galeed_ui::palette::Tone::Ok };
    let now = s.now_on(s.seat_items.get(i).map_or(0, |it| it.chain_id));
    let open_window = offers::countdown(x.window_end, now).is_some_and(|l| l > 0 && !fin);
    let window = (x.window_end != 0).then(|| crate::lang::with_detail(t(Key::CasesDetailWindow), s.time_text(x.window_end)));
    let pill = match (offer && open_window, &window) {
        (true, Some(w)) => w.clone(),
        _ => state_word(&x, now),
    };
    let hero_sub = crate::lang::fill1(Key::CasesDetailSeatN, &(x.seat as usize).to_string());
    let mut pills = vec![galeed_ui::card::HeroPill { words: pill.to_string(), tone: state_tone, live: false }];
    if let Some(word) = chain_pill(s, i) {
        pills.insert(0, galeed_ui::card::HeroPill { words: word, tone: galeed_ui::palette::Tone::Grey, live: false });
    }
    want_quote(ui.ctx(), s, i);
    galeed_ui::card::hero(ui, &parties_line(&labels, &x), &hero_sub, false, &pills);
    let here = crate::window::desk::chat::Here { key: key.to_string(), chain: s.seat_items.get(i).map_or(0, |it| it.chain_id), venue: crate::verdict::Pick::of(&x, s.seat_items.get(i)).at.to_ascii_lowercase(), case: x.case_id.clone(), seat: x.seat };
    let (unread, muted) = crate::window::desk::chat::unread_of(s, key);
    let words = crate::window::desk::store::tab_words(s, key);
    let labels_tabs: Vec<&str> = words.iter().map(String::as_str).collect();
    if let Some(tab) = crate::window::chatcard::tabs_with_unread(ui, &format!("case-tabs-{key}"), &labels_tabs, s.post.tab(key) as usize, unread, muted) {
        s.post.set_tab(key, tab as u8);
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let parties = parties_line(&labels, &x);
    if s.post.tab(key) == crate::window::desk::store::tab_at(Key::MsgTab) {
        crate::window::desk::chat::messages(ui, s, &here);
        let me = crate::window::desk::chat::owner(s).unwrap_or_default();
        crate::window::desk::store::sheets(ui, s, &here, &me);
        label_sheet(ui.ctx(), s, &labels);
        return;
    }
    if s.post.tab(key) == crate::window::desk::store::tab_at(Key::VerdictTabEvidence) {
        crate::window::desk::store::tab(ui, s, &here, &parties);
        return;
    }
    if let Some(me) = crate::window::desk::chat::owner(s) {
        crate::window::desk::store::load(s, &here, &me);
    }
    if let Some(e) = &labels_bad {
        super::fault(ui, &super::refusal_sentence(&crate::actions::Refusal::named(e.clone())), "", e);
    }
    let reading = if offer { offer_reading(s, i) } else { None };
    let accept = reading.as_ref().map(|r| (r.decision.button_on(), r.contract.clone()));
    let stamp = crate::window::desk::seats::stampable(s).into_iter().find(|y| y.case_id == x.case_id && y.seat == x.seat);
    let close = stamp.clone().filter(|st| !st.self_harm);
    let lapse = stamp.filter(|st| disputed && st.self_harm);
    let can_exit = crate::window::desk::seats::venue_form_of(&x, s.seat_items.get(i).map_or("", |it| it.track.as_str())).is_some();
    let ruling = crate::window::desk::verdicts::to_rule(s, i, &x);
    let busy = s.worker.busy() || s.accepting.is_some();
    let sent = s.accept_sent.iter().any(|(c, n, _)| *c == x.case_id && *n == x.seat);
    let (glyph, tint, title) = if offer && sent {
        (galeed_ui::icons::Glyph::Inbox, galeed_ui::card::Tint::Blue, t(Key::CasesAcceptSent).to_string())
    } else if offer {
        (galeed_ui::icons::Glyph::Inbox, galeed_ui::card::Tint::Blue, t(Key::WatchGroupOffers).to_string())
    } else if disputed {
        (galeed_ui::icons::Glyph::Warn, galeed_ui::card::Tint::Warn, state_word(&x, now))
    } else if fin {
        (galeed_ui::icons::Glyph::Check, galeed_ui::card::Tint::Blue, state_word(&x, now))
    } else {
        (galeed_ui::icons::Glyph::Folder, galeed_ui::card::Tint::Ok, t(Key::GuildColInFlight).to_string())
    };
    let sub = window.clone().unwrap_or_default();
    let venue_words = s.seat_items.get(i).map_or_else(|| "—".to_string(), |it| {
        let kind = t(if it.standard { Key::StudioItemStandard } else { Key::StudioItemAddress });
        let track = t(if it.track == galeed_cli::names::TRACK_PERSONAL { Key::CasesTrackPersonal } else { Key::CasesTrackGuild });
        format!("{kind} · {track}")
    });
    let amount = amount_line(s, &x).whole;
    let named = |a: &str| labels.iter().find(|(k, _)| *k == crate::roster::written_address(a)).map(|(_, l)| l.clone()).filter(|l| !l.is_empty()).unwrap_or_else(|| crate::window::desk::chat::short(a));
    let quote = quote_seen(s, &x);
    let two_parties: [(&str, String); 2] = match crate::seat_desk::party_roles(quote.as_deref(), &x.parties) {
        Some(roles) => {
            let pick = |want: crate::seat_desk::PartyRole| roles.iter().find(|(r, _)| *r == want).map_or_else(|| "\u{2014}".to_string(), |(_, a)| named(a));
            [(t(Key::RoleBuyer), pick(crate::seat_desk::PartyRole::BuyerKey)), (t(Key::RoleSeller), pick(crate::seat_desk::PartyRole::SellerKey))]
        }
        None => {
            let mut seen: Vec<String> = Vec::new();
            for a in &x.parties {
                let w = crate::roster::written_address(a);
                if !seen.contains(&w) {
                    seen.push(w);
                }
            }
            let at = |n: usize| x.parties.iter().find(|a| seen.get(n).is_some_and(|w| *w == crate::roster::written_address(a))).map_or_else(|| "\u{2014}".to_string(), |a| named(a));
            [(t(Key::ColParties), at(0)), (t(Key::ColParties), at(1))]
        }
    };
    let grey = crate::window::desk::verdicts::not_to_rule(s, i, &x).map(|k| t(k).to_string()).unwrap_or_default();
    let hit = galeed_ui::card::form(ui, |ui, fm| {
        let hit = fm.summary(ui, glyph, tint, &title, None, &sub, |ui| {
            let mut hit = None;
            if fin {
                if x.state_name == galeed_venue::seat::STATES[3] && crate::window::desk::keys::key(ui, t(Key::CasesDetailNote), galeed_ui::button::Role::Secondary, !busy).clicked() {
                    hit = Some(CaseAct::Note);
                }
                if crate::window::desk::keys::key(ui, t(Key::CasesDetailRecord), galeed_ui::button::Role::Secondary, true).clicked() {
                    hit = Some(CaseAct::Record);
                }
            } else if offer {
                if let Some((on, _)) = &accept {
                    let r = crate::window::desk::keys::primary(galeed_ui::page::Page::new(), ui, t(Key::OffersAccept), *on && !busy && !sent);
                    if r.clicked() {
                        hit = Some(CaseAct::Accept);
                    }
                    if sent {
                        r.on_disabled_hover_text(t(Key::CasesAcceptSent));
                    }
                }
                if crate::window::desk::keys::write_key(ui, t(Key::CasesDetailRefuse), galeed_ui::button::Role::Guide, can_exit && !busy).clicked() {
                    hit = Some(CaseAct::Exit);
                }
            } else if disputed {
                let r = crate::window::desk::keys::keyed(ui, galeed_ui::button::Key::new(t(Key::VerdictWrite), galeed_ui::button::Role::Guide).enabled(ruling).why(&grey));
                if r.clicked() {
                    hit = Some(CaseAct::Verdict);
                }
            }
            hit
        });
        fm.facts(ui, &[(t(Key::ColAmount), galeed_ui::card::Fact::Text(&amount)), (two_parties[0].0, galeed_ui::card::Fact::Text(&two_parties[0].1)), (two_parties[1].0, galeed_ui::card::Fact::Text(&two_parties[1].1))]);
        hit
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let mut locked = false;
    let version = s.resolved.get(i).and_then(|r| r.hit.as_ref()).map(|h| fill1(Key::GuildVersion, &(h.version as usize).to_string()));
    let can_label = s.key().is_some() && labels_bad.is_none();
    let state = state_word(&x, now);
    let credited = |r: &crate::money::Raw| if r.word().is_some() { crate::money::show(&s.token_rows, &x.token, r) } else { t(Key::SetNotRead).to_string() };
    let (standby, ruling_fee) = (credited(&x.standby_credited), credited(&x.ruling_credited));
    crate::window::desk::common::section(ui, t(Key::BasicInfo), "", |ui| galeed_ui::card::form(ui, |ui, fm| {
        if fm.go(ui, t(Key::VerdictFrozenVersion), version.as_deref().unwrap_or("—"), version.is_some(), t(Key::SetNotRead)).clicked() {
            locked = true;
        }
        if fm.go(ui, t(Key::CasesNote), &noted(&labels, &x.case_id).unwrap_or_else(|| "\u{2014}".to_string()), can_label, "").clicked() {
            s.case_label = Some((x.case_id.clone(), noted(&labels, &x.case_id).unwrap_or_default()));
        }
        let rows: Vec<(String, String)> = match crate::seat_desk::party_roles(quote.as_deref(), &x.parties) {
            Some(roles) => roles.into_iter().map(|(role, a)| (t(role.key()).to_string(), a.to_string())).collect(),
            None => {
                let mut seen: Vec<String> = Vec::new();
                x.parties.iter().filter(|a| {
                    let w = crate::roster::written_address(a);
                    let fresh = !seen.contains(&w);
                    seen.push(w);
                    fresh
                }).map(|a| (t(Key::PartyRoleUnread).to_string(), a.clone())).collect()
            }
        };
        for (title, a) in rows {
            let known = labels.iter().find(|(k, _)| *k == crate::roster::written_address(&a)).map(|(_, l)| l.clone()).unwrap_or_default();
            if crate::window::Win::party_row(ui, fm, &title, &a, &known) && can_label {
                s.book_party = Some((a.clone(), known));
            }
        }
        let _ = fm.info(ui, t(Key::CasesDetailState), galeed_ui::card::Show::Text(&state));
        let _ = fm.info(ui, t(Key::PrecedentVenue), galeed_ui::card::Show::Text(&venue_words));
        let _ = fm.info(ui, t(Key::ColAmount), galeed_ui::card::Show::Text(&amount));
        let _ = fm.info(ui, t(Key::WalletExpectedStandby), galeed_ui::card::Show::Text(&standby));
        let _ = fm.info(ui, t(Key::WalletExpectedLitigation), galeed_ui::card::Show::Text(&ruling_fee));
    }));
    label_sheet(ui.ctx(), s, &labels);
    if locked {
        s.push(Frame::CaseLocked(key.to_string()));
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let venue = crate::verdict::Pick::of(&x, s.seat_items.get(i)).at.to_ascii_lowercase();
    let checks = !x.terms_hash().is_empty();
    let checked = crate::window::desk::reader::checked_name(s, &x.case_id);
    let (read, check) = galeed_ui::card::form(ui, |ui, fm| {
        let read = fm.go(ui, t(Key::ReaderOpen), "", true, "").clicked();
        let check = checks && fm.go(ui, t(Key::ReaderCheckFile), &checked, true, "").clicked();
        (read, check)
    });
    if read {
        crate::window::desk::reader::open_reader(s, key);
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    if checks {
        crate::window::desk::reader::terms_section(ui, s, &venue, &x.case_id, check);
    }
    if let Some(r) = &reading {
        offer_rows(ui, s, i, r);
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        crate::window::desk::reader::governing_section(ui, s, &venue, &x.case_id);
    }
    let mut act = None;
    if !fin && (!offer || close.is_some()) {
        crate::window::desk::common::section(ui, t(Key::StampDoes), "", |ui| galeed_ui::card::form(ui, |ui, fm| {
            if !offer && !disputed && fm.go(ui, t(Key::CasesDetailOpenVerdict), "", ruling, &grey).clicked() {
                act = Some(CaseAct::Verdict);
            }
            if disputed && fm.go(ui, t(Key::DispatchTitle), "", true, "").clicked() {
                act = Some(CaseAct::Dispatch);
            }
            if close.is_some() && fm.go(ui, t(Key::CasesDetailClose), "", !busy, "").clicked() {
                act = Some(CaseAct::Close);
            }
            if lapse.is_some() && fm.go(ui, t(Key::CasesDetailLapse), "", !busy, "").clicked() {
                act = Some(CaseAct::Lapse);
            }
        }));
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    let pick = crate::verdict::Pick::of(&x, s.seat_items.get(i)).at;
    let seat_no = x.seat.to_string();
    let mut raw: Vec<(&str, galeed_ui::kv::Val)> = vec![(t(Key::ResignCaseId), galeed_ui::kv::Val::mono(x.case_id.clone())), (t(Key::CasesDetailVenue), galeed_ui::kv::Val::mono(pick)), (t(Key::CasesDetailSeat), galeed_ui::kv::Val::mono(seat_no))];
    if !x.terms_hash().is_empty() {
        raw.push((t(Key::CasesTermsHash), galeed_ui::kv::Val::mono(x.terms_hash().to_string())));
    }
    raw.extend(x.parties.iter().map(|a| (t(Key::ColParties), galeed_ui::kv::Val::mono(a.clone()))));
    crate::window::common::details_card(ui, "cases.detail.more", &raw);
    if !fin && !offer && can_exit {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        let out = galeed_ui::card::form(ui, |ui, fm| fm.danger(ui, t(Key::OffersResign)).clicked());
        if out && !busy {
            act = Some(CaseAct::Exit);
        }
    }
    let hit = hit.or(act);
    match hit {
        Some(CaseAct::Verdict) => {
            s.go(Page::Verdicts);
            s.verdict_tab = 0;
            s.push(Frame::Verdict(key.to_string()));
            crate::desk_trace::mark(galeed::marks::Feature::J8);
            return;
        }
        Some(CaseAct::Dispatch) => {
            s.pick_case(i);
            s.push(Frame::DispatchDraft(key.to_string()));
            return;
        }
        Some(CaseAct::Record) => {
            open_record(s, &x);
            return;
        }
        Some(CaseAct::Accept) => {
            if let Some((_, contract)) = &accept {
                send_accept(ui.ctx(), s, &x, contract);
            }
        }
        Some(CaseAct::Close) => s.case_confirm = Some(CONFIRM_CLOSE),
        Some(CaseAct::Lapse) => {
            if let Some(st) = crate::window::desk::seats::stampable(s).into_iter().find(|y| y.case_id == x.case_id && y.seat == x.seat) {
                let _ = crate::outcome::want(s, Some(ui.ctx()), &st.contract, &st.case_id, st.seat, crate::outcome::Ask::Advance, true);
            }
            s.stamp_asked = Some((x.case_id.clone(), x.seat));
        }
        Some(CaseAct::Exit) => crate::window::desk::seats::resign_from_seat(ui.ctx(), s, i),
        Some(CaseAct::Note) => crate::window::desk::seats::open_note(ui.ctx(), s, &x.case_id, x.seat),
        None => {}
    }
    crate::window::desk::seats::exit_sheets(ui.ctx(), s);
    crate::window::desk::seats::lapse_sheet(ui.ctx(), s);
    crate::window::desk::seats::note_sheet(ui.ctx(), s);
    if s.case_confirm == Some(CONFIRM_CLOSE) {
        let body = vec![parties_line(&labels, &x), t(Key::CasesConfirmSaysClose).to_string()];
        let c = crate::window::desk::sheets::Confirm {
            id: "cases.confirm",
            title: t(Key::CasesDetailClose),
            body: &body,
            note: None,
            cancel: t(Key::CfBack),
            go: t(Key::CasesDetailClose),
            enabled: !s.worker.busy(),
            ..Default::default()
        };
        match crate::window::desk::sheets::confirm(ui.ctx(), &c) {
            Some(true) => {
                s.case_confirm = None;
                if let Some(st) = &close {
                    crate::window::desk::seats::send_advance(ui.ctx(), s, st, false);
                }
            }
            Some(false) => s.case_confirm = None,
            None => {}
        }
    }
}

fn label_sheet(ctx: &egui::Context, s: &mut Shell, labels: &[(String, String)]) {
    let Some((who, mut text)) = s.case_label.clone() else { return };
    let raw_key = if s.seats.iter().any(|x| x.case_id.eq_ignore_ascii_case(&who)) {
        Key::ResignCaseId
    } else if s.seats.iter().any(|x| x.parties.iter().any(|a| a.eq_ignore_ascii_case(&who))) {
        Key::ColParties
    } else if galeed::hexform::is_hex32(&who.to_ascii_lowercase()) {
        Key::StudioItemCodeHash
    } else {
        Key::StudioItemContract
    };
    let mut hit = None;
    crate::window::desk::sheet(ctx, "cases.label", crate::window::desk::dims::SHEET_WIDTHS[0], |ui| {
        crate::window::desk::sheet_title(ui, &crate::lang::with_detail(t(Key::RosterColLabel), party_name(labels, &who)));
        crate::window::desk::common::field(ui, t(Key::RosterColLabel), None, |ui| {
            galeed_ui::input::line_w(ui, &mut text, "", 260.0);
        });
        ui.add_space(galeed_ui::tokens::S3);
        galeed_ui::fold::fold(ui, "cases.label.raw", t(Key::ToastDetail), |ui| galeed_ui::kv::kv(ui, &[(t(raw_key), galeed_ui::kv::Val::mono(&who))]));
        hit = crate::window::desk::two(ui, t(Key::CfBack), t(Key::ReadNetSave), true);
    });
    if crate::window::desk::sheets::sheet_esc(ctx, "cases.label") {
        hit = Some(false);
    }
    s.case_label = Some((who.clone(), text.clone()));
    match hit {
        Some(true) => {
            let saved = match s.account() {
                Some(me) => crate::desk_action::label_party(s, me, who, text),
                None => Err(galeed_cli::names::R_NO_KEY.to_string()),
            };
            match saved {
                Ok(_) => s.toast.say(t(Key::SettingSaved)),
                Err(e) => s.fail(crate::actions::Refusal::named(e)),
            }
            s.case_label = None;
        }
        Some(false) => s.case_label = None,
        None => {}
    }
}

#[derive(Clone, Copy)]
enum CaseAct {
    Verdict,
    Dispatch,
    Close,
    Lapse,
    Exit,
    Accept,
    Record,
    Note,
}

fn open_record(s: &mut Shell, x: &watch::Seat) {
    let kind = if x.state_name == galeed_venue::seat::STATES[2] {
        Some(galeed::body::JUDGMENT)
    } else if x.state_name == galeed_venue::seat::STATES[3] {
        Some(galeed::body::RESIGNATION)
    } else {
        None
    };
    if s.ledger.is_none() {
        s.read_ledger();
    }
    let entry = kind.and_then(|k| case_entries(s, &x.case_id, x.seat, k).pop());
    s.go(Page::Ledger);
    if let Some(id) = entry {
        s.push(Frame::LedgerRow(id));
    }
}

pub(crate) fn case_entries(s: &Shell, case_id: &str, seat: u64, kind: &str) -> Vec<String> {
    let [_s, _t, _j, _q, _p, k_body, _g] = galeed::envelope::KEYS;
    let rows = s.ledger.as_ref().and_then(|l| l.rows().ok()).unwrap_or(&[]);
    rows.iter()
        .filter(|r| r.kind == kind)
        .filter(|r| {
            let Some(subject) = galeed::json::read_open(&r.bytes).and_then(|v| v.get(k_body).and_then(|b| b.get(galeed_cli::names::B_SUBJECT_REF)).cloned()) else { return false };
            let here = subject.get(galeed_cli::names::B_ID).and_then(galeed::json::Value::as_str).unwrap_or_default();
            let seat_ok = match subject.get(galeed_cli::names::B_SEAT) {
                Some(galeed::json::Value::Int(n)) => *n == seat,
                _ => true,
            };
            here.eq_ignore_ascii_case(case_id) && seat_ok
        })
        .map(|r| r.entry_id.clone())
        .collect()
}

pub use crate::deskcore::cases::NO_VENUES;
pub use crate::deskcore::cases::NOT_PUBLISHED;
pub use crate::deskcore::cases::LINEAGE_UNREAD;

pub fn chain_pill(s: &Shell, i: usize) -> Option<String> {
    if s.chain_words.len() < 2 {
        return None;
    }
    let chain = s.seat_items.get(i)?.chain_id;
    s.chain_words.iter().find(|(c, _)| *c == chain).map(|(_, w)| w.clone())
}

pub use crate::deskcore::cases::is_state;

pub fn say_chain(ui: &mut egui::Ui, s: &mut Shell) {
    if s.chain_says.is_none() {
        for (_, name, why) in s.chains_unread.clone() {
            galeed_ui::states::hint(ui, &crate::lang_own::fill_named(Key::CasesChainOff, &[&name, &super::refusal_sentence(&crate::actions::Refusal::named(why))], &[0]));
        }
    }
    let Some(why) = s.chain_says.clone() else { return };
    if !is_state(&why) {
        if s.chain_by_person {
            super::fault(ui, &crate::lang::with_detail(t(Key::RefusalChainUnreadable), super::refusal_sentence(&crate::actions::Refusal::named(why.clone()))), "", &why);
        } else if s.chain_status_said.as_deref() != Some(why.as_str()) {
            s.status_said = Some(crate::actions::Refusal::named(crate::lang::with_detail(crate::desk_fault::Name::ChainUnreadable.as_str(), &why)));
            s.chain_status_said = Some(why);
        }
        return;
    }
    galeed_ui::states::hint(ui, &super::refusal_sentence(&crate::actions::Refusal::named(why.clone())));
    if why == NOT_PUBLISHED && crate::window::desk::keys::key(ui, t(Key::CasesGoPublish), galeed_ui::button::Role::Secondary, true).clicked() {
        s.go(crate::state::Page::Studio);
    }
}

const CONFIRM_CLOSE: &str = "close";

fn kit_empty(ui: &mut egui::Ui, s: &str) {
    galeed_ui::states::empty(ui, galeed_ui::icons::Glyph::Others, s);
}

fn dispatch_page(ui: &mut egui::Ui, s: &mut Shell, key: &str) {
    super::detail_title(ui, t(Key::DispatchTitle));
    if s.dispatch_on(key).is_none() {
        let reading = s.reading_now(READ_CHAIN) || !s.cases_read;
        kit_empty(ui, t(if reading { Key::PeekReading } else { Key::CasesDetailGone }));
        return;
    }
    dispatch_card(ui, s);
}

pub use crate::deskcore::cases::read_chain;

pub use crate::deskcore::cases::read_chain_then;

pub use crate::deskcore::cases::read_chain_over;

pub use crate::deskcore::cases::read_chain_at;



pub use crate::deskcore::cases::Ask;

pub use crate::deskcore::cases::lines_of;

pub use crate::deskcore::cases::Each;

pub use crate::deskcore::cases::found_each;


pub fn case_at(s: &Shell, i: usize) -> super::OnChain {
    let chain = s.seat_items.get(i).map_or(s.chain_id, |x| x.chain_id);
    super::block_at(s, chain, s.seats.get(i).and_then(|x| x.block))
}



pub use crate::deskcore::cases::READ_CHAIN;

pub fn no_ledger_banner(ui: &mut egui::Ui, s: &mut Shell) -> bool {
    if !s.no_ledger_here() {
        return false;
    }
    let line = if s.unfetched { crate::lang::two_lines(t(Key::CasesNoLedger), t(Key::CasesNoLedgerBody)) } else { t(Key::BannerNoLedgerHere).to_string() };
    let pressed = crate::window::desk::common::banner(ui, false, &line, s.unfetched.then(|| t(Key::DoFetchLedger)));
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    if pressed {
        crate::window::desk::open_section(s, crate::window::desk::settings::SECTION_DATA);
    }
    pressed
}

pub use crate::deskcore::cases::NO_LEDGER_HERE;
pub use crate::deskcore::cases::NO_LEDGER_HERE_BODY;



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

struct OfferReading {
    decision: offers::Decision,
    contract: String,
    fees: offers::Fees,
    lapse: Option<String>,
}

pub fn seat_standard(s: &Shell, i: usize) -> bool {
    let quote_type = s.resolved.get(i).and_then(|r| r.quote_type.as_deref());
    s.seats.get(i).is_some_and(|x| crate::seat_desk::eravon_standard(quote_type, &x.parties))
}

pub fn frozen_lapse(s: &Shell, i: usize) -> Option<String> {
    let (body, quotes) = material_of(s, i).map(|(b, q)| (b, q.unwrap_or_default()))?;
    let seat = s.seats.get(i)?;
    let it = s.seat_items.get(i)?;
    let (chain, contract, code) = (it.chain_id, seat.venue_at(it).to_string(), it.code_hash.clone());
    let keys = crate::resolve::quote_keys_of(&body, &code, it.standard);
    crate::amanah::pick(&quotes, chain, &contract, &code, &seat.token, &keys).and_then(|q| q.lapse()).map(str::to_string)
}

pub fn offer_decision(s: &Shell, i: usize) -> Option<offers::Decision> {
    offer_reading(s, i).map(|r| r.decision)
}

fn offer_reading(s: &Shell, i: usize) -> Option<OfferReading> {
    let (body, quotes) = material_of(s, i).map(|(b, q)| (b, q.unwrap_or_default())).unwrap_or((galeed::json::Value::Null, Vec::new()));
    let seat = s.seats.get(i)?;
    let it = s.seat_items.get(i).cloned();
    let (chain, contract, code) = it.as_ref().map_or((0, String::new(), String::new()), |x: &watch::Item| (x.chain_id, seat.venue_at(x).to_string(), x.code_hash.clone()));
    let standard = it.as_ref().is_some_and(|x| x.standard);
    let keys = crate::resolve::quote_keys_of(&body, &code, standard);
    let pool = s.resolved.get(i).and_then(|r| r.hit.as_ref()).is_some_and(|h| h.track != galeed_cli::names::TRACK_PERSONAL);
    let picked = crate::amanah::pick(&quotes, chain, &contract, &code, &seat.token, &keys);
    let unoffered = s.resolved.get(i).is_some_and(|r| r.not_offered);
    let mode = if unoffered {
        galeed_cli::names::MODE_MANUAL.to_string()
    } else if pool {
        if picked.and_then(|q| q.cell(&[crate::amanah::field::AUTO_ACCEPT])).is_some_and(|v| v.trim() == "true") { galeed_cli::names::MODE_VENUE.to_string() } else { galeed_cli::names::MODE_MANUAL.to_string() }
    } else {
        crate::resolve::mode_of(&body, &contract, &code, standard)
    };
    let cap = crate::resolve::cap_of(&body, &contract, &code, standard);
    let open = it.as_ref().map_or(0, |x| offers::open_on_item(&s.seats, &s.seat_items, x));
    let guild_copy = s.resolved.get(i).is_some_and(|r| r.guild_copy);
    let decision = match material_raw(s, i).map(|(_, q)| q) {
        _ if guild_copy && seat.accepted == 0 => offers::Decision::GuildCopy,
        Some(None) if pool => offers::Decision::Unread,
        raw => offers::decide(seat, &mode, open, cap, &offers::keys_of(&raw.flatten().unwrap_or(galeed::json::Value::Null)), chain, &contract, &code, &keys),
    };
    let fees = fees_of(s, i)?;
    let lapse = picked.and_then(|q| q.lapse()).map(crate::amanah::lapse_words);
    Some(OfferReading { decision, contract, fees, lapse })
}

fn offer_rows(ui: &mut egui::Ui, s: &mut Shell, i: usize, r: &OfferReading) {
    let Some(seat) = s.seats.get(i).cloned() else { return };
    let money = |raw: &crate::money::Raw| crate::money::show(&s.token_rows, &seat.token, raw);
    let standby = r.fees.standby.as_ref().map_or_else(|| t(Key::SetNotRead).to_string(), money);
    let litigation = r.fees.litigation.as_ref().map_or_else(|| t(Key::SetNotRead).to_string(), money);
    let litigation_note = if r.fees.litigation_says != offers::LITIGATION_READ { super::said(r.fees.litigation_says) } else { String::new() };
    let cap = r.fees.cap_in_token.as_ref().map(|c| (money(c), c.word().zip(seat.amount.word()).is_some_and(|(c, a)| c != [0u8; 32] && a > c)));
    let said = (!matches!(r.decision, offers::Decision::ByHand | offers::Decision::SendNow)).then(|| super::said(r.decision.says()));
    let sent = s.accept_sent.iter().find(|(c, n, _)| *c == seat.case_id && *n == seat.seat).map(|(_, _, tx)| tx.clone());
    crate::window::desk::common::section(ui, t(Key::WatchGroupOffers), "", |ui| galeed_ui::card::form(ui, |ui, fm| {
        let _ = fm.info(ui, t(Key::WalletExpectedStandby), galeed_ui::card::Show::Text(&standby));
        fm.row_with(ui, None, t(Key::WalletExpectedLitigation), &litigation_note, galeed_ui::card::Value::Text(&litigation), |_| {});
        if let Some((c, over)) = &cap {
            let over_words = format!("{c} · {}", t(Key::OffersOverCap));
            let shown = if *over { galeed_ui::card::Show::Mark(galeed_ui::mark::Mark::Warn, &over_words) } else { galeed_ui::card::Show::Text(c) };
            let _ = fm.info(ui, t(Key::StudioFieldAmountCap), shown);
        }
        if let Some(l) = &r.lapse {
            let (name, words) = l.split_once(':').map_or((t(Key::StudioFieldLapseDefault), l.as_str()), |(a, b)| (a.trim(), b.trim()));
            let _ = fm.info(ui, name, galeed_ui::card::Show::Text(words));
        }
        if let Some(w) = &said {
            fm.note(ui, w);
        }
        if let Some(tx) = &sent {
            let _ = fm.info(ui, t(Key::OffersSent), galeed_ui::card::Show::Short(tx));
        }
    }));
    let busy = s.accepting.is_some() || s.worker.busy();
    if auto_accept_due(&r.decision, busy, sent.is_some(), &s.accept_tried, &seat.case_id, seat.seat) {
        s.accept_tried.push((seat.case_id.clone(), seat.seat));
        send_accept(ui.ctx(), s, &seat, &r.contract);
    }
}

fn auto_accept_due(decision: &offers::Decision, busy: bool, sent: bool, tried: &[(String, u64)], case: &str, seat: u64) -> bool {
    *decision == offers::Decision::SendNow && !busy && !sent && !tried.iter().any(|(c, n)| c == case && *n == seat)
}

pub fn unread_places(rows: &[crate::watch::Row]) -> Vec<&str> {
    rows.iter().filter(|r| r.says == crate::publish::CHAIN_UNREAD).map(|r| r.about.as_str()).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_unread_banner_lists_places_not_read_and_leaves_a_single_source_row_to_its_own_words() {
        let row = |says: &str, about: &str| crate::watch::Row { group: crate::watch::Group::Disagreements, about: about.into(), says: says.into(), item: None, case: None };
        let rows = vec![row(crate::publish::CHAIN_UNREAD, "unread-place"), row(crate::publish::SINGLE_SOURCE, "one-node-place")];
        assert_eq!(super::unread_places(&rows), ["unread-place"]);
    }

    use super::*;

    #[test]
    fn a_resigned_seat_never_accepted_reads_declined() {
        let resigned = galeed_venue::seat::STATES[3];
        let x = watch::Seat { state_name: resigned.to_string(), accepted: 0, ..watch::Seat::default() };
        let now = crate::chaintime::ChainNow::default();
        assert_eq!(state_word(&x, now), t(Key::ResignRefused));
        let y = watch::Seat { accepted: 1, ..x };
        assert_eq!(state_word(&y, now), state_word_of(resigned));
        assert_ne!(state_word(&y, now), t(Key::ResignRefused));
    }

    #[test]
    fn a_seat_past_its_window_and_not_final_reads_expired_as_it_is_stampable() {
        let seated = galeed_venue::seat::STATES[0];
        let x = watch::Seat { state_name: seated.to_string(), accepted: 1, window_end: 100, ..watch::Seat::default() };
        let (before, after) = (crate::chaintime::ChainNow::at(50), crate::chaintime::ChainNow::at(200));
        assert_eq!(state_word(&x, before), state_word_of(seated));
        assert_eq!(state_word(&x, after), t(Key::BoardExpiresPast));
        assert!(crate::seat_desk::window_passed(&x, after) && !crate::seat_desk::window_passed(&x, before));
        let done = watch::Seat { state_name: galeed_venue::seat::STATES[5].to_string(), ..x };
        assert_eq!(state_word(&done, after), state_word_of(galeed_venue::seat::STATES[5]), "a final seat says its state");
    }

    #[test]
    fn a_frozen_quote_reads_by_the_venues_type_or_is_not_read() {
        let key = format!("1:0x{}", "ab".repeat(20));
        let quotes = galeed::json::Value::Obj(vec![(key.clone(), galeed::json::Value::Str(format!("0x{:064x}", 7)))]);
        let got = frozen_quotes(&quotes, Some("(uint256 premiumBps)")).expect("a type read gives a reading");
        assert_eq!((got.len(), got[0].cells.clone()), (1, vec!["7".to_string()]));
        assert_eq!(frozen_quotes(&quotes, None), None, "no type read: not read, never the draft's types");
    }

    #[test]
    fn an_automatic_accept_is_tried_once_a_round() {
        let send = offers::Decision::SendNow;
        assert!(auto_accept_due(&send, false, false, &[], "0xc", 1));
        let tried = vec![("0xc".to_string(), 1)];
        assert!(!auto_accept_due(&send, false, false, &tried, "0xc", 1));
        assert!(auto_accept_due(&send, false, false, &tried, "0xc", 2));
        assert!(!auto_accept_due(&send, true, false, &[], "0xc", 1));
        assert!(!auto_accept_due(&offers::Decision::ByHand, false, false, &[], "0xc", 1));
    }
}

fn send_accept(ctx: &egui::Context, s: &mut Shell, seat: &watch::Seat, contract: &str) {
    let wire = match crate::endpoints::press_line(&s.data, &s.account().unwrap_or_default(), s.case_chain(&seat.case_id, contract), "") {
        Ok(w) => w,
        Err(why) => {
            s.fail(crate::actions::Refusal::named(why));
            return;
        }
    };
    if crate::window::desk::studio::sign_job(ctx, s, crate::work::Signing::AcceptSeat { wire, contract: contract.to_string(), case_id: seat.case_id.clone(), seat: seat.seat }) {
        s.accepting = Some((seat.case_id.clone(), seat.seat));
    }
    crate::desk_trace::mark(galeed::marks::Feature::J6);
}

fn case_bench(s: &Shell) -> dispatching::Bench {
    use dispatching::{Bench, SAYS_NOT_HIT, SAYS_NO_CASE, SAYS_VERSIONS_UNREAD};
    let Some(i) = crate::verdict::pick_seat(&s.seats, &s.seat_items, &s.pick) else { return Bench::Unread(SAYS_NO_CASE) };
    let (Ok(versions), Some(addr)) = (s.my_versions(), s.account()) else { return Bench::Unread(SAYS_VERSIONS_UNREAD) };
    let Ok(offered) = crate::resolve::offered_here(&s.data, &addr) else { return Bench::Unread(crate::ledger::LINEAGE_UNREAD) };
    let index = crate::resolve::index(&versions, &offered, &|_: &str| None);
    crate::resolve::hit(&index, &s.seats[i].amanah_hash)
        .and_then(|h| index.iter().find(|x| x.entry_id == h.entry_id).and_then(|x| x.body.as_ref()).map(dispatching::bench_of))
        .unwrap_or(Bench::Unread(SAYS_NOT_HIT))
}

fn resolve_pointer(ctx: &egui::Context, s: &mut Shell, pointer: &str) {
    if s.dispatch_pointer.as_ref().is_some_and(|(p, _)| p == pointer) {
        return;
    }
    s.dispatch_pointer = Some((pointer.to_string(), Err(String::new())));
    let (wire, pointer) = (s.line_on(s.dispatch_draft.chain_id), pointer.to_string());
    crate::desk_action::read(s, Some(ctx), false, crate::desk_task::Read::DispatchPointer, move || {
        let got = dispatching::pointer_candidates(&crate::publish::Line::Wire(&wire), &wire.registry, &pointer);
        Box::new(move |s: &mut Shell| s.dispatch_pointer = Some((pointer, got)))
    });
}

fn check_then_sign(ctx: &egui::Context, s: &mut Shell, seat: String) {
    let (wire, verifier) = (s.line_on(s.dispatch_draft.chain_id), s.dispatch_draft.verifier.trim().to_ascii_lowercase());
    let ctx2 = ctx.clone();
    crate::desk_action::read(s, Some(ctx), true, crate::desk_task::Read::DispatchServing, move || {
        let got = dispatching::sign_at_once(&crate::publish::Line::Wire(&wire), wire.chain_id, &wire.registry, &verifier, &seat);
        Box::new(move |s: &mut Shell| {
            if s.dispatch_draft.verifier.trim().to_ascii_lowercase() != verifier {
                check_then_sign(&ctx2, s, seat);
                return;
            }
            match got {
                Ok(()) => {
                    s.dispatch_serving = None;
                    dispatch_step(&ctx2, s, 0);
                }
                Err(held) => s.dispatch_serving = Some((verifier, seat, held)),
            }
        })
    });
}

fn dispatch_card(ui: &mut egui::Ui, s: &mut Shell) {
    s.own_dispatch_steps();
    let case = case_bench(s);
    let no_bench = matches!(case, dispatching::Bench::None);
    let frozen = dispatching::with_hand_pointer(case, &s.dispatch_hand_pointer);
    if let dispatching::Bench::Pointer(ptr) = &frozen {
        resolve_pointer(ui.ctx(), s, ptr);
    }
    let seat_for = dispatching::dispatch_seat(&frozen, &s.account().unwrap_or_default());
    let bench = match (&frozen, &s.dispatch_pointer) {
        (dispatching::Bench::Pointer(ptr), Some((at, Ok(list)))) if at == ptr => dispatching::Bench::Own(list.clone()),
        _ => frozen.clone(),
    };
    let mut sign_anyway = false;
    let mut export = false;
    let mut table_asked = false;
    let mut check: Option<String> = None;
    let (mut export_input, mut again) = (false, false);
    let mut go: Option<usize> = None;
    let mut to_binding = false;
    let labels = party_labels(s).unwrap_or_default();
    galeed_ui::card::two_cols(ui, galeed_ui::tokens::SIDE_W, galeed_ui::tokens::MAIN_MIN_W, |ui, pane| match pane {
        galeed_ui::card::Side::Main => {
            let name = s.seats.iter().find(|x| x.case_id == s.pick.case_id).map_or_else(|| t(Key::PickNone).to_string(), |x| parties_line(&labels, x));
            galeed_ui::card::form(ui, |ui, fm| {
                fm.row(ui, t(Key::ColCase), "", galeed_ui::card::Value::Text(&name));
            });
            ui.add_space(galeed_ui::tokens::CARD_GAP);
            let parties = s.case_parties.clone();
            let list = dispatching::candidates(&bench, &parties, &[]);
            let mut d = s.dispatch_draft.clone();
            crate::window::desk::common::section(ui, t(Key::IdSeatVerifier), "", |ui| {
                galeed_ui::card::form(ui, |ui, fm| {
                    if no_bench {
                        fm.field(ui, t(Key::GuildPointerShort), None, None, |ui, _| galeed_ui::input::line(ui, &mut s.dispatch_hand_pointer, ""));
                    }
                    if let (dispatching::Bench::Pointer(_), Some((_, Err(why)))) = (&frozen, &s.dispatch_pointer) {
                        if !why.is_empty() {
                            fm.free(ui, |ui| crate::window::desk::common::fault_line(ui, &crate::lang::with_detail(t(Key::DispatchPointerUnread), why)));
                        }
                    }
                    if list.is_empty() {
                        fm.note(ui, &format!("{}\n{}", super::said(frozen.says()), t(Key::DispatchCandidatesNone)));
                        fm.field(ui, t(Key::DispatchVerifier), None, None, |ui, _| galeed_ui::input::line(ui, &mut d.verifier, ""));
                    }
                    for c in &list {
                        let name = crate::window::desk::rail::short(&c.address);
                        if c.excluded {
                            crate::window::desk::common::choice(ui, fm, &name, t(Key::ColParties), false, false);
                        } else {
                            let second = crate::lang::fill1(Key::StudioBoundInflight, &(c.in_flight).to_string());
                            if crate::window::desk::common::choice(ui, fm, &name, &second, d.verifier.eq_ignore_ascii_case(&c.address), true) {
                                d.verifier = c.address.clone();
                            }
                        }
                    }
                });
            });
            ui.add_space(galeed_ui::tokens::CARD_GAP);
            fill_case(s, &mut d);
            s.dispatch_draft = d;
            let zone = s.zone();
            let busy = s.worker.busy();
            let (signed, next) = (!s.note_hash.is_empty(), s.dispatch_steps.next());
            let binding_say = (next == Some(0)).then(|| crate::keybind::point(s).wanting()).flatten();
            galeed_ui::card::form(ui, |ui, fm| {
                let d = &mut s.dispatch_draft;
                fm.field_tall(ui, t(Key::DispatchScope), None, |ui, _| galeed_ui::input::area_hint(ui, &mut d.scope_md, 3, ""));
                fm.field(ui, t(Key::DispatchDeadline), None, None, |ui, _| crate::window::desk::common::moment(ui, zone, "dispatch.deadline", &mut s.deadline_at));
                d.deadline = match dispatching::deadline_of(s.deadline_at.trim().parse().ok(), s.chain_now) {
                    Ok(Some(at)) => at,
                    Ok(None) | Err(()) => 0,
                };
                fm.field(ui, t(Key::DeskTaskProtocolHash), None, None, |ui, _| galeed_ui::input::line(ui, &mut d.protocol, ""));
                if let Some(rows) = s.dispatch_table.as_ref() {
                    for r in rows {
                        let label = if r.scene.is_empty() { r.name.clone() } else { format!("{} · {}", r.name, r.scene) };
                        if crate::window::desk::common::choice(ui, fm, &label, &crate::window::desk::rail::short(&r.hash), d.protocol.trim().eq_ignore_ascii_case(&r.hash), true) {
                            d.protocol = r.hash.clone();
                        }
                    }
                }
                if !list.is_empty() {
                    fm.free(ui, |ui| {
                        galeed_ui::fold::fold(ui, "cases.dispatch.details", t(Key::ToastDetail), |ui| {
                            super::studio::row_field(ui, t(Key::DispatchVerifier), &mut d.verifier);
                        });
                    });
                }
                let party = !d.verifier.trim().is_empty() && dispatching::excluded(&d.verifier, &parties);
                if party {
                    fm.free(ui, |ui| crate::window::desk::common::fault_line(ui, t(Key::DispatchVerifierParty)));
                }
                let ready = match next {
                    Some(0) | None => !party && !s.pick.case_id.trim().is_empty() && !d.verifier.trim().is_empty() && d.deadline != 0,
                    Some(_) => signed,
                };
                if let Some((v, seat, said)) = s.dispatch_serving.clone().filter(|(v, _, _)| v.eq_ignore_ascii_case(d.verifier.trim())) {
                    let why = match said.as_str() {
                        dispatching::HELD_NOT_SERVING => t(Key::DispatchServingEnded).to_string(),
                        tok => crate::lang::with_detail(t(Key::DispatchServingUnread), tok),
                    };
                    fm.free(ui, |ui| {
                        super::fault(ui, &why, "", &format!("{v} → {seat}"));
                        crate::window::desk::common::keys_row(ui, |ui| {
                            if crate::window::desk::keys::write_key(ui, t(Key::DispatchServingAnyway), galeed_ui::button::Role::Guide, ready).clicked() {
                                sign_anyway = true;
                            }
                        });
                    });
                }
                if let Some(say) = binding_say {
                    fm.note(ui, t(say));
                    fm.free(ui, |ui| {
                        crate::window::desk::common::keys_row(ui, |ui| {
                            if crate::window::desk::keys::key(ui, t(Key::BindOpen), galeed_ui::button::Role::Secondary, true).clicked() {
                                to_binding = true;
                            }
                        });
                    });
                }
                fm.keys(ui, |ui| {
                    match next {
                        Some(i) => {
                            if crate::window::desk::keys::write_key(ui, crate::window::desk::member(crate::lang::Key::of_dispatch_go(&(dispatching::STEPS[i]))), galeed_ui::button::Role::Guide, ready).clicked() {
                                if i == 0 {
                                    check = Some(seat_for.clone());
                                } else {
                                    go = Some(i);
                                }
                            }
                        }
                        None => {
                            if crate::window::desk::keys::key(ui, t(Key::DispatchAgain), galeed_ui::button::Role::Secondary, !busy).clicked() {
                                again = true;
                            }
                        }
                    }
                    if signed && next.is_some_and(|i| i > 0) && crate::window::desk::keys::key(ui, t(Key::DispatchAgain), galeed_ui::button::Role::Secondary, !busy).clicked() {
                        again = true;
                    }
                    if signed && crate::window::desk::keys::key(ui, t(Key::AuditInputExport), galeed_ui::button::Role::Secondary, !busy).clicked() {
                        export_input = true;
                    }
                    if signed && crate::window::desk::keys::key(ui, t(Key::DispatchExport), galeed_ui::button::Role::Secondary, true).clicked() {
                        export = true;
                    }
                    if crate::window::desk::keys::key(ui, t(Key::DispatchProtocolTable), galeed_ui::button::Role::Secondary, true).clicked() {
                        table_asked = true;
                    }
                });
            });
        }
        galeed_ui::card::Side::Side => crate::window::desk::common::section(ui, t(Key::DispatchSteps), "", |ui| {
            let rows: Vec<(String, String, galeed_ui::mark::Mark)> = dispatching::STEPS
                .iter()
                .enumerate()
                .map(|(i, key)| {
                    let mark = match s.dispatch_steps.state[i] {
                        crate::amanah::StepState::Done => galeed_ui::mark::Mark::Ok,
                        crate::amanah::StepState::Failed => galeed_ui::mark::Mark::Bad,
                        crate::amanah::StepState::Running => galeed_ui::mark::Mark::Busy,
                        crate::amanah::StepState::Waiting => galeed_ui::mark::Mark::Todo,
                    };
                    (crate::window::desk::member(crate::lang::Key::of_dispatch_step(&(key))).to_string(), String::new(), mark)
                })
                .collect();
            crate::window::desk::common::results(ui, &rows);
            if s.dispatch_steps.unanchored() {
                super::fault(ui, t(Key::DispatchUnanchored), "", "dispatch.unanchored");
            }
        }),
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    signed_list(ui, s);
    if let Some(got) = crate::window::desk::common::pick_at(ui.ctx(), egui::Id::new("cases.dispatch.table"), table_asked.then_some(crate::platform::Pick::File)) {
        match crate::desk_action::read_picked(&got).map_err(|r| r.name()).and_then(|b| crate::protocols::read_table(&b)) {
            Ok(rows) => s.dispatch_table = Some(rows),
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        }
    }
    if export {
        let (data, me, note, wire) = (s.data.clone(), s.account().unwrap_or_default(), s.note_hash.clone(), s.line_first());
        crate::desk_action::read(s, Some(ui.ctx()), true, crate::desk_task::Read::NoteExport, move || {
            let got = crate::dispatching::export_note_out(&data, &me, &note, None, &crate::exit::of(&wire));
            Box::new(move |s: &mut Shell| match got {
                Ok(at) => s.toast.say_landed(t(Key::DispatchExported), &[at]),
                Err(e) => s.fail(crate::actions::Refusal::named(e)),
            })
        });
    }
    if to_binding {
        s.go_place(crate::window::desk::ledger::BINDING_AT);
    }
    if let Some(i) = go {
        dispatch_step(ui.ctx(), s, i);
    }
    if let Some(seat) = check {
        check_then_sign(ui.ctx(), s, seat);
    }
    if sign_anyway {
        s.dispatch_serving = None;
        crate::desk_trace::mark(galeed::marks::Feature::J7);
        dispatch_step(ui.ctx(), s, 0);
    }
    if export_input {
        crate::window::desk::ledger::export_audit_input(ui.ctx(), s);
    }
    if again {
        s.dispatch_again();
    }
}

fn signed_list(ui: &mut egui::Ui, s: &mut Shell) {
    let me = s.account().unwrap_or_default();
    let signed = {
        let rows = s.ledger.as_ref().and_then(|l| l.rows().ok()).unwrap_or(&[]);
        dispatching::signed_for(&s.data, &me, &s.pick.case_id, rows)
    };
    let cols = [Col::new(t(Key::VerdictNote)), Col::new(t(Key::IdSeatVerifier)), Col::new(t(Key::ColState))];
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let row_of = |i: usize| {
        let r = &signed[i];
        let state = match (&r.entry, r.anchored) {
            (None, _) => Key::DispatchSignedOnly,
            (Some(_), false) => Key::DispatchMintedOnly,
            (Some(_), true) => Key::LampAnchored,
        };
        vec![Cell::Mono(crate::window::desk::rail::short(&r.hash)), party_cell(&labels, &r.verifier), Cell::Note(t(state).to_string())]
    };
    let generation = crate::window::desk::common::gen_of(s, (&s.pick.case_id, signed.len()));
    let hit = crate::window::desk::common::section(ui, t(Key::DispatchSignedTitle), "", |ui| crate::window::desk::common::rows(ui, "cases.dispatch.signed", &cols, true, true, t(Key::DispatchSignedNone), generation, signed.len(), row_of).row);
    if let Some(r) = hit.and_then(|i| signed.get(i)).filter(|r| !r.anchored) {
        s.dispatch_resume(r);
    }
}

pub fn fill_case(s: &Shell, d: &mut dispatching::Draft) {
    d.case_id = s.pick.case_id.clone();
    if let Some(i) = crate::verdict::pick_seat(&s.seats, &s.seat_items, &s.pick) {
        d.seat = s.seats[i].seat;
        d.chain_id = s.seat_items.get(i).map_or(s.chain_id, |x| x.chain_id);
        d.contract = if s.seats[i].at.is_empty() { s.seat_items.get(i).map_or_else(String::new, |x| x.contract.clone()) } else { s.seats[i].at.clone() };
        d.code_hash = s.seat_items.get(i).map_or_else(String::new, |x| x.code_hash.clone());
    }
}

fn dispatch_step(ctx: &egui::Context, s: &mut Shell, at: usize) {
    let what = match at {
        0 => crate::work::Signing::SignNote { draft: Box::new(s.dispatch_draft.clone()), issued: dispatching::issued_at(s.chain_now) },
        1 => crate::work::Signing::DispatchEntry { note_hash: s.note_hash.clone() },
        _ => {
            let wire = crate::endpoints::line(&s.data, &s.account().unwrap_or_default(), s.wire.chain_id, &s.wire.registry.clone());
            crate::work::Signing::Anchor { wire, entry_id: s.dispatch_steps.entry_id.clone(), from: crate::work::AnchorFor::Dispatch }
        }
    };
    if crate::window::desk::studio::sign_job(ctx, s, what) {
        s.dispatch_steps.state[at] = crate::amanah::StepState::Running;
        s.dispatch_in_flight = Some(s.dispatch_steps.owner.clone());
    }
    crate::desk_trace::mark(galeed::marks::Feature::J7);
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_cases_party_tests.rs"]
mod desk_cases_party_tests;

#[cfg(test)]
#[path = "../../tests/window_desk/desk_cases_titles_tests.rs"]
mod desk_cases_titles_tests;

#[cfg(test)]
#[path = "../../tests/window_desk/desk_cases_dispatch_tests.rs"]
mod desk_cases_dispatch_tests;

#[cfg(test)]
pub(crate) use crate::deskcore::cases::clear_chain;
