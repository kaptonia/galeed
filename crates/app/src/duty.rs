use crate::notify::{Go, Note};
use crate::stage::Stage;
use crate::state::Shell;
use galeed::json::Value;


pub fn join(parts: &[&str]) -> String {
    parts.join(crate::lang::DETAIL_JOIN)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Unanchored,
    DispatchDeadline,
    Offer,
    WithdrawStale,
    Window,
    OverCap,
    Disagreement,
    AuditAlert,
    Advance,
    Claimable,
    DualPublish,
    GuildVenue,
    Submission,
    Moved,
    Silence,
    Lapse,
    SubPending,
    PoolCheck,
    Engaged,
    Proposal,
    NoteDeadline,
    PassWindow,
    ReportGate,
    ReportMissing,
    ReportUncommitted,
    Served,
    Owed,
    Unlisted,
}

impl Item {
    pub fn title(self) -> crate::lang::Key {
        crate::lang::Key::of_duty_item(self.name()).unwrap_or(crate::lang::Key::RefusalOther)
    }

    pub fn act(self) -> crate::lang::Key {
        crate::lang::Key::of_duty_act(self.name()).unwrap_or(crate::lang::Key::RefusalOther)
    }

    pub const JUDGE: [Item; 14] = [
        Item::Unanchored,
        Item::DispatchDeadline,
        Item::Offer,
        Item::WithdrawStale,
        Item::Window,
        Item::OverCap,
        Item::Disagreement,
        Item::AuditAlert,
        Item::Advance,
        Item::Claimable,
        Item::DualPublish,
        Item::GuildVenue,
        Item::Submission,
        Item::SubPending,
    ];
    pub const GUILD: [Item; 7] = [Item::Moved, Item::Silence, Item::Lapse, Item::SubPending, Item::PoolCheck, Item::Engaged, Item::Proposal];
    pub const VERIFIER: [Item; 8] = [Item::NoteDeadline, Item::PassWindow, Item::ReportGate, Item::ReportMissing, Item::ReportUncommitted, Item::Served, Item::Owed, Item::Unlisted];

    pub const fn name(self) -> &'static str {
        match self {
            Item::Unanchored => "unanchored",
            Item::DispatchDeadline => "dispatch-deadline",
            Item::Offer => "offer",
            Item::WithdrawStale => "withdraw-stale",
            Item::Window => "window",
            Item::OverCap => "over-cap",
            Item::Disagreement => "disagreement",
            Item::AuditAlert => "audit",
            Item::Advance => "advance-due",
            Item::Claimable => "claimable",
            Item::DualPublish => "publish",
            Item::GuildVenue => "guild-venue",
            Item::Submission => "committed",
            Item::Moved => "moved",
            Item::Silence => "silence",
            Item::Lapse => "lapse",
            Item::SubPending => "sub-pending",
            Item::PoolCheck => "pool-check",
            Item::Engaged => "engaged",
            Item::Proposal => "proposal",
            Item::NoteDeadline => "note-deadline",
            Item::PassWindow => "pass-window",
            Item::ReportGate => "report-gate",
            Item::ReportMissing => "report-missing",
            Item::ReportUncommitted => "report-uncommitted",
            Item::Served => "served-pending",
            Item::Owed => "served-owed",
            Item::Unlisted => "served-unlisted",
        }
    }

    pub fn of_seat(seat: &str) -> &'static [Item] {
        match seat {
            s if s == crate::state::SEATS[0] => &Item::JUDGE,
            s if s == crate::state::SEATS[1] => &Item::GUILD,
            s if s == crate::state::SEATS[2] => &Item::VERIFIER,
            _ => &[],
        }
    }

    pub fn page(self) -> crate::state::Page {
        use crate::state::Page as P;
        match self {
            Item::Unanchored => P::Ledger,
            Item::DispatchDeadline | Item::Offer | Item::Window | Item::OverCap | Item::Disagreement | Item::Advance | Item::GuildVenue => P::Cases,
            Item::WithdrawStale | Item::Claimable => P::Wallet,
            Item::AuditAlert => P::Alerts,
            Item::DualPublish => P::Studio,
            Item::Submission => P::Verdicts,
            Item::Moved | Item::Lapse | Item::PoolCheck | Item::Engaged | Item::Proposal => P::Guild,
            Item::SubPending => P::Tools,
            Item::Silence => P::Home,
            Item::NoteDeadline | Item::ReportMissing => P::Tasks,
            Item::PassWindow => P::Pass,
            Item::ReportGate | Item::ReportUncommitted => P::Report,
            Item::Served | Item::Owed | Item::Unlisted => P::Subs,
        }
    }
}

pub const NOT_HERE: [(&str, &str); 1] = [("verifier", "claims")];

pub mod source {
    pub const LEDGER: &str = "ledger";
    pub const NOTE: &str = "note-field";
    pub const SEAT_OF: &str = "seat-window";
    pub const CHAIN: &str = "chain";
    pub const AUDIT: &str = "self-audit";
    pub const REGISTRY: &str = "registry";
    pub const ROSTER: &str = "roster";
    pub const BOOK: &str = "guild-book";
    pub const PASS: &str = "pass-field";
    pub const REPORTS: &str = "reports";
    pub const SERVED: &str = "served";
    pub const WALLET: &str = "wallet";
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub item: Item,
    pub subject: String,
    pub due: Option<u64>,
    pub count: u64,
    pub source: &'static str,
    pub detail: String,
    pub amount: Option<(u64, String, crate::money::Raw)>,
    pub key: String,
    pub case: Option<(String, Option<u64>)>,
    pub chain: Option<u64>,
    pub quote_apart: bool,
}

impl Row {
    fn new(item: Item, subject: impl Into<String>, due: Option<u64>, count: u64, source: &'static str, detail: impl Into<String>) -> Row {
        let subject = subject.into();
        let key = match due {
            Some(d) => join(&[item.name(), &subject, &d.to_string()]),
            None => join(&[item.name(), &subject]),
        };
        Row { item, subject, due, count, source, detail: detail.into(), amount: None, key, case: None, chain: None, quote_apart: false }
    }

    fn on_case(mut self, case_id: &str, seat: Option<u64>) -> Row {
        self.case = Some((case_id.to_string(), seat));
        self
    }

    fn on_chain(mut self, chain: u64) -> Row {
        self.chain = (chain != 0).then_some(chain);
        self
    }

    fn on_a_quote_apart(mut self, apart: bool) -> Row {
        self.quote_apart = apart;
        self
    }

    fn with_amount(mut self, chain: u64, token: &str, amount: crate::money::Raw) -> Row {
        self.amount = Some((chain, token.to_string(), amount));
        self
    }

    fn keyed(mut self, key: String) -> Row {
        self.key = key;
        self
    }
}

pub fn to_submit(signed: &[String], committed: Option<&[String]>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for n in signed {
        if !out.iter().chain(committed.unwrap_or_default()).any(|x| x.eq_ignore_ascii_case(n)) {
            out.push(n.clone());
        }
    }
    out
}


pub fn committed_block(extra: &Extra, note: &str) -> Option<u64> {
    extra.committed_at.iter().find(|(n, _)| n.eq_ignore_ascii_case(note)).map(|(_, b)| *b)
}

pub const POOL: &str = "pool";
pub const POOL_UNREAD: &str = "pool-unread";
pub const SERVED_UNREAD: &str = "served-unread";

#[derive(Clone, Debug, Default)]
pub struct Extra {
    pub committed: Option<Vec<String>>,
    pub committed_at: Vec<(String, u64)>,
    pub says: Vec<String>,
    pub last: u64,
}

pub fn rows(s: &Shell, chain: Option<u64>, wall: u64) -> Vec<Row> {
    rows_now(s, chain, wall)
}


fn rows_now(s: &Shell, chain: Option<u64>, wall: u64) -> Vec<Row> {
    let Some(me) = s.account() else { return Vec::new() };
    if matches!(s.office(), crate::moves::Office::Retired(_)) {
        return Vec::new();
    }
    let mut out = match s.seat {
        x if x == crate::state::SEATS[0] => judge(s, &me, wall),
        x if x == crate::state::SEATS[1] => guild(s, &me, chain),
        x if x == crate::state::SEATS[2] => verifier(s, &me),
        _ => Vec::new(),
    };
    let mut seen: Vec<String> = Vec::new();
    out.retain(|r| {
        let fresh = !seen.contains(&r.key);
        if fresh {
            seen.push(r.key.clone());
        }
        fresh
    });
    out
}

fn note_case(doc: &Value) -> Option<(String, Option<u64>)> {
    match doc.get(galeed_cli::names::D_CASE)? {
        Value::Str(id) => Some((id.clone(), None)),
        r => Some((r.get(galeed_cli::names::B_ID)?.as_str()?.to_string(), r.get(crate::verdict::body::SEAT).and_then(Value::as_int))),
    }
}

fn chain_at(s: &Shell, i: usize) -> u64 {
    s.seat_items.get(i).map_or(0, |it| it.chain_id)
}

fn judge(s: &Shell, me: &str, wall: u64) -> Vec<Row> {
    let mut out = Vec::new();
    let rows: Vec<crate::ledger::Row> = s.ledger.as_ref().and_then(|r| r.rows().ok().map(<[_]>::to_vec)).unwrap_or_default();
    for r in rows.iter().filter(|r| s.ledger.as_ref().is_some_and(|l| l.awaits(r))) {
        out.push(Row::new(Item::Unanchored, &r.entry_id, None, 1, source::LEDGER, &r.kind));
    }
    for r in rows.iter().filter(|r| r.kind == galeed_papers::literals::DISPATCH) {
        let [_s, _t, _j, _q, _p, k_body, _g] = galeed::envelope::KEYS;
        let Some(note) = galeed::json::read_open(&r.bytes).and_then(|v| v.get(k_body).and_then(|b| b.get(crate::dossier::NOTE_HASH)).and_then(Value::as_str).map(str::to_string)) else { continue };
        let doc = crate::dossier::note_doc(&s.data, me, &note);
        let deadline = doc.as_ref().and_then(|d| match d.get(galeed_cli::names::D_DEADLINE) {
            Some(Value::Int(x)) => Some(*x),
            _ => None,
        });
        let of = doc.as_ref().and_then(note_case);
        if of.as_ref().is_some_and(|(id, _)| s.case_ended(id)) {
            continue;
        }
        if let Some(d) = deadline {
            let row = Row::new(Item::DispatchDeadline, note, Some(d), 0, source::NOTE, String::new());
            out.push(match of {
                Some((id, seat)) => row.on_case(&id, seat),
                None => row,
            });
        }
    }
    for (i, x) in s.seats.iter().enumerate().filter(|(i, _)| !crate::deskcore::cases::kept_at(s, *i)) {
        let twin = s.seats[..i].iter().any(|y| y.seat == x.seat && y.case_id.eq_ignore_ascii_case(&x.case_id));
        let who = if twin { join(&[&x.case_id, &x.seat.to_string(), &chain_at(s, i).to_string(), &x.at]) } else { join(&[&x.case_id, &x.seat.to_string()]) };
        let window = (x.window_end != 0).then_some(x.window_end);
        let chain = chain_at(s, i);
        let stage = s.stage_at(i);
        let apart = s.resolved.get(i).is_some_and(|r| r.apart());
        if stage == Stage::Offer && !apart {
            out.push(Row::new(Item::Offer, &who, window, 0, source::SEAT_OF, x.state_name.clone()).on_case(&x.case_id, Some(x.seat)).on_chain(chain));
        } else if matches!(stage, Stage::InHand | Stage::Disputed) {
            let kind = if apart { "resign" } else if stage == Stage::Disputed { "ruling" } else { "moves-clock" };
            if let Some(w) = window {
                out.push(Row::new(Item::Window, &who, Some(w), 0, source::SEAT_OF, kind).on_case(&x.case_id, Some(x.seat)).on_chain(chain).on_a_quote_apart(apart));
            }
        }
        let cap = s.amount_cap.get(i).cloned().flatten().filter(|_| !stage.ended() && stage != Stage::OfferPast);
        if crate::watch::over_cap(&x.amount, cap.as_deref()) {
            out.push(Row::new(Item::OverCap, &who, None, 0, source::SEAT_OF, String::new()).with_amount(chain, &x.token, x.amount.clone()).on_case(&x.case_id, Some(x.seat)));
        }
    }
    for r in s.watch_rows.iter().filter(|r| r.group == crate::watch::Group::Disagreements) {
        let row = Row::new(Item::Disagreement, &r.about, None, 0, source::CHAIN, r.says.clone());
        out.push(match &r.case {
            Some((id, seat)) => row.on_case(id, Some(*seat)),
            None => row,
        });
    }
    let st = s.audit.state();
    if s.audit.report.is_some() && st != crate::audit::State::Complete {
        let name = st.key().rsplit('.').next().unwrap_or_default();
        out.push(Row::new(Item::AuditAlert, name, None, 0, source::AUDIT, s.audit.last.to_string()).keyed(join(&[Item::AuditAlert.name(), name, &s.audit.last.to_string()])));
    }
    for a in crate::deskcore::seats::stampable(s) {
        out.push(Row::new(Item::Advance, join(&[&a.case_id, &a.seat.to_string()]), None, 0, source::SEAT_OF, a.to.clone()).on_case(&a.case_id, Some(a.seat)));
    }
    for r in s.wallet_rows.iter().filter(|r| r.can_withdraw()) {
        let (contract, token) = (r.contract.to_ascii_lowercase(), r.token.to_ascii_lowercase());
        out.push(Row::new(Item::Claimable, join(&[&r.case_id, &r.seat.to_string(), &token]), None, 0, source::WALLET, String::new()).with_amount(r.chain_id, &r.token, r.claimable.clone()).keyed(join(&[Item::Claimable.name(), &contract, &token, r.claimable.key_part()])));
    }
    for r in crate::wallet::reminders_now(&s.wallet_prefs, &s.wallet_rows, wall) {
        let key = crate::background::WITHDRAW_PREFIX.to_string() + &join(&[&r.contract.to_ascii_lowercase(), &r.token.to_ascii_lowercase(), r.claimable.key_part()]);
        out.push(Row::new(Item::WithdrawStale, join(&[&r.contract, &r.token]), None, r.days, source::WALLET, String::new()).with_amount(r.chain_id, &r.token, r.claimable.clone()).keyed(key));
    }
    if let Some(why) = s.cross_said().filter(|w| !crate::desk_fault::is_state(w)) {
        let v = s.my_versions().ok().and_then(|v| v.last().map(|x| x.entry_id.clone())).unwrap_or_default();
        out.push(Row::new(Item::DualPublish, v, None, 0, source::REGISTRY, why));
    }
    if let Ok(versions) = s.my_versions() {
        let personal: Vec<crate::watch::Item> = versions.iter().filter(|v| v.track == galeed_cli::names::TRACK_PERSONAL).flat_map(|v| crate::watch::declared(&v.body, &v.track)).collect();
        let same = |a: &crate::watch::Item, b: &crate::watch::Item| a.chain_id == b.chain_id && a.standard == b.standard && a.contract.eq_ignore_ascii_case(&b.contract) && a.code_hash.eq_ignore_ascii_case(&b.code_hash);
        let mut seen: Vec<crate::watch::Item> = Vec::new();
        for v in versions.iter().filter(|v| v.track != galeed_cli::names::TRACK_PERSONAL) {
            for it in crate::watch::from_quote_keys(&v.body, &v.track) {
                if personal.iter().any(|p| same(p, &it)) || seen.iter().any(|p| same(p, &it)) {
                    continue;
                }
                let at = if it.standard { it.code_hash.clone() } else { it.contract.clone() };
                out.push(Row::new(Item::GuildVenue, join(&[&it.chain_id.to_string(), &at]), None, 0, source::LEDGER, v.track.clone()));
                seen.push(it);
            }
        }
    }
    for c in s.submissions.iter().filter(|c| !s.case_ended(&c.case_id)) {
        let subject = join(&[&c.case_id, &c.manifest]);
        let key = crate::notify::COMMITTED_PREFIX.to_string() + &subject;
        out.push(Row::new(Item::Submission, subject, None, 0, source::CHAIN, c.by.clone()).keyed(key));
    }
    out.extend(subscriptions(s, me));
    out
}

fn guild(s: &Shell, me: &str, chain: Option<u64>) -> Vec<Row> {
    let mut out = Vec::new();
    let draft = s.roster.draft.clone().unwrap_or_default();
    let o = crate::silence::options(&s.data, me);
    let watch = s.tenure.logs.is_some().then_some(&s.tenure.rows[..]);
    let now = crate::quality::now_of(&s.quality.profiles).or(chain);
    if let Ok(b) = o.clone().and_then(|o| crate::quality::board(&s.data, me, &draft, &s.quality.profiles, watch, now, o.near_secs())) {
        if b.lapses > 0 {
            out.push(Row::new(Item::Lapse, "lapses", None, b.lapses as u64, source::SEAT_OF, b.lapses.to_string()).keyed(join(&[Item::Lapse.name(), &b.lapses.to_string()])));
        }
    }
    for r in &s.tenure.rows {
        let get = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        if get(crate::tenure::key::STATE) != crate::tenure::STATE_OPEN {
            continue;
        }
        out.push(Row::new(Item::Moved, join(&[&get(crate::tenure::key::LISTED), &get(crate::tenure::key::FINAL)]), None, 0, source::REGISTRY, get(crate::tenure::key::PENDING)));
    }
    if let Ok(ws) = o.and_then(|o| crate::silence::all(s.quality.profiles.iter(), o).map_err(str::to_string)) {
        for w in ws {
            let key = crate::silence::note_key(&w);
            out.push(Row::new(Item::Silence, join(&[&w.judge, &w.case]), None, w.silent_days.unwrap_or(0), source::SEAT_OF, w.window_end.to_string()).keyed(key));
        }
    }
    out.extend(subscriptions(s, me));
    if let Some(m) = s.company_mode() {
        for r in crate::company::in_flight(&s.data, me, &m.company) {
            let get = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
            let deadline = match r.get(crate::company::key::DEADLINE) {
                Some(Value::Int(d)) => Some(*d),
                _ => None,
            };
            out.push(Row::new(Item::Proposal, get(crate::company::key::HASH), deadline, 0, source::BOOK, get(crate::company::key::STATE)));
        }
    }
    for x in s.engaged.seen.iter().filter(|x| !x.off.is_empty()) {
        let subject = x.place(s, me);
        out.push(Row::new(Item::Engaged, subject, None, 0, source::REGISTRY, x.said(s).join(crate::lang::t(crate::lang::Key::RefusalDetailJoin))).keyed(x.key()));
    }
    if !draft.judges.is_empty() {
        match crate::panel::pool_ready(&s.panel, &s.data, me, s.wire.chain_id, &draft.judges) {
            Some(Err(why)) => out.push(Row::new(Item::PoolCheck, POOL_UNREAD, None, 0, source::ROSTER, why.clone()).keyed(join(&[Item::PoolCheck.name(), POOL_UNREAD, &why]))),
            Some(Ok(standings)) if !standings.iter().any(|(_, st)| *st == crate::roster::Standing::Unread) => {
                let ready = crate::panel::ready_of(&standings).len();
                if !crate::panel::pool_open(ready) {
                    out.push(Row::new(Item::PoolCheck, POOL, None, ready as u64, source::ROSTER, ready.to_string()).keyed(join(&[Item::PoolCheck.name(), &ready.to_string()])));
                }
            }
            _ => {}
        }
    }
    out
}

pub fn tasks_left(s: &Shell) -> usize {
    let Some(me) = s.account().filter(|_| s.seat == crate::state::SEATS[2]) else { return 0 };
    crate::kept::held("duty.tasks-left", &me, || {
        let signed: Vec<String> = crate::reports::signed(&s.data, &me).map(|v| v.into_iter().map(|(n, _, _)| n).collect()).unwrap_or_default();
        crate::inbox::open_notes(&s.data, &me).unwrap_or_default().iter().filter(|n| !signed.contains(&n.hash)).count()
    })
}

fn verifier(s: &Shell, me: &str) -> Vec<Row> {
    let mut out = Vec::new();
    let queue = crate::inbox::open_notes(&s.data, me).unwrap_or_default();
    let signed: Vec<String> = crate::reports::signed(&s.data, me).map(|v| v.into_iter().map(|(n, _, _)| n).collect()).unwrap_or_default();
    for note in &queue {
        out.push(Row::new(Item::NoteDeadline, &note.hash, Some(note.deadline), 0, source::NOTE, note.judge.clone()));
        if !signed.contains(&note.hash) {
            out.push(Row::new(Item::ReportMissing, &note.hash, None, 0, source::REPORTS, String::new()));
        }
    }
    for (note, issued, _) in crate::passes::all(&s.data, me).unwrap_or_default() {
        let to = galeed::json::read_open(&issued.pass).and_then(|v| v.get(galeed_cli::names::D_WINDOW).cloned()).and_then(|w| match w.get(galeed_cli::names::D_TO) {
            Some(Value::Int(t)) => Some(*t),
            _ => None,
        });
        if let Some(t) = to {
            out.push(Row::new(Item::PassWindow, issued.hash(), Some(t), 0, source::PASS, note));
        }
    }
    if let Some(last) = s.desk.last.as_ref().filter(|d| d.what == crate::work::DeskWhat::Gate) {
        let red = last.gate.as_ref().and_then(|g| g.get("items")).and_then(|x| match x {
            Value::Arr(a) => Some(a.iter().filter(|i| i.get("ok") == Some(&Value::Bool(false))).count()),
            _ => None,
        });
        if !last.ok || red.unwrap_or(0) > 0 {
            out.push(Row::new(Item::ReportGate, "gate", None, red.unwrap_or(0) as u64, source::REPORTS, last.says.clone()));
        }
    }
    if let Ok(signed) = crate::reports::signed(&s.data, me) {
        let notes: Vec<String> = signed.into_iter().map(|(note, _, _)| note).collect();
        for n in to_submit(&notes, s.duty_extra.committed.as_deref()) {
            out.push(Row::new(Item::ReportUncommitted, &n, None, 0, source::CHAIN, String::new()));
        }
    }
    match crate::served::rows(&s.data, me) {
        Ok(rows) => {
            for r in rows.into_iter().filter(|r| r.state == crate::served::State::Pending) {
                out.push(Row::new(Item::Served, &r.invitation.from, None, 0, source::SERVED, r.invitation.seat.clone()));
            }
        }
        Err(why) => out.push(Row::new(Item::Served, SERVED_UNREAD, None, 0, source::SERVED, why.to_string()).keyed(join(&[Item::Served.name(), SERVED_UNREAD, &why.to_string()]))),
    }
    if let Some(l) = crate::served::listed(&s.data, me) {
        if let Some(owed) = l.owed.list().filter(|_| l.signed_by(s.key())) {
            out.push(Row::new(Item::Owed, &l.current, None, owed.len() as u64, source::REGISTRY, String::new()));
        }
        for e in l.elements.iter().filter(|e| l.said.serves().contains(&e.element)) {
            let detail = match &e.names_me {
                galeed_cli::service::Counter::Mutual => continue,
                galeed_cli::service::Counter::Unread(tok) => join(&[e.names_me.name(), tok]),
                other => other.name().to_string(),
            };
            out.push(Row::new(Item::Unlisted, &e.element, None, 0, source::REGISTRY, detail));
        }
    }
    out
}

fn subscriptions(s: &Shell, me: &str) -> Vec<Row> {
    let Ok(subs) = crate::panel::subs(&s.data, me) else { return Vec::new() };
    subs.iter()
        .filter_map(|sub| {
            let state = crate::panel::sub_state(sub);
            if matches!(state, crate::panel::SUB_LISTED | crate::panel::SUB_RELEASED) {
                return None;
            }
            let detail = match sub.read.as_ref().and_then(|r| r.said.token()) {
                Some(tok) => join(&[state, tok]),
                None => state.to_string(),
            };
            Some(Row::new(Item::SubPending, &sub.addr, None, 0, source::REGISTRY, detail))
        })
        .collect()
}

pub fn notes(rows: &[Row], chain: Option<u64>, times: &[(u64, u64)], coins: &dyn Fn(u64) -> crate::tokens::Coins) -> Vec<Note> {
    rows.iter()
        .filter(|r| match r.due {
            Some(d) => r.chain.and_then(|c| times.iter().find(|(x, _)| *x == c).map(|(_, t)| *t)).or(chain).is_some_and(|now| now >= d),
            None => true,
        })
        .map(|r| Note {
            key: r.key.clone(),
            title: crate::lang::t(r.item.title()).to_string(),
            body: {
                let said = match &r.amount {
                    Some((chain, token, raw)) => crate::money::show(&coins(*chain), token, raw),
                    None => r.detail.clone(),
                };
                let body = if said.is_empty() { r.subject.clone() } else { format!("{} · {}", r.subject, said) };
                if r.quote_apart { format!("{} · {body}", crate::lang::t(crate::lang::Key::QuoteNotOwn)) } else { body }
            },
            go: crate::notify::target_of(&r.key),
        })
        .collect()
}

pub fn go_of(r: &Row) -> Go {
    crate::notify::target_of(&r.key)
}

pub const REFRESH_EVERY: u64 = 300;

pub const READ_UNCOMMITTED: crate::desk_task::Read = crate::desk_task::Read::DutyUncommitted;
pub const READ_CHAIN_TIME: crate::desk_task::Read = crate::desk_task::Read::DutyChainTime;
pub const READ_PROFILES: crate::desk_task::Read = crate::desk_task::Read::DutyProfiles;
pub const READ_SUBS: crate::desk_task::Read = crate::desk_task::Read::DutySubscriptions;
pub const READ_SERVED: crate::desk_task::Read = crate::desk_task::Read::DutyServed;

#[cfg(test)]
mod tests {
    #[test]
    fn a_report_is_submitted_only_when_the_chain_was_read_to_hold_it() {
        let signed: Vec<String> = ["0xa", "0xb", "0xc"].iter().map(|s| s.to_string()).collect();
        assert_eq!(super::to_submit(&signed, None), signed, "before the read: all");
        assert_eq!(super::to_submit(&signed, Some(&["0xA".to_string()])), vec!["0xb".to_string(), "0xc".to_string()], "only the one read as committed leaves");
        let again: Vec<String> = signed.iter().cloned().chain(["0xa".to_string()]).collect();
        assert_eq!(super::to_submit(&again, None), signed, "one signed anew after a key change is one report to submit; victim: a verifier told twice as many wait");
        assert_eq!(super::to_submit(&signed, Some(&[])), signed, "a read that found none, or failed for each: all still to submit");
    }

    use super::*;

    #[test]
    fn the_duty_table_lists_every_signed_report_before_the_read_lands() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[7u8; 16], "verifier");
        let mut s = Shell::new(d);
        s.seat = crate::state::SEATS[2];
        s.seat_key = Some(me.clone());
        let account = s.account().expect("本席有当前钥");
        let book = galeed_store::places::papers_dir(&s.data, &account).expect("核验席有文书目录").join(galeed_store::places::fixed::REPORTS);
        let signed = |note: &str| Value::Obj(vec![(crate::reports::key::EVIDENCE.to_string(), Value::Str("0xe".into())), (crate::reports::key::NOTE_HASH.to_string(), Value::Str(note.into()))]);
        crate::kept::rewrite(&crate::kept::changing(), &book, &Value::Obj(vec![(crate::reports::key::ROWS.to_string(), Value::Arr(vec![signed("0xaa"), signed("0xbb")]))])).expect("签过的两份落盘");
        let uncommitted = |s: &Shell| -> Vec<String> { rows_now(s, None, 0).into_iter().filter(|r| r.item == Item::ReportUncommitted).map(|r| r.subject).collect() };
        assert_eq!(uncommitted(&s), vec!["0xaa".to_string(), "0xbb".to_string()], "未读即全列");
        s.duty_extra.committed = Some(vec!["0xAA".to_string()]);
        assert_eq!(uncommitted(&s), vec!["0xbb".to_string()], "读到之后只余链上没有的");
    }

    #[test]
    fn the_pool_row_is_said_only_of_a_pool_read_whole() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[9u8; 16], "guild");
        let mut s = Shell::new(d);
        s.seat = crate::state::SEATS[1];
        s.seat_key = Some(me.clone());
        let g = s.account().expect("本席有当前钥");
        let judge = "0xd99fe5db8c992c2df6a5c37f1cb00c854218eda3";
        s.roster.draft = Some(crate::roster::Draft { judges: vec![crate::roster::Judge { addr: judge.into(), since: String::new(), carried: Vec::new() }], ..crate::roster::Draft::default() });
        let chain = s.wire.chain_id;
        let names = crate::panel::pool_names(&s.roster.draft.clone().unwrap().judges);
        let pool_rows = |s: &Shell| -> Vec<(String, String)> { super::guild(s, &g, None).into_iter().filter(|r| r.item == Item::PoolCheck).map(|r| (r.subject, r.detail)).collect() };
        assert!(pool_rows(&s).is_empty(), "未判即无行");
        s.panel.seats = vec![(names.clone(), chain, Err("chain-read".into()))];
        assert_eq!(pool_rows(&s), vec![(POOL_UNREAD.to_string(), "chain-read".to_string())], "判不成即具名一行");
        let row = |why| galeed_cli::v4::SeatRow { listed: judge.into(), final_addr: judge.into(), why };
        let seats = |why| galeed_cli::v4::Seats { members: Vec::new(), rows: vec![row(why)], excluded: Vec::new(), roots: Vec::new(), missed: false };
        s.panel.seats = vec![(names.clone(), chain, Ok(seats(Some(galeed_cli::names::EXCLUDE_UNANCHORED))))];
        assert_eq!(pool_rows(&s), vec![("pool".to_string(), "0".to_string())], "判过而无人上面板即一行");
        s.panel.seats = vec![(names, chain, Ok(seats(None)))];
        if crate::panel::pool_open(1) {
            assert!(pool_rows(&s).is_empty(), "有人上面板即无行");
        }
    }

    #[test]
    fn the_duty_items_are_the_registers_closed_set() {
        let reg = galeed::literals::parse(galeed::literals::REGISTRY_TEXT).expect("the register reads");
        let mut registered: Vec<&str> = reg.entries.iter().filter(|e| e.role == "duty-item").map(|e| e.literal.as_str()).collect();
        let mut listed: Vec<&str> = Item::JUDGE.iter().chain(Item::GUILD.iter()).chain(Item::VERIFIER.iter()).map(|i| i.name()).collect();
        registered.sort_unstable();
        listed.sort_unstable();
        listed.dedup();
        assert_eq!(registered, listed);
    }

    fn row(due: Option<u64>) -> Row {
        Row::new(Item::NoteDeadline, "0xabc", due, 0, source::NOTE, "")
    }

    #[test]
    fn a_deadline_is_said_only_when_chain_time_has_reached_it() {
        assert!(notes(&[row(Some(100))], Some(99), &[], &|_| Default::default()).is_empty(), "未到");
        assert_eq!(notes(&[row(Some(100))], Some(100), &[], &|_| Default::default()).len(), 1, "到了那一秒即说");
        assert!(notes(&[row(Some(100))], None, &[], &|_| Default::default()).is_empty(), "没有链时即不判到期");
        assert_eq!(notes(&[row(None)], None, &[], &|_| Default::default()).len(), 1, "没有期限的一件出现即说");
    }

    #[test]
    fn a_case_rows_deadline_reads_the_time_of_its_own_chain() {
        let on = |c: u64| row(Some(100)).on_chain(c);
        let times = [(1, 99), (10, 100)];
        assert!(notes(&[on(1)], Some(100), &times, &|_| Default::default()).is_empty(), "the case's own chain has not reached it");
        assert_eq!(notes(&[on(10)], Some(99), &times, &|_| Default::default()).len(), 1, "the case's own chain has");
        assert_eq!(notes(&[on(11)], Some(100), &times, &|_| Default::default()).len(), 1, "a chain with no time of its own falls to the first");
        assert!(notes(&[on(11)], None, &times, &|_| Default::default()).is_empty());
        assert_eq!(notes(&[row(Some(100))], Some(100), &times, &|_| Default::default()).len(), 1, "a row with no chain reads the first");
    }

    #[test]
    fn the_name_of_a_deadline_carries_the_deadline_so_a_moved_one_is_a_new_one() {
        assert_eq!(row(Some(100)).key, "note-deadline:0xabc:100");
        assert_eq!(row(None).key, "note-deadline:0xabc");
        assert_eq!(crate::notify::target_of(&Row::new(Item::Submission, "c:m", None, 0, source::CHAIN, "").keyed("committed:c:m".into()).key), Go::Verdicts);
    }

    #[test]
    fn no_seat_lists_the_backup() {
        for seat in crate::state::SEATS {
            assert!(Item::of_seat(seat).iter().all(|i| i.page() != crate::state::Page::Settings && i.name() != "backup-lag"), "{seat}");
        }
    }

    #[test]
    fn a_row_about_one_case_carries_it() {
        use galeed::json::Value;
        let id = format!("0x{:064x}", 9u64);
        let reference = Value::Obj(vec![(galeed_cli::names::D_CASE.to_string(), crate::verdict::subject_ref(1, &format!("0x{}", "44".repeat(20)), &format!("0x{}", "55".repeat(32)), &id, 3))]);
        assert_eq!(note_case(&reference), Some((id.clone(), Some(3))), "主语引用:案件号与席位");
        let bare = Value::Obj(vec![(galeed_cli::names::D_CASE.to_string(), Value::Str(id.clone()))]);
        assert_eq!(note_case(&bare), Some((id.clone(), None)), "只有案件号");
        assert_eq!(note_case(&Value::Obj(Vec::new())), None);
        let (_turn, d, me) = crate::desk_port::bench::vault(&[9u8; 16], "judge");
        let mut s = Shell::new(d);
        s.seat = crate::state::SEATS[0];
        s.seat_key = Some(me.clone());
        s.seats = vec![crate::watch::Seat { case_id: id.clone(), seat: 4, state_name: galeed_venue::seat::STATES[0].to_string(), window_end: 2_000, ..crate::watch::Seat::default() }];
        let item = crate::watch::Item::default();
        s.watch_rows = vec![
            crate::watch::Row { group: crate::watch::Group::Disagreements, about: id.clone(), says: "x".into(), item: Some(item.clone()), case: Some((id.clone(), 4)) },
            crate::watch::Row { group: crate::watch::Group::Disagreements, about: format!("0x{}", "66".repeat(20)), says: "y".into(), item: Some(item), case: None },
        ];
        s.chain_now = crate::chaintime::ChainNow::at(1_000);
        let rows = judge(&s, &me, 1_000);
        let offer = rows.iter().find(|r| r.item == Item::Offer).expect("待接单");
        assert_eq!(offer.case, Some((id.clone(), Some(4))));
        let mut disagree: Vec<_> = rows.iter().filter(|r| r.item == Item::Disagreement).map(|r| r.case.clone()).collect();
        disagree.sort();
        assert_eq!(disagree, vec![None, Some((id, Some(4)))], "说一席的带它,说场所的不带");
    }

    #[test]
    fn a_seat_past_its_window_has_no_accept_or_window_row() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[7u8; 16], "judge");
        let mut s = Shell::new(d);
        s.seat = crate::state::SEATS[0];
        s.seat_key = Some(me.clone());
        let seat = |case: u64, accepted: u64| crate::watch::Seat { case_id: format!("0x{case:064x}"), state_name: galeed_venue::seat::STATES[0].to_string(), accepted, window_end: 2_000, ..crate::watch::Seat::default() };
        s.seats = vec![seat(1, 0), seat(2, 1)];
        let kinds = |s: &Shell| judge(s, &me, 1_000).into_iter().filter(|r| matches!(r.item, Item::Offer | Item::Window)).count();
        s.chain_now = crate::chaintime::ChainNow::at(1_500);
        assert_eq!(kinds(&s), 2, "窗口未过:待接单与席位窗口到期各一行");
        s.chain_now = crate::chaintime::ChainNow::at(2_500);
        assert_eq!(kinds(&s), 0, "窗口过了:两行都不出,只剩待推进");
        s.chain_now = crate::chaintime::ChainNow::default();
        assert_eq!(kinds(&s), 2, "链上时间没读到:照现行");
    }
}
