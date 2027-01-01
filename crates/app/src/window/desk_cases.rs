use galeed_ui::own::table::{Cell, Col};
use crate::lang::{t, fill1, Key};
use crate::desk_nav::Frame;
use crate::stage::{Shelf, Stage};
use crate::state::{Page, Shell};
use crate::{dispatching, offers, watch};
pub use crate::deskcore::accept::{fees_of, frozen_lapse, material_of, material_raw, offer_decision, seat_standard};
use crate::deskcore::accept::{offer_reading, send_accept, OfferReading};
#[cfg(test)]
use crate::deskcore::accept::{auto_accept_due, frozen_quotes};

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
    let whole = crate::deskcore::cases::whole(s);
    let counts: Vec<Option<usize>> = Shelf::ALL.iter().map(|f| Some((0..s.seats.len()).filter(|i| s.stage_at(*i).shelf() == *f).count()).filter(|n| whole || *n > 0)).collect();
    let labels: Vec<&str> = Shelf::ALL.iter().map(|f| f.label()).collect();
    let at = s.cases_filter.min(Shelf::ALL.len() - 1);
    if let Some(i) = super::toolbar_segment(s, &labels, &counts, at) {
        s.cases_filter = i;
    }
    let expired = crate::window::desk::seats::batch(s).len();
    let settle = fill1(Key::CasesSettle, &(expired).to_string());
    let keys = [(t(Key::GuildRefresh), galeed_ui::button::Role::Secondary, true), (settle.as_str(), galeed_ui::button::Role::Guide, expired > 0)];
    match super::head_on(ui, s, &keys) {
        Some(0) => {
            crate::deskcore::accept::try_again(s);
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
    if !s.seats_kept.is_empty() {
        galeed_ui::states::hint(ui, &fill1(Key::CasesLastRead, &s.seats_kept.len().to_string()));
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
        .filter(|i| s.stage_at(*i).shelf() == Shelf::ALL[s.cases_filter.min(Shelf::ALL.len() - 1)])
        .filter(|i| {
            crate::sift::held(zone, || hay_of(&labels, &s.seats[*i], s.seat_items.get(*i)), at[*i].secs(), &s.cases_search, &from, &to)
        })
        .collect();
    if let Some(e) = &labels_bad {
        super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(e.clone())));
    }
    let ended = Shelf::ALL.get(s.cases_filter) == Some(&Shelf::Ended);
    if ended {
        rows.sort_by_key(|i| s.stage_at(*i) == Stage::Ended);
    }
    let total = rows.len();
    if ended {
        rows.truncate(galeed_ui::own::more::shown(ui, ENDED_MORE, total, ENDED_FIRST));
    }
    let amounts = Amounts::over(rows.iter().map(|i| (s.seats[*i].code.as_str(), s.seats[*i].rungs)));
    let cols = [Col::new(t(Key::ColParties)), Col::new(t(Key::ColOnChain)), Col::new(t(Key::DispatchDeadlineAt)), Col::new(amounts.head()), Col::new(t(Key::ColState))];
    let names = CaseNames::of(s, &labels);
    let row_of = |i: usize| {
        let x = &s.seats[i];
        let (tone, state) = state_said(x, s.stage_at(i));
        let deadline = if x.window_end == 0 { "—".to_string() } else { s.time_text(x.window_end) };
        vec![names.cell(i), Cell::Mono(super::chain_at(zone, at[i])), Cell::Mono(deadline), amounts.cell(amount_line(s, s.seat_items.get(i).map_or(0, |it| it.chain_id), x), &x.code, x.rungs), Cell::Pill(tone, state), Cell::Empty]
    };
    let empty = t(crate::deskcore::cases::none_said(s, Key::CasesTableNone));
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
        super::fault(ui, super::Unread::headed(Key::CasesChainUnread, &crate::actions::Refusal::named(crate::lang::with_detail(crate::publish::CHAIN_UNREAD, unread.join(", ")))));
    }
    let cap_unread: Vec<&str> = s.watch_rows.iter().filter(|r| r.says == crate::publish::CAP_UNREAD).map(|r| r.about.as_str()).collect();
    if !cap_unread.is_empty() {
        super::fault(ui, super::Unread::headed(Key::CasesCapUnread, &crate::actions::Refusal::named(crate::lang::with_detail(crate::publish::CAP_UNREAD, cap_unread.join(", ")))));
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
                let name = crate::venues::on_chain(crate::venues::name_of(&labels, r.chain_id, &r.key), &s.chains_now(), || chain_named(s, r.chain_id));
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

pub fn amount_line(s: &Shell, chain: u64, x: &watch::Seat) -> galeed_ui::layer::Amount {
    match x.amount.value() {
        Some(_) => crate::money::amount(&s.tokens_on(chain), &x.token, &x.amount),
        None => galeed_ui::layer::Amount::new("—", "—"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Amounts {
    named: bool,
}

impl Amounts {
    pub fn over<'a>(seats: impl IntoIterator<Item = (&'a str, u64)>) -> Amounts {
        Amounts { named: seats.into_iter().any(|(code, rungs)| crate::standards::amount_words(code, rungs) != Key::ColAmount) }
    }

    pub fn head(self) -> &'static str {
        match crate::lang::lang() {
            crate::lang::Lang::Zh if self.named => t(Key::BridgeAmount),
            _ => t(Key::ColAmount),
        }
    }

    pub fn cell(self, a: galeed_ui::layer::Amount, code: &str, rungs: u64) -> Cell {
        if self.named { Cell::Two(a.shown, t(crate::standards::amount_words(code, rungs)).to_string()) } else { Cell::Money(a.shown, a.whole) }
    }
}

const ENDED_MORE: &str = "cases.ended";
const ENDED_FIRST: usize = crate::window::desk::common::PAST_FIRST;

pub fn hay_of<'a>(labels: &'a [(String, String)], x: &watch::Seat, item: Option<&watch::Item>) -> crate::sift::Hay<'a> {
    let hay = x.parties.iter().fold(crate::sift::Hay::of(labels).full(&x.case_id), |hay, a| hay.full(a));
    let hay = item.map(|i| x.venue_at(i)).into_iter().fold(hay, |hay, v| hay.full(&v));
    hay.shown(x.parties.iter().map(|a| party_name(labels, a))).shown([parties_line(labels, x)])
}

pub struct CaseNames(Vec<CaseName>);

#[derive(Debug, PartialEq, Eq, Hash)]
struct CaseName {
    name: String,
    chain: Option<String>,
    kind: Option<String>,
    line: String,
}

impl CaseNames {
    pub fn of(s: &Shell, labels: &[(String, String)]) -> CaseNames {
        CaseNames::over(&s.seats, &s.seat_items, labels, &|c| chain_named(s, c))
    }

    pub fn of_members(s: &Shell, rows: &[crate::gcases::Row]) -> CaseNames {
        let (seats, items): (Vec<watch::Seat>, Vec<watch::Item>) = rows.iter().map(|r| (r.seat.clone(), r.item.clone())).unzip();
        CaseNames::over(&seats, &items, &party_labels(s).unwrap_or_default(), &|c| chain_named(s, c))
    }

    fn over(seats: &[watch::Seat], items: &[watch::Item], labels: &[(String, String)], chain_word: &dyn Fn(u64) -> String) -> CaseNames {
        let chain = |i: usize| items.get(i).map_or(0, |it| it.chain_id);
        let plain: Vec<String> = seats.iter().map(|x| parties_line(labels, x)).collect();
        let mut alike: std::collections::HashMap<&str, Vec<usize>> = std::collections::HashMap::new();
        for (i, name) in plain.iter().enumerate() {
            let kept = alike.entry(name).or_default();
            if !kept.iter().any(|k| chain(*k) == chain(i) && seats[*k].case_id.eq_ignore_ascii_case(&seats[i].case_id)) {
                kept.push(i);
            }
        }
        let name = |i: usize| {
            let same = &alike[plain[i].as_str()];
            let mut out = plain[i].clone();
            let x = &seats[i];
            let kind = crate::standards::seat_words(&x.code, x.seat, x.rungs);
            let line = items.get(i).and_then(|it| venue_line(labels, x, it)).into_iter().chain(kind.clone()).collect::<Vec<_>>().join(crate::verdict::LABEL_SEP);
            let id = crate::window::desk::rail::short(&seats[i].case_id);
            if out != id && same.iter().any(|k| !seats[*k].case_id.eq_ignore_ascii_case(&seats[i].case_id)) {
                out = format!("{out} · {id}");
            }
            let on = same.iter().any(|k| chain(*k) != chain(i) && seats[*k].case_id.eq_ignore_ascii_case(&seats[i].case_id)).then(|| chain_word(chain(i)));
            CaseName { name: out, chain: on, kind, line }
        };
        CaseNames((0..seats.len()).map(name).collect())
    }

    pub fn at(&self, i: usize) -> String {
        self.0.get(i).map(|n| std::iter::once(&n.name).chain(&n.chain).cloned().collect::<Vec<_>>().join(crate::verdict::LABEL_SEP)).unwrap_or_default()
    }

    pub fn seat(&self, i: usize) -> String {
        std::iter::once(self.at(i)).chain(self.0.get(i).and_then(|n| n.kind.clone())).collect::<Vec<_>>().join(crate::verdict::LABEL_SEP)
    }

    pub fn cell(&self, i: usize) -> Cell {
        let Some(n) = self.0.get(i) else { return Cell::Text(String::new()) };
        let under = n.chain.iter().chain(Some(&n.line).filter(|l| !l.is_empty())).cloned().collect::<Vec<_>>().join(crate::verdict::LABEL_SEP);
        if under.is_empty() { Cell::Text(n.name.clone()) } else { Cell::Two(n.name.clone(), under) }
    }
}

fn venue_line(labels: &[(String, String)], x: &watch::Seat, item: &watch::Item) -> Option<String> {
    let key = if item.standard { item.code_hash.as_str() } else { x.venue_at(item) };
    let preset = crate::amanah::kinds::by_code(&x.code).map(|p| p.name().replacen(" - ", " ", 1));
    labels.iter().find(|(a, _)| *a == crate::roster::written_address(key)).map(|(_, l)| l.clone()).or(preset)
}

pub fn case_name(s: &Shell, labels: &[(String, String)], i: usize) -> String {
    CaseNames::of(s, labels).at(i)
}

pub fn seat_name(s: &Shell, labels: &[(String, String)], i: usize) -> String {
    CaseNames::of(s, labels).seat(i)
}

pub fn seat_word(x: &watch::Seat) -> String {
    crate::standards::seat_words(&x.code, x.seat, x.rungs).unwrap_or_else(|| fill1(Key::CasesDetailSeatN, &x.seat.to_string()))
}

fn parties_line(labels: &[(String, String)], x: &watch::Seat) -> String {
    if let Some(note) = noted(labels, &x.case_id) {
        return note;
    }
    if let Some(sides) = crate::standards::sides(&x.code, &x.parties) {
        return sides.iter().map(|(_, a)| party_name(labels, a)).collect::<Vec<_>>().join(" × ");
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
    crate::venues::on_chain(venue_word(s, chain, key), &s.chains_now(), || chain_named(s, chain))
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

pub fn state_said(x: &watch::Seat, stage: Stage) -> (galeed_ui::palette::Tone, String) {
    let word = match stage {
        Stage::Offer => t(Key::WatchGroupOffers).to_string(),
        Stage::OfferPast | Stage::InHandPast | Stage::DisputedPast => t(Key::BoardExpiresPast).to_string(),
        Stage::Ended if x.state_name == galeed_venue::seat::STATES[3] && crate::seat_desk::declines(x) => t(Key::ResignRefused).to_string(),
        Stage::InHand | Stage::Disputed | Stage::Ended => state_word_of(&x.state_name),
    };
    (stage.tone(), word)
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
        kit_empty(ui, t(gone_words(s)));
        return;
    };
    let x = s.seats[i].clone();
    if crate::deskcore::cases::kept_at(s, i) {
        galeed_ui::states::hint(ui, t(Key::CaseLastRead));
    }
    let (labels, labels_bad) = match party_labels(s) {
        Ok(l) => (l, None),
        Err(e) => (Vec::new(), Some(e)),
    };
    let stage = s.stage_at(i);
    let (fin, offer, disputed) = (stage.ended(), stage.offered(), stage.disputed());
    let (state_tone, state) = state_said(&x, stage);
    let window = (x.window_end != 0).then(|| crate::lang::with_detail(t(Key::CasesDetailWindow), s.time_text(x.window_end)));
    let pill = match (stage == Stage::Offer, &window) {
        (true, Some(w)) => w.clone(),
        _ => state.clone(),
    };
    let seat_n = fill1(Key::CasesDetailSeatN, &(x.seat as usize).to_string());
    let hero_sub = s.seat_items.get(i).and_then(|it| venue_line(&labels, &x, it)).into_iter().chain([seat_n]).collect::<Vec<_>>().join(crate::verdict::LABEL_SEP);
    let mut pills = vec![galeed_ui::card::HeroPill { words: pill.to_string(), tone: state_tone, live: false }];
    if let Some(word) = chain_pill(s, i) {
        pills.insert(0, galeed_ui::card::HeroPill { words: word, tone: galeed_ui::palette::Tone::Grey, live: false });
    }
    galeed_ui::card::hero(ui, &seat_name(s, &labels, i), &hero_sub, false, &pills);
    let here = crate::window::desk::chat::Here { key: key.to_string(), chain: s.seat_items.get(i).map_or(0, |it| it.chain_id), venue: crate::verdict::Pick::of(&x, s.seat_items.get(i)).at.to_ascii_lowercase(), case: x.case_id.clone(), seat: x.seat };
    let (unread, muted) = crate::window::desk::chat::unread_of(s, key);
    let words = crate::window::desk::store::tab_words(s, key);
    let labels_tabs: Vec<&str> = words.iter().map(String::as_str).collect();
    if let Some(tab) = crate::window::chatcard::tabs_with_unread(ui, &format!("case-tabs-{key}"), &labels_tabs, s.post.tab(key) as usize, unread, muted) {
        s.post.set_tab(key, tab as u8);
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let parties = case_name(s, &labels, i);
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
        super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(e.clone())));
    }
    let can_exit = crate::window::desk::seats::venue_form_of(&x, s.seat_items.get(i).map_or("", |it| it.track.as_str())).is_some();
    let busy = s.worker.busy() || s.accepting.is_some();
    let mut act = None;
    if matches!(stage, Stage::InHand | Stage::Disputed) && s.resolved.get(i).is_some_and(|r| r.apart()) && crate::window::desk::common::banner(ui, false, t(Key::QuoteNotOwn), can_exit.then(|| t(Key::OffersResign))) && !busy {
        act = Some(CaseAct::Exit);
    }
    let reading = if offer { offer_reading(s, i) } else { None };
    if reading.as_ref().is_some_and(|r| r.decision == offers::Decision::QuoteApart) {
        crate::window::desk::common::banner(ui, false, &super::said(offers::SAYS_QUOTE_APART), None);
    }
    let accept = reading.as_ref().map(|r| (r.decision.button_on(), r.contract.clone()));
    let this = |s: &Shell| crate::window::desk::seats::stampable(s).into_iter().find(|y| y.case_id == x.case_id && y.seat == x.seat && s.seat_items.get(i).is_none_or(|it| it.chain_id == y.chain && x.venue_at(it).eq_ignore_ascii_case(&y.contract)));
    let stamp = this(s);
    let close = stamp.clone().filter(|st| !st.self_harm);
    let lapse = stamp.filter(|st| disputed && st.self_harm);
    let ruling = crate::window::desk::verdicts::to_rule(s, i, &x);
    let sent = s.accept_sent.iter().any(|(c, n, _)| *c == x.case_id && *n == x.seat);
    let (glyph, tint, title) = if offer && sent {
        (galeed_ui::icons::Glyph::Inbox, galeed_ui::card::Tint::Blue, t(Key::CasesAcceptSent).to_string())
    } else if stage == Stage::Offer {
        (galeed_ui::icons::Glyph::Inbox, galeed_ui::card::Tint::Blue, state.clone())
    } else if disputed || stage.past() {
        (galeed_ui::icons::Glyph::Warn, galeed_ui::card::Tint::Warn, state.clone())
    } else if fin {
        (galeed_ui::icons::Glyph::Check, galeed_ui::card::Tint::Blue, state.clone())
    } else {
        (galeed_ui::icons::Glyph::Folder, galeed_ui::card::Tint::Ok, t(Key::GuildColInFlight).to_string())
    };
    let claims = crate::case_seats::claims_to_rule(s, i).filter(|_| stage == Stage::InHand).map(|n| if n == 0 { t(Key::ClaimsToRuleNone).to_string() } else { fill1(Key::ClaimsToRule, &n.to_string()) });
    let sub = window.clone().or(claims).unwrap_or_default();
    let amount_words = t(crate::standards::amount_words(&x.code, x.rungs));
    let venue_words = s.seat_items.get(i).map_or_else(|| "—".to_string(), |it| {
        let kind = t(if it.standard { Key::StudioItemStandard } else { Key::StudioItemAddress });
        let track = t(if it.track == galeed_cli::names::TRACK_PERSONAL { Key::CasesTrackPersonal } else { Key::CasesTrackGuild });
        format!("{kind} · {track}")
    });
    let amount = amount_line(s, s.seat_items.get(i).map_or(0, |it| it.chain_id), &x).whole;
    let named = |a: &str| labels.iter().find(|(k, _)| *k == crate::roster::written_address(a)).map(|(_, l)| l.clone()).filter(|l| !l.is_empty()).unwrap_or_else(|| crate::window::desk::chat::short(a));
    let two_parties: Vec<(&str, String)> = match crate::standards::sides(&x.code, &x.parties) {
        Some(sides) => sides.into_iter().map(|(r, a)| (t(r.name), named(a))).collect(),
        None => {
            let mut seen: Vec<String> = Vec::new();
            for a in &x.parties {
                let w = crate::roster::written_address(a);
                if !seen.contains(&w) {
                    seen.push(w);
                }
            }
            let at = |n: usize| x.parties.iter().find(|a| seen.get(n).is_some_and(|w| *w == crate::roster::written_address(a))).map_or_else(|| "\u{2014}".to_string(), |a| named(a));
            vec![(t(Key::ColParties), at(0)), (t(Key::ColParties), at(1))]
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
            } else if stage == Stage::OfferPast {
                if crate::window::desk::keys::write_key(ui, t(Key::CasesDetailClose), galeed_ui::button::Role::Guide, close.is_some() && !busy).clicked() {
                    hit = Some(CaseAct::Close);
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
        let facts: Vec<(&str, galeed_ui::card::Fact)> = std::iter::once((amount_words, galeed_ui::card::Fact::Text(&amount))).chain(two_parties.iter().map(|(k, v)| (*k, galeed_ui::card::Fact::Text(v)))).collect();
        fm.facts(ui, &facts);
        hit
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    venue_data_section(ui, s, i);
    let mut locked = false;
    let version = s.resolved.get(i).and_then(crate::resolve::Resolved::version_words);
    let can_label = s.key().is_some() && labels_bad.is_none();
    let coins = s.tokens_on(s.seat_items.get(i).map_or(0, |it| it.chain_id));
    let credited = |r: &crate::money::Raw| if r.word().is_some() { crate::money::show(&coins, &x.token, r) } else { t(Key::SetNotRead).to_string() };
    let (standby, ruling_fee) = (credited(&x.standby_credited), credited(&x.ruling_credited));
    crate::window::desk::common::section(ui, t(Key::BasicInfo), "", |ui| galeed_ui::card::form(ui, |ui, fm| {
        if fm.go(ui, t(Key::VerdictFrozenVersion), version.as_deref().unwrap_or("—"), version.is_some(), t(Key::SetNotRead)).clicked() {
            locked = true;
        }
        if fm.go(ui, t(Key::CasesNote), &noted(&labels, &x.case_id).unwrap_or_else(|| "\u{2014}".to_string()), can_label, "").clicked() {
            s.case_label = Some((x.case_id.clone(), noted(&labels, &x.case_id).unwrap_or_default()));
        }
        let rows: Vec<(String, String)> = match crate::standards::parties_named(&x.code, &x.parties) {
            Some(rows) => rows.into_iter().map(|(k, a)| (t(k).to_string(), a.to_string())).collect(),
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
        let _ = fm.info(ui, amount_words, galeed_ui::card::Show::Text(&amount));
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
    let (read, check) = galeed_ui::card::form(ui, |ui, fm| {
        let read = fm.go(ui, t(Key::ReaderOpen), "", true, "").clicked();
        let check = checks && crate::window::desk::reader::terms_row(ui, fm, s, &venue, &x.case_id);
        (read, check)
    });
    if read {
        crate::window::desk::reader::open_reader(s, key);
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    if checks {
        if check {
            crate::window::desk::reader::terms_ask(ui.ctx(), s, &venue, &x.case_id);
        }
        crate::window::desk::reader::terms_section(ui, s, &venue, &x.case_id);
    }
    if let Some(r) = &reading {
        offer_rows(ui, s, i, r);
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        crate::window::desk::reader::governing_section(ui, s, &venue, &x.case_id);
    }
    if !fin && !offer {
        crate::window::desk::common::section(ui, t(Key::StampDoes), "", |ui| galeed_ui::card::form(ui, |ui, fm| {
            if !disputed && fm.go(ui, t(Key::CasesDetailOpenVerdict), "", ruling, &grey).clicked() {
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
                send_accept(ui.ctx(), s, &x, contract, false);
            }
        }
        Some(CaseAct::Close) => s.case_confirm = Some(CONFIRM_CLOSE),
        Some(CaseAct::Lapse) => {
            if let Some(st) = this(s) {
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
        let body = vec![seat_name(s, &labels, i), t(Key::CasesConfirmSaysClose).to_string()];
        let rows: Vec<(String, String)> = close.iter().map(|st| (t(Key::CasesDetailClose).to_string(), crate::window::desk::seats::advance_line(ui.ctx(), s, st, &x))).collect();
        let c = crate::window::desk::sheets::Confirm {
            id: "cases.confirm",
            title: t(Key::CasesDetailClose),
            body: &body,
            rows: &rows,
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

fn venue_data_section(ui: &mut egui::Ui, s: &mut Shell, i: usize) {
    let rows = crate::venue_data::rows(s, Some(ui.ctx()), i);
    if rows.is_empty() {
        return;
    }
    crate::window::desk::common::section(ui, t(Key::VenueData), t(Key::VenueDataFrom), |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            for r in &rows {
                let _ = match &r.value {
                    None => fm.info(ui, &r.name, galeed_ui::card::Show::Empty(t(Key::PeekReading))),
                    Some(Err(miss)) => fm.info(ui, &r.name, galeed_ui::card::Show::Mark(galeed_ui::mark::Mark::Warn, miss.word())),
                    Some(Ok(v)) if v.starts_with("0x") => fm.info(ui, &r.name, galeed_ui::card::Show::Copy(v)),
                    Some(Ok(v)) => fm.info(ui, &r.name, galeed_ui::card::Show::Text(v)),
                };
            }
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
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
        galeed_ui::fold::fold(ui, "cases.label.raw", t(Key::ToastDetail), |ui| crate::window::desk::kv(ui, &[(t(raw_key), galeed_ui::kv::Val::mono(&who))]));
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
            let why = crate::actions::Refusal::named(why);
            super::fault(ui, super::Unread::detailed(Key::RefusalChainUnreadable, super::refusal_sentence(&why), &why));
        } else {
            s.chain_down(why);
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

fn gone_words(s: &Shell) -> Key {
    if s.reading_now(READ_CHAIN) || (!s.cases_read && s.chain_says.is_none()) {
        Key::PeekReading
    } else if crate::deskcore::cases::not_all_read(s) {
        Key::U4ChainUnread
    } else {
        Key::CasesDetailGone
    }
}

fn dispatch_page(ui: &mut egui::Ui, s: &mut Shell, key: &str) {
    super::detail_title(ui, t(Key::DispatchTitle));
    if s.dispatch_on(key).is_none() {
        kit_empty(ui, t(gone_words(s)));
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



fn offer_rows(ui: &mut egui::Ui, s: &mut Shell, i: usize, r: &OfferReading) {
    let Some(seat) = s.seats.get(i).cloned() else { return };
    let coins = s.tokens_on(s.seat_items.get(i).map_or(0, |it| it.chain_id));
    let money = |raw: &crate::money::Raw| crate::money::show(&coins, &seat.token, raw);
    let standby = r.fees.standby.as_ref().map_or_else(|| t(Key::SetNotRead).to_string(), money);
    let litigation = r.fees.litigation.as_ref().map_or_else(|| t(Key::SetNotRead).to_string(), money);
    let litigation_note = if r.fees.litigation_says != offers::LITIGATION_READ { super::said(r.fees.litigation_says) } else { String::new() };
    let cap = r.fees.cap_in_token.as_ref().map(|c| (money(c), c.word().zip(seat.amount.word()).is_some_and(|(c, a)| c != [0u8; 32] && a > c)));
    let said = (!matches!(r.decision, offers::Decision::ByHand | offers::Decision::SendNow | offers::Decision::QuoteApart)).then(|| super::said(r.decision.says()));
    let sent = s.accept_sent.iter().find(|(c, n, _)| *c == seat.case_id && *n == seat.seat).map(|(_, _, tx)| tx.clone());
    let unsent = crate::deskcore::accept::why_unsent(s, &seat).map(super::refusal_sentence);
    crate::window::desk::common::section(ui, t(Key::WatchGroupOffers), "", |ui| galeed_ui::card::form(ui, |ui, fm| {
        let _ = fm.info(ui, t(Key::WalletExpectedStandby), galeed_ui::card::Show::Text(&standby));
        fm.row_with(ui, None, t(Key::WalletExpectedLitigation), &litigation_note, galeed_ui::card::Value::Text(&litigation), |_| {});
        if let Some((c, over)) = &cap {
            let over_words = format!("{c} · {}", t(Key::OffersOverCap));
            let shown = if *over { galeed_ui::card::Show::Mark(galeed_ui::mark::Mark::Warn, &over_words) } else { galeed_ui::card::Show::Text(c) };
            let _ = fm.info(ui, t(crate::standards::field_words(&seat.code, crate::amanah::field::AMOUNT_CAP[0]).unwrap_or(Key::StudioFieldAmountCap)), shown);
        }
        if let Some(l) = &r.lapse {
            let (name, words) = l.split_once(':').map_or((t(Key::StudioFieldLapseDefault), l.as_str()), |(a, b)| (a.trim(), b.trim()));
            let _ = fm.info(ui, name, galeed_ui::card::Show::Text(words));
        }
        if let Some(w) = &said {
            fm.note(ui, w);
        }
        if let Some(w) = &unsent {
            fm.note(ui, w);
        }
        if let Some(tx) = &sent {
            let _ = fm.info(ui, t(Key::OffersSent), galeed_ui::card::Show::Short(tx));
        }
    }));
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
        let word = |x: &watch::Seat| state_said(x, Stage::of(x, now)).1;
        assert_eq!(word(&x), t(Key::ResignRefused));
        let y = watch::Seat { accepted: 1, ..x };
        assert_eq!(word(&y), state_word_of(resigned));
        assert_ne!(word(&y), t(Key::ResignRefused));
    }

    #[test]
    fn a_seat_past_its_window_and_not_final_reads_expired_as_it_is_stampable() {
        let seated = galeed_venue::seat::STATES[0];
        let x = watch::Seat { state_name: seated.to_string(), accepted: 1, window_end: 100, ..watch::Seat::default() };
        let (before, after) = (crate::chaintime::ChainNow::at(50), crate::chaintime::ChainNow::at(200));
        let said = |x: &watch::Seat, now| state_said(x, Stage::of(x, now));
        use galeed_ui::palette::Tone;
        assert_eq!(said(&x, before), (Tone::Ok, state_word_of(seated)));
        assert_eq!(said(&x, after), (Tone::Warn, t(Key::BoardExpiresPast).to_string()), "victim: an expired seat marked green, as if all were well");
        let offer = watch::Seat { accepted: 0, ..x.clone() };
        assert_eq!(said(&offer, before), (Tone::Blue, t(Key::WatchGroupOffers).to_string()), "one not accepted is not seated");
        assert_eq!(said(&offer, after), (Tone::Warn, t(Key::BoardExpiresPast).to_string()));
        assert!(crate::seat_desk::window_passed(&x, after) && !crate::seat_desk::window_passed(&x, before));
        let done = watch::Seat { state_name: galeed_venue::seat::STATES[5].to_string(), ..x };
        assert_eq!(said(&done, after).1, state_word_of(galeed_venue::seat::STATES[5]), "a final seat says its state");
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

fn case_bench(s: &Shell) -> dispatching::Bench {
    use dispatching::{Bench, SAYS_NOT_HIT, SAYS_NO_CASE, SAYS_VERSIONS_UNREAD};
    let Some(i) = crate::verdict::pick_seat(&s.seats, &s.seat_items, &s.pick) else { return Bench::Unread(SAYS_NO_CASE) };
    let (Ok(versions), Some(addr)) = (s.my_versions(), s.account()) else { return Bench::Unread(SAYS_VERSIONS_UNREAD) };
    let Ok(offered) = crate::resolve::offered_here(&s.data, &addr) else { return Bench::Unread(crate::ledger::LINEAGE_UNREAD) };
    let index = crate::resolve::index(&versions, &offered, &|_: &str| None);
    let (seat, Some(item)) = (&s.seats[i], s.seat_items.get(i)) else { return Bench::Unread(SAYS_NO_CASE) };
    crate::resolve::rested(&index, &seat.amanah_hash, &crate::resolve::terms_of(&seat.read, item.chain_id, seat.venue_at(item), &item.code_hash))
        .hit()
        .and_then(|h| index.iter().find(|x| x.entry_id == h.entry_id).and_then(|x| x.body.as_ref()).map(dispatching::bench_of))
        .unwrap_or(Bench::Unread(SAYS_NOT_HIT))
}

fn resolve_pointer(ctx: &egui::Context, s: &mut Shell, pointer: &str) {
    if s.dispatch_pointer.as_ref().is_some_and(|(p, _)| p == pointer) {
        return;
    }
    s.dispatch_pointer = Some((pointer.to_string(), Err(String::new())));
    let wire = crate::publish::guild_wire(&s.data, &s.account().unwrap_or_default(), pointer, &s.line_on(s.dispatch_draft.chain_id));
    let pointer = pointer.to_string();
    crate::desk_action::read(s, Some(ctx), false, crate::desk_task::Read::DispatchPointer, move || {
        let got = dispatching::pointer_candidates(&crate::publish::Line::Wire(&wire), &wire.registry, &pointer);
        Box::new(move |s: &mut Shell| s.dispatch_pointer = Some((pointer, got)))
    });
}

fn check_then_sign(ctx: &egui::Context, s: &mut Shell, seat: String) {
    let (wire, verifier, at) = (s.line_on(s.dispatch_draft.chain_id), s.dispatch_draft.verifier.trim().to_ascii_lowercase(), s.dispatch_at());
    let ctx2 = ctx.clone();
    crate::desk_action::read(s, Some(ctx), true, crate::desk_task::Read::DispatchServing, move || {
        let got = dispatching::sign_at_once(&crate::publish::Line::Wire(&wire), wire.chain_id, &wire.registry, &verifier, &seat);
        Box::new(move |s: &mut Shell| {
            if s.dispatch_at() != at {
                return;
            }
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
    let signed_here = signed_rows(s);
    let doing = signed_here.iter().find(|r| r.hash.eq_ignore_ascii_case(&s.note_hash)).cloned();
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
            let name = crate::verdict::pick_seat(&s.seats, &s.seat_items, &s.pick).map_or_else(|| t(Key::PickNone).to_string(), |i| seat_name(s, &labels, i));
            galeed_ui::card::form(ui, |ui, fm| {
                let _ = fm.info(ui, t(Key::ColCase), galeed_ui::card::Show::Text(&name));
            });
            ui.add_space(galeed_ui::tokens::CARD_GAP);
            if !s.note_hash.is_empty() {
                signed_face(ui, s, doing.as_ref(), &labels, &mut |k| match k {
                    Press::Step(i) => go = Some(i),
                    Press::Again => again = true,
                    Press::Input => export_input = true,
                    Press::Export => export = true,
                });
                return;
            }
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
            let binding_say = crate::keybind::point(s).wanting();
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
                let ready = !party && !s.pick.case_id.trim().is_empty() && !d.verifier.trim().is_empty() && d.deadline != 0;
                if let Some((_, _, said)) = s.dispatch_serving.clone().filter(|(v, _, _)| v.eq_ignore_ascii_case(d.verifier.trim())) {
                    let why = match said.as_str() {
                        dispatching::HELD_NOT_SERVING => t(Key::DispatchServingEnded).to_string(),
                        tok => crate::lang::with_detail(t(Key::DispatchServingUnread), tok),
                    };
                    let asks_guild = no_bench && s.dispatch_hand_pointer.trim().is_empty();
                    let why = if asks_guild { format!("{why}\n{}", crate::lang::fill1(Key::DispatchServingPointer, t(Key::GuildPointerShort))) } else { why };
                    fm.note(ui, &why);
                    fm.free(ui, |ui| {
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
                    if crate::window::desk::keys::write_key(ui, crate::window::desk::member(crate::lang::Key::of_dispatch_go(&(dispatching::STEPS[0]))), galeed_ui::button::Role::Guide, ready).clicked() {
                        check = Some(seat_for.clone());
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
            crate::window::desk::common::results_known(ui, &rows, galeed_ui::motion::key_of(&("dispatch-steps", &s.dispatch_steps.owner)));
        }),
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    signed_list(ui, s, &signed_here);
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

enum Press {
    Step(usize),
    Again,
    Input,
    Export,
}

fn signed_face(ui: &mut egui::Ui, s: &Shell, doing: Option<&dispatching::Signed>, labels: &[(String, String)], pressed: &mut dyn FnMut(Press)) {
    let (zone, idle, next) = (s.zone(), !s.worker.busy(), s.dispatch_steps.next());
    galeed_ui::card::form(ui, |ui, fm| {
        use galeed_ui::card::Value::{Mono, Text};
        fm.row(ui, t(Key::VerdictNote), "", Mono(&crate::window::desk::rail::short(&s.note_hash)));
        match doing {
            Some(r) => {
                fm.row(ui, t(Key::IdSeatVerifier), "", Text(&party_name(labels, &r.verifier)));
                fm.row(ui, t(Key::DispatchDeadline), "", Text(&crate::clock::time_text(r.deadline, zone)));
                if !r.scope_md.trim().is_empty() {
                    fm.row(ui, t(Key::DispatchScope), "", Text(&r.scope_md));
                }
                if !r.protocol.trim().is_empty() {
                    fm.row(ui, t(Key::DeskTaskProtocolHash), "", Mono(&crate::window::desk::rail::short(&r.protocol)));
                }
            }
            None => fm.free(ui, |ui| crate::window::desk::common::fault_line(ui, &super::said(dispatching::R_NOTE_UNKEPT))),
        }
        fm.keys(ui, |ui| {
            use crate::window::desk::keys::{key, write_key};
            use galeed_ui::button::Role::{Guide, Secondary};
            if let Some(i) = next.filter(|i| *i > 0) {
                if write_key(ui, crate::window::desk::member(crate::lang::Key::of_dispatch_go(&(dispatching::STEPS[i]))), Guide, doing.is_some()).clicked() {
                    pressed(Press::Step(i));
                }
            }
            if key(ui, t(Key::DispatchAgain), Secondary, idle).clicked() {
                pressed(Press::Again);
            }
            if key(ui, t(Key::AuditInputExport), Secondary, idle).clicked() {
                pressed(Press::Input);
            }
            if key(ui, t(Key::DispatchExport), Secondary, doing.is_some()).clicked() {
                pressed(Press::Export);
            }
        });
    });
}

fn signed_rows(s: &Shell) -> Vec<dispatching::Signed> {
    let rows = s.ledger.as_ref().and_then(|l| l.rows().ok()).unwrap_or(&[]);
    dispatching::signed_for(&s.data, &s.account().unwrap_or_default(), &s.pick.case_id, rows)
}

fn signed_list(ui: &mut egui::Ui, s: &mut Shell, signed: &[dispatching::Signed]) {
    let zone = s.zone();
    let cols = [Col::new(t(Key::VerdictNote)), Col::new(t(Key::IdSeatVerifier)), Col::new(t(Key::DispatchDeadline)), Col::new(t(Key::ColState))];
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let row_of = |i: usize| {
        let r = &signed[i];
        let state = match (&r.entry, r.anchored) {
            (None, _) => Key::DispatchSignedOnly,
            (Some(_), false) => Key::DispatchMintedOnly,
            (Some(_), true) => Key::LampAnchored,
        };
        vec![Cell::Mono(crate::window::desk::rail::short(&r.hash)), party_cell(&labels, &r.verifier), Cell::Text(crate::clock::time_text(r.deadline, zone)), Cell::Note(t(state).to_string())]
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
        s.dispatch_in_flight = Some(s.dispatch_at());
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
#[path = "../../tests/window_desk/desk_standards_tests.rs"]
mod standards_tests;

#[cfg(test)]
#[path = "../../tests/window_desk/desk_venue_data_tests.rs"]
mod venue_data_tests;

#[cfg(test)]
pub(crate) use crate::deskcore::cases::clear_chain;
