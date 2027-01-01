use galeed_ui::palette::{c, C};
use crate::lang::{t, fill1, Key};
use crate::state::Shell;
use crate::wallet::{self, Plan};
use galeed_ui::mark::Mark;
use galeed_ui::palette::Tone;
use galeed_ui::own::table::{Cell, Col};

pub fn show(ui: &mut egui::Ui, s: &mut Shell) {
    let refresh = super::head_as(ui, s, &[(t(Key::GuildRefresh), galeed_ui::button::Role::Secondary)]);
    if refresh == Some(0) {
        s.wallet_refresh(Some(ui.ctx()), true);
    }
    s.wallet_current();
    if let Some(why) = s.wallet_says {
        super::fault(ui, super::Unread::detailed(Key::WalletUnread, super::said(why), &crate::actions::Refusal::named(why.to_string())));
    }
    if let Some(why) = &s.wallet_unwritten {
        super::fault(ui, super::Unread::headed(Key::of_said(wallet::SEEN_UNWRITTEN).unwrap_or(Key::RefusalOther), &crate::actions::Refusal::named(why.to_string())));
    }
    if let Some(crate::desk_nav::Frame::Deployment(key)) = s.nav.top(crate::state::Page::Wallet).cloned() {
        return match place_of(s, &key) {
            Some((i, at)) => deployment(ui, s, i, at),
            None if !crate::deskcore::cases::whole(s) => galeed_ui::states::empty(ui, galeed_ui::icons::Glyph::Others, t(crate::deskcore::cases::none_said(s, Key::NavGone))),
            None => super::gone(ui),
        };
    }
    if !s.sweeps.is_empty() {
        crate::window::desk::common::section(ui, t(Key::SweepTitle), "", |ui| galeed_ui::card::card(ui, |ui| super::modals::sweep_rows(ui, s)));
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        super::modals::sweep_confirm(ui.ctx(), s);
    }
    gas_card(ui, s);
    let labels: Vec<&str> = TABS.iter().map(|k| t(*k)).collect();
    let mut at = s.wallet_tab.min(TABS.len() - 1);
    crate::window::desk::common::tabs(ui, "wallet.tabs", &labels, &[], &mut at);
    s.wallet_tab = at;
    match at {
        0 => rows_card(ui, s),
        _ => {
            payouts(ui, s);
        }
    }
    ask_card(ui.ctx(), s);
}

const TABS: [Key; 2] = [Key::WalletWithdraw, Key::WalletPayoutCol];

fn gas_card(ui: &mut egui::Ui, s: &mut Shell) {
    if s.wallet_gas.is_empty() {
        return;
    }
    let reading = s.reading_now(crate::desk_task::Read::WalletGas);
    let rows: Vec<(u64, String, String, bool, bool)> = s.wallet_gas.iter().map(|(chain, name, g)| (*chain, name.clone(), match g {
        Ok(w) => crate::own::gas_said(Some(*chain), &crate::window::common::eth_held(*w)),
        Err(e) if e.is_empty() || reading => t(Key::PeekReading).to_string(),
        Err(_) => t(Key::CarryFeeUnread).to_string(),
    }, matches!(g, Ok(0)), matches!(g, Ok(w) if *w > 0))).collect();
    let idle = !s.worker.busy();
    let mut open = None;
    crate::window::desk::common::section(ui, t(Key::IdGas), "", |ui| {
        galeed_ui::card::form(ui, |ui, f| {
            for (chain, name, held, low, some) in &rows {
                f.row_with(ui, low.then_some(Mark::Warn), name, "", galeed_ui::card::Value::None, |ui| {
                    if crate::window::desk::keys::write_key(ui, t(Key::SweepSend), galeed_ui::button::Role::Secondary, *some && idle).clicked() {
                        open = Some(*chain);
                    }
                    ui.label(egui::RichText::new(held).font(galeed_ui::tokens::Type::MonoSmall.font()).color(c(C::Ink)));
                });
            }
        })
    });
    if let Some(chain) = open {
        s.eth_sheet = Some(crate::ethsend::Sheet::new(chain));
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
}

fn frame_of(r: &wallet::Row, case: &str, seat: u64) -> String {
    [wallet::key_of(r), case.to_string(), seat.to_string()].join(wallet::SEP)
}

fn place_of(s: &Shell, key: &str) -> Option<(usize, (String, u64))> {
    let i = s.wallet_rows.iter().position(|r| key.starts_with(&wallet::key_of(r)))?;
    let r = &s.wallet_rows[i];
    let mut rest = key[wallet::key_of(r).len()..].trim_start_matches(wallet::SEP).split(wallet::SEP);
    let asked = rest.next().filter(|c| !c.is_empty()).map(|c| (c.to_string(), rest.next().and_then(|n| n.parse().ok()).unwrap_or(0)));
    Some((i, asked.unwrap_or_else(|| (r.case_id.clone(), r.seat))))
}

fn seats_of(r: &wallet::Row) -> Vec<(String, u64)> {
    let mut out = r.taken.clone();
    out.extend(r.seats.iter().filter(|(c, n, _)| !r.taken_seat(c, *n)).map(|(c, n, _)| (c.clone(), *n)));
    if out.is_empty() {
        out.push((r.case_id.clone(), r.seat));
    }
    out
}

fn waiting_seat(r: &wallet::Row, case: &str, seat: u64) -> bool {
    !r.seats.is_empty() && !r.taken_seat(case, seat)
}

fn named_party(s: &Shell, a: &str) -> String {
    crate::window::addrbook_own::book_name(s, a)
}

fn row_words(s: &Shell, r: &wallet::Row) -> (String, String) {
    let venue = crate::window::desk::cases::venue_named(s, r.chain_id, &r.item_key).unwrap_or_else(|| crate::window::desk::rail::short(&r.contract));
    (crate::venues::on_chain(venue, &s.chains_now(), || crate::window::desk::cases::chain_named(s, r.chain_id)), format!("{} · {}", t(if r.standard { Key::StudioItemStandard } else { Key::StudioItemAddress }), fill1(Key::CasesDetailSeatN, &(r.seat as usize).to_string())))
}


#[derive(Clone, Debug, PartialEq, Eq)]
enum Ask {
    One(String),
    Batch,
    Early(String),
    Settle(String),
}

pub fn status_of(s: &Shell, r: &wallet::Row) -> (Mark, String, String) {
    let first = seats_of(r).into_iter().next().unwrap_or_default();
    seat_status(s, r, &first.0, first.1)
}

fn seat_status(s: &Shell, r: &wallet::Row, case: &str, seat: u64) -> (Mark, String, String) {
    if waiting_seat(r, case, seat) {
        let at = s.seats.iter().position(|x| x.seat == seat && x.case_id.eq_ignore_ascii_case(case) && x.at.eq_ignore_ascii_case(&r.contract));
        let word = at.map_or_else(|| t(Key::WatchGroupOffers).to_string(), |i| crate::window::desk::cases::state_said(&s.seats[i], s.stage_at(i)).1);
        return (Mark::Todo, word, String::new());
    }
    let reg = wallet::reg_of(r, &s.wallet_prefs, s.wallet_reg.now.as_ref().map(|(k, _)| k.as_str()));
    let (mark, word) = match reg {
        wallet::Reg::Registered => (Mark::Ok, t(Key::WalletPayoutYes)),
        wallet::Reg::Registering => (Mark::Busy, t(Key::WalletRegistering)),
        wallet::Reg::Unregistered => (Mark::Warn, t(Key::WalletPayoutNo)),
    };
    let cover = if r.registered() { r.seat_cover(case, seat) } else { r.cover.as_ref() };
    let (tag, why) = match cover {
        Some(c) if c.covered() && c.off => return (Mark::Warn, t(Key::RefVerdictOff).to_string(), String::new()),
        Some(c) if c.covered() => {
            let why = if reg == wallet::Reg::Unregistered && s.wallet_prefs.auto_register { s.wallet_reg.said.iter().find(|(k, _)| *k == wallet::key_of(r)).map(|(_, w)| super::refusal_sentence(&crate::actions::Refusal::named(w.clone()))).unwrap_or_default() } else { String::new() };
            (t(Key::WalletDeclTag), why)
        }
        Some(c) => (t(Key::WalletUndTag), if r.registered() { String::new() } else { super::referral::why_words(c.undetermined.as_deref().unwrap_or_default()) }),
        None => ("", String::new()),
    };
    (mark, if tag.is_empty() { word.to_string() } else { format!("{word} · {tag}") }, why)
}

fn basis_words(c: &crate::publish::covered::RowCover) -> String {
    let short = crate::window::desk::rail::short;
    if c.dues {
        crate::lang::fill2(Key::WalletBasisDues, &short(&c.issuer), &super::referral::pct(c.bps))
    } else {
        crate::lang::fill2(Key::WalletBasisDecl, &short(&c.declaration), &super::referral::short(&c.broker))
    }
}

fn segment_of(c: &crate::publish::covered::RowCover) -> Option<String> {
    c.segment.map(|i| crate::lang::fill2(Key::RefSegAt, &(i + 1).to_string(), &super::referral::pct(c.bps)))
}

fn basis_rows(c: &crate::publish::covered::RowCover) -> Vec<(String, String)> {
    let mut rows = vec![(t(if c.dues { Key::WalletBasis } else { Key::RefBasis }).to_string(), basis_words(c))];
    rows.extend(segment_of(c).map(|w| (t(Key::RefUsedSegment).to_string(), w)));
    rows
}

fn part_of(amount: &crate::money::Raw, bps: u64) -> Option<crate::money::Raw> {
    amount.value().map(|v| crate::money::Raw::of(&galeed_payout::num::part(&v.to_string(), bps)))
}

fn split_rows(s: &Shell, r: &wallet::Row, c: &crate::publish::covered::RowCover, amount: Option<&crate::money::Raw>) -> Vec<(String, String)> {
    let units = |x: &crate::money::Raw| crate::money::show(&s.tokens_on(r.chain_id), &r.token, x);
    let said = |x: Option<crate::money::Raw>, a: &str, own: bool| {
        let lines = [x.map(|x| units(&x)), own.then(|| t(Key::WalletPayoutWallet).to_string()), Some(super::referral::shown(a))];
        lines.into_iter().flatten().collect::<Vec<_>>().join("\n")
    };
    let taken: u64 = c.shares.iter().map(|x| x.bps).sum();
    let mut left = amount.and_then(crate::money::Raw::value);
    let mut out = Vec::new();
    for x in &c.shares {
        let part = amount.and_then(|a| part_of(a, x.bps));
        left = left.zip(part.as_ref().and_then(crate::money::Raw::value)).map(|(l, p)| l.saturating_sub(p));
        let k = if !c.dues && x.payee.eq_ignore_ascii_case(&c.broker) { Key::RefBrokerGets } else { Key::RefGuildGets };
        out.push((fill1(k, &super::referral::pct(x.bps)), said(part, &x.payee, false)));
    }
    out.push((fill1(Key::RefJudgeGets, &super::referral::pct(galeed_payout::doc::BPS_MAX.saturating_sub(taken))), said(left.map(crate::money::Raw::units), &c.rest, true)));
    out
}

pub fn early_key(s: &Shell, r: &wallet::Row) -> bool {
    let in_flight = s.wallet_reg.now.as_ref().is_some_and(|(k, _)| *k == wallet::key_of(r));
    !s.wallet_prefs.auto_register && !in_flight && wallet::register_due(r, &s.wallet_prefs, &[], s.taken_up(r), false)
}

const ASK: &str = "wallet.ask";

fn ask_id() -> egui::Id {
    egui::Id::new(ASK)
}

pub fn open_card(ctx: &egui::Context, s: &mut Shell, which: &str, i: usize) -> bool {
    let key = s.wallet_rows.get(i).map(wallet::key_of);
    let a = match (which, key) {
        ("batch", _) => Ask::Batch,
        ("one", Some(k)) => Ask::One(k),
        ("early", Some(k)) => Ask::Early(k),
        ("settle", _) => match s.wallet_splits.get(i).cloned() {
            Some(x) => {
                read_settle(s, &x);
                Ask::Settle(x.key())
            }
            None => return false,
        },
        _ => return false,
    };
    ask_reading(ctx, s, a);
    true
}

fn ask_reading(ctx: &egui::Context, s: &mut Shell, a: Ask) {
    let keys: Vec<String> = match &a {
        Ask::One(k) | Ask::Early(k) => vec![k.clone()],
        Ask::Batch => s.wallet_rows.iter().filter(|r| wallet::plan(r) == Plan::Send).map(wallet::key_of).collect(),
        Ask::Settle(_) => Vec::new(),
    };
    read_goes(s, &keys, !matches!(a, Ask::Early(_)));
    ask(ctx, a);
}

fn read_goes(s: &mut Shell, keys: &[String], withdraw: bool) {
    s.wallet_goes = None;
    let (Some(who), Some(addr)) = (s.signer(), s.account()) else { return };
    let data = s.data.clone();
    let rows: Vec<wallet::Row> = s.wallet_rows.iter().filter(|r| keys.contains(&wallet::key_of(r))).cloned().collect();
    if rows.is_empty() {
        return;
    }
    crate::desk_action::read(s, None, true, crate::desk_task::Read::WalletGoes, move || {
        let one = |r: &wallet::Row| {
            let ask = crate::publish::settling::StepsAsk { contract: r.contract.clone(), token: r.token.clone(), holder: r.holder.clone(), withdraw };
            crate::endpoints::press_line(&data, &addr, r.chain_id, "").and_then(|w| crate::publish::settling::steps(&data, &who, &w, &ask))
        };
        let got: Vec<(String, Result<crate::publish::settling::Steps, String>)> = rows.iter().map(|r| (wallet::key_of(r), one(r))).collect();
        Box::new(move |s: &mut Shell| s.wallet_goes = Some(got))
    });
}

fn goes_of<'a>(s: &'a Shell, key: &str) -> Option<&'a Result<crate::publish::settling::Steps, String>> {
    s.wallet_goes.as_ref()?.iter().find(|(k, _)| k == key).map(|(_, g)| g)
}

fn gas_words(chain: u64, wei: u128) -> String {
    crate::own::gas_said(Some(chain), &crate::window::common::eth_cap(wei))
}

fn about(chain: u64, wei: u128) -> String {
    fill1(Key::RefFeeAbout, &gas_words(chain, wei))
}

fn step_rows(chain: u64, x: &crate::publish::settling::Steps, registered: bool, withdraw: bool) -> Vec<(String, String)> {
    let go = match (registered, withdraw) {
        (false, true) => Key::WalletStepRegister,
        (_, true) => Key::WalletWithdraw,
        (_, false) => Key::WalletEarlyGo,
    };
    let mut steps: Vec<(Key, String)> = Vec::new();
    steps.extend(x.open.map(|f| (Key::WalletStepOpen, about(chain, f))));
    steps.push((go, about(chain, x.go)));
    steps.extend(x.settle.map(|(f, need)| (Key::WalletSettle, format!("{}\n{}", about(chain, f), fill1(Key::WalletFeeReserve, &gas_words(chain, need))))));
    if steps.len() == 1 {
        return vec![(t(Key::RefFeeEst).to_string(), about(chain, x.go))];
    }
    steps.into_iter().enumerate().map(|(i, (k, v))| (format!("{} {}", i + 1, t(k)), v)).collect()
}

fn ask(ctx: &egui::Context, a: Ask) {
    ctx.data_mut(|d| d.insert_temp(ask_id(), Some(a)));
}

fn close(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp::<Option<Ask>>(ask_id(), None));
}

struct Card {
    title: String,
    rows: Vec<(String, String)>,
    raw: Vec<(String, String)>,
    go: &'static str,
    note: Option<(String, bool)>,
    ready: bool,
}

fn row_card(s: &mut Shell, r: &wallet::Row, early: bool) -> Card {
    let (name, _) = row_words(s, r);
    let got = goes_of(s, &wallet::key_of(r)).cloned();
    let mut rows = Vec::new();
    if !early {
        rows.push((t(Key::HomeJudgeWithdrawable).to_string(), row_amount(s, r, &r.claimable).whole));
    }
    let mut note = None;
    let mut to = r.payout.clone();
    match &got {
        None => rows.push((t(Key::WalletPayoutCol).to_string(), t(Key::PeekReading).to_string())),
        Some(Err(why)) => note = Some((super::refusal_sentence(&crate::actions::Refusal::named(why.clone())), true)),
        Some(Ok(x)) => {
            to = x.to.clone();
            match &x.cover {
                Some(c) => {
                    rows.extend(basis_rows(c));
                    if c.split() {
                        rows.push((t(Key::WalletInstance).to_string(), format!("{}\n{}", super::referral::shown(&x.to), if x.open.is_some() { t(Key::WalletNotOpen) } else { "" })));
                        rows.extend(split_rows(s, r, c, (!early).then_some(&r.claimable)));
                    } else {
                        let code = super::referral::code_words(s, r.chain_id, &x.to);
                        rows.push((t(Key::RefPayout).to_string(), format!("{}\n{code}", super::referral::shown(&x.to))));
                    }
                    note = Some((t(if c.split() { Key::WalletRegisterSays } else { Key::WalletGoesSays }).to_string(), false));
                }
                None => rows.push((t(Key::WalletPayoutCol).to_string(), super::referral::shown(&x.to))),
            }
            rows.extend(step_rows(r.chain_id, x, r.registered(), !early));
        }
    }
    let mut raw = vec![(t(Key::CasesDetailVenue).to_string(), r.contract.clone()), (t(Key::WalletPayoutCol).to_string(), to)];
    if !early {
        raw.push((t(Key::MoneyRawUnit).to_string(), crate::money::integer(&r.claimable)));
    }
    let (word, go) = if early { (Key::WalletEarly, Key::WalletEarlyGo) } else { (Key::WalletWithdraw, Key::WalletWithdraw) };
    Card { title: format!("{} · {name}", t(word)), rows, raw, go: t(go), note, ready: matches!(got, Some(Ok(_))) }
}

fn batch_said(s: &Shell) -> Card {
    let mut rows: Vec<(String, String)> = Vec::new();
    let mut raw: Vec<(String, String)> = Vec::new();
    for (name, to_here, v) in batch_card(s) {
        rows.push((name.clone(), v));
        raw.push((name, to_here));
    }
    let sending = s.wallet_rows.iter().any(|r| wallet::plan(r) == Plan::Send);
    if let Some(all) = &s.wallet_goes {
        for chain in s.wallet_rows.iter().map(|r| r.chain_id).collect::<std::collections::BTreeSet<_>>() {
            let on = |k: &str| wallet::chain_of(k) == Some(chain);
            let fee: u128 = all.iter().filter(|(k, _)| on(k)).filter_map(|(_, g)| g.as_ref().ok()).map(crate::publish::settling::Steps::fee).sum();
            let unread = all.iter().any(|(k, g)| on(k) && g.is_err());
            if fee > 0 || unread {
                rows.push((t(Key::RefFeeEst).to_string(), if unread { format!("{} \u{b7} {}", about(chain, fee), t(Key::CarryFeeUnread)) } else { about(chain, fee) }));
            }
        }
    }
    Card { title: t(Key::WalletBatchWithdraw).to_string(), rows, raw, go: t(Key::WalletWithdraw), note: Some((t(Key::WalletBatchSays).to_string(), false)), ready: !sending || s.wallet_goes.is_some() }
}

fn ask_card(ctx: &egui::Context, s: &mut Shell) {
    let Some(a) = ctx.data(|d| d.get_temp::<Option<Ask>>(ask_id())).flatten() else { return };
    let row = |s: &Shell, key: &str| s.wallet_rows.iter().find(|r| wallet::key_of(r) == key).cloned();
    let card = match &a {
        Ask::One(key) | Ask::Early(key) => match row(s, key) {
            Some(r) => row_card(s, &r, matches!(a, Ask::Early(_))),
            None => return close(ctx),
        },
        Ask::Settle(key) => match s.wallet_splits.iter().find(|x| x.key() == *key).cloned() {
            Some(x) => settle_card(s, &x),
            None => return close(ctx),
        },
        Ask::Batch => batch_said(s),
    };
    let note = card.note.as_ref().map(|(w, bad)| (w.as_str(), *bad));
    let c = crate::window::desk::sheets::Confirm { id: ASK, title: &card.title, rows: &card.rows, raw: &card.raw, details: t(Key::ToastDetail), note, cancel: t(Key::CfBack), go: card.go, enabled: card.ready && !s.worker.busy(), aligned: true, ..Default::default() };
    let Some(yes) = crate::window::desk::sheets::confirm(ctx, &c) else { return };
    close(ctx);
    if !yes {
        return;
    }
    match a {
        Ask::One(key) => {
            if let Some(i) = s.wallet_rows.iter().position(|r| wallet::key_of(r) == key) {
                one(ctx, s, i, false);
            }
        }
        Ask::Early(key) => {
            let _ = s.wallet_register(Some(ctx), &key, false);
        }
        Ask::Batch => run_batch(ctx, s),
        Ask::Settle(key) => settle_now(ctx, s, &key),
    }
}

type Split = crate::publish::settling::SplitRow;

fn split_of<'a>(s: &'a Shell, r: &wallet::Row) -> Option<&'a Split> {
    s.wallet_splits.iter().find(|x| r.registered() && x.chain == r.chain_id && x.at.eq_ignore_ascii_case(&r.payout) && x.token.eq_ignore_ascii_case(&r.token))
}

fn rows_into<'a>(s: &'a Shell, x: &'a Split) -> impl Iterator<Item = &'a wallet::Row> {
    s.wallet_rows.iter().filter(move |r| r.registered() && x.chain == r.chain_id && x.at.eq_ignore_ascii_case(&r.payout) && x.token.eq_ignore_ascii_case(&r.token))
}

fn served(s: &Shell, x: &Split) -> Vec<String> {
    let short = super::referral::short;
    rows_into(s, x).flat_map(|r| if r.taken.len() < 2 { vec![short(&r.contract)] } else { r.taken.iter().map(|(c, _)| crate::window::desk::rail::short(c)).collect() }).collect()
}

fn part_key(s: &Shell, x: &Split, payee: &str) -> Key {
    let broker = rows_into(s, x).flat_map(|r| &r.seat_covers).filter_map(|c| c.cover.as_ref()).any(|c| !c.dues && c.broker.eq_ignore_ascii_case(payee));
    if broker {
        Key::RefBrokerGets
    } else if payee.eq_ignore_ascii_case(&x.rest) {
        Key::RefJudgeGets
    } else {
        Key::RefGuildGets
    }
}

fn units_of(s: &Shell, x: &Split, v: impl std::fmt::Display) -> String {
    crate::money::show(&s.tokens_on(x.chain), &x.token, &crate::money::Raw::of(&v.to_string()))
}

pub fn read_settle(s: &mut Shell, x: &Split) {
    s.wallet_settling = None;
    let (split, token, key) = (x.at.clone(), x.token.clone(), s.key().map(str::to_string).unwrap_or_default());
    let line = crate::endpoints::press_line(&s.data, &s.account().unwrap_or_default(), x.chain, "");
    crate::desk_action::read(s, None, true, crate::desk_task::Read::SplitEstimate, move || {
        let got = line.and_then(|w| crate::publish::settling::ahead(&w, &key, &split, &token));
        Box::new(move |s: &mut Shell| s.wallet_settling = Some(got))
    });
}

fn settle_card(s: &Shell, x: &Split) -> Card {
    let mut rows = vec![(t(Key::WalletInstance).to_string(), super::referral::shown(&x.at)), (t(Key::WalletSplitCases).to_string(), served(s, x).join(" · "))];
    let mut note = None;
    let mut ready = false;
    match &s.wallet_settling {
        None => rows.push((t(Key::WalletUnsettled).to_string(), t(Key::PeekReading).to_string())),
        Some(Err(why)) => note = Some((super::refusal_sentence(&crate::actions::Refusal::named(why.clone())), true)),
        Some(Ok(a)) => {
            rows.push((t(Key::WalletUnsettled).to_string(), units_of(s, x, x.unsettled)));
            let whole = x.unsettled.to_string();
            let mut left = x.unsettled;
            for p in &x.parts {
                let own = p.payee.eq_ignore_ascii_case(&x.rest);
                let share: galeed_venue::split::U256 = galeed_payout::num::part(&whole, p.bps).parse().unwrap_or_default();
                let due = if own { left } else { share };
                left = left.saturating_sub(due);
                let lines = [Some(units_of(s, x, due.saturating_add(p.kept))), own.then(|| t(Key::WalletPayoutWallet).to_string()), Some(super::referral::shown(&p.payee))];
                rows.push((fill1(part_key(s, x, &p.payee), &super::referral::pct(p.bps)), lines.into_iter().flatten().collect::<Vec<_>>().join("\n")));
            }
            rows.push((t(Key::RefFeeEst).to_string(), about(x.chain, a.fee)));
            ready = a.enough();
            note = Some(if ready { (fill1(Key::WalletFeeReserve, &gas_words(x.chain, a.wei)), false) } else { (fill1(Key::WalletSettleShort, &gas_words(x.chain, a.wei - a.have)), true) });
        }
    }
    Card { title: format!("{} · {}", t(Key::WalletSettle), super::referral::short(&x.at)), rows, raw: vec![(t(Key::WalletInstance).to_string(), x.at.clone()), (t(Key::StudioCurrencyThese).to_string(), x.token.clone())], go: t(Key::WalletSettle), note, ready }
}

fn settle_now(ctx: &egui::Context, s: &mut Shell, key: &str) {
    let Some(x) = s.wallet_splits.iter().find(|x| x.key() == key).cloned() else { return };
    match crate::endpoints::press_line(&s.data, &s.account().unwrap_or_default(), x.chain, "") {
        Ok(wire) => {
            super::studio::sign_job(ctx, s, crate::work::Signing::SplitRelease { wire, split: x.at, token: x.token });
        }
        Err(why) => s.fail(crate::actions::Refusal::named(why)),
    }
}

pub fn settled_rows(s: &Shell, x: &Split) -> Vec<(String, String)> {
    let Some((_, face)) = s.wallet_settled.as_ref().filter(|(at, _)| *at == format!("{}:{}", x.at, x.token)) else { return Vec::new() };
    crate::publish::settling::rows_of(face)
        .into_iter()
        .map(|(payee, got)| {
            let words = match got {
                None => t(Key::WalletPartUnread).to_string(),
                Some((paid, kept)) if kept == "0" => fill1(Key::WalletPaidOut, &units_of(s, x, paid)),
                Some((_, kept)) => fill1(Key::WalletKeptBack, &units_of(s, x, kept)),
            };
            (named_party(s, &payee), words)
        })
        .collect()
}

fn splits_table(ui: &mut egui::Ui, s: &mut Shell) {
    if s.wallet_splits.is_empty() && s.wallet_splits_unread.is_empty() {
        return;
    }
    let all = s.wallet_splits.clone();
    let cols = [Col::new(t(Key::Address)), Col::new(t(Key::WalletSplitCases)), Col::new(t(Key::WalletPaid)), Col::new(t(Key::WalletHeld)), Col::new(t(Key::WalletUnsettled)), Col::new("")];
    let row_of = |i: usize| {
        let x = &all[i];
        let parts = x.parts.iter().map(|p| fill1(part_key(s, x, &p.payee), &super::referral::pct(p.bps))).collect::<Vec<_>>().join(" · ");
        let cases = served(s, x);
        let cases = match cases.as_slice() {
            [] => Cell::Empty,
            [one] => Cell::Text(one.clone()),
            [a, b] => Cell::Two(a.clone(), b.clone()),
            [a, ..] => Cell::Two(a.clone(), fill1(Key::WalletServes, &cases.len().to_string())),
        };
        let money = |v: String| crate::money::cell(&s.tokens_on(x.chain), &x.token, &crate::money::Raw::of(&v));
        vec![Cell::Two(super::referral::short(&x.at), parts), cases, money(x.paid().to_string()), money(x.kept().to_string()), money(x.unsettled.to_string()), if x.settles() { Cell::Key(t(Key::WalletSettle).to_string()) } else { Cell::Empty }]
    };
    let generation = crate::window::desk::common::gen_of(s, all.iter().map(|x| (x.key(), x.unsettled.to_string(), x.paid().to_string(), x.kept().to_string())).collect::<Vec<_>>());
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let acct = s.account().unwrap_or_default();
    let hit = crate::window::desk::common::section(ui, t(Key::WalletInstance), "", |ui| {
        for (c, why) in &s.wallet_splits_unread {
            galeed_ui::states::hint(ui, &crate::lang::fill2(Key::WalletSplitsUnread, &crate::own::chain_word(&s.data, &acct, *c), &super::refusal_sentence(&crate::actions::Refusal::named(why.clone()))));
        }
        if all.is_empty() {
            return None;
        }
        galeed_ui::own::table::list(ui, "wallet.splits", galeed_ui::own::table::List { cols: &cols, head: true, clickable: false, empty: "", wide: true, generation }, all.len(), row_of).key
    });
    if let Some((i, _)) = hit {
        read_settle(s, &all[i]);
        ask(ui.ctx(), Ask::Settle(all[i].key()));
    }
}

pub(crate) fn seat_of_row<'a>(s: &'a Shell, r: &wallet::Row) -> Option<&'a crate::watch::Seat> {
    s.seats.iter().find(|x| x.case_id == r.case_id && x.seat == r.seat)
}

fn deployment(ui: &mut egui::Ui, s: &mut Shell, i: usize, (case, seat): (String, u64)) {
    let Some(mut r) = s.wallet_rows.get(i).cloned() else {
        galeed_ui::states::empty(ui, galeed_ui::icons::Glyph::Others, t(Key::WalletRowsNone));
        return;
    };
    let shrank = s.wallet_pushed.contains(&wallet::key_of(&r));
    if let Some((_, _, st)) = r.seats.iter().find(|(c, n, _)| *n == seat && c.eq_ignore_ascii_case(&case)).cloned() {
        (r.case_id, r.seat, r.state_name) = (case.clone(), seat, st);
    }
    let waiting = waiting_seat(&r, &case, seat);
    let (name, sub) = row_words(s, &r);
    let (mark, state, why) = seat_status(s, &r, &case, seat);
    let tone = match mark {
        Mark::Ok => Tone::Ok,
        Mark::Busy => Tone::Blue,
        Mark::Todo => Tone::Grey,
        _ => Tone::Warn,
    };
    galeed_ui::card::hero(ui, &name, &sub, false, &[galeed_ui::card::HeroPill { words: state.clone(), tone, live: false }]);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let expected = seat_of_row(s, &r).map(wallet::credited).unwrap_or_default();
    let split = split_of(s, &r).cloned();
    let covered = if r.registered() { r.seat_cover(&case, seat).cloned() } else { r.cover.clone() }.filter(|c| c.covered() && !waiting);
    let payout_words = if r.registered() {
        super::referral::shown(&r.payout)
    } else if let Some(c) = &covered {
        format!("{}\n{}", super::referral::shown(&c.payout), if c.split() { t(Key::RefSplitWord).to_string() } else { super::referral::code_words(s, r.chain_id, &c.payout) })
    } else if r.undetermined() {
        format!("{} · {why}", t(Key::WalletUndTag))
    } else {
        let to = s.payout_to();
        if to.trim().is_empty() { t(Key::WalletPayoutEmpty).to_string() } else { to }
    };
    let basis = covered.as_ref().map(basis_rows).unwrap_or_default();
    let mut rows = basic_rows(s, &r, &expected, &payout_words, &basis);
    if split.is_some() && !waiting {
        rows.retain(|(label, ..)| label != t(Key::WalletPayoutCol));
    }
    let why = wallet::explain_row(&expected, &r, shrank);
    crate::window::desk::common::section(ui, t(Key::BasicInfo), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            for (label, note, value, mono) in &rows {
                let v = if *mono { galeed_ui::card::Value::Mono(value) } else { galeed_ui::card::Value::Text(value) };
                fm.row(ui, label, note, v);
            }
            for w in &why {
                fm.note(ui, t(w.sentence()));
            }
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let early = !waiting && early_key(s, &r);
    let declared = r.cover.as_ref().filter(|c| c.covered() && !r.registered()).map(|c| c.payout.clone());
    let payout_ready = crate::publish::payout_to(r.registered(), declared.as_deref(), &s.payout_to());
    let can = r.can_withdraw() && payout_ready.is_ok();
    let idle = !s.worker.busy();
    let takes = r.claimable_any() && !waiting;
    let (mut early_hit, mut one_hit) = (false, false);
    if early || takes {
        crate::window::desk::common::keys_row(ui, |ui| {
            if early && crate::window::desk::keys::key(ui, t(Key::WalletEarly), galeed_ui::button::Role::Secondary, idle).clicked() {
                early_hit = true;
            }
            if takes && crate::window::desk::keys::write_key(ui, t(Key::WalletWithdraw), galeed_ui::button::Role::Guide, idle && can).clicked() {
                one_hit = true;
            }
        });
        if let (true, Err(why)) = (takes, &payout_ready) {
            galeed_ui::paint::text(ui, &super::said(why), galeed_ui::tokens::Type::Small, c(C::Ink2));
        }
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    if early_hit {
        ask_reading(ui.ctx(), s, Ask::Early(wallet::key_of(&r)));
    } else if one_hit {
        ask_reading(ui.ctx(), s, Ask::One(wallet::key_of(&r)));
    }
    if let Some(x) = split.filter(|_| !waiting) {
        split_group(ui, s, &x);
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    galeed_ui::card::card(ui, |ui| {
        galeed_ui::fold::fold(ui, "wallet.deployment.more", t(Key::ToastDetail), |ui| {
            crate::window::desk::kv(ui, &[(t(Key::CasesDetailVenue), galeed_ui::kv::Val::mono(&r.contract))]);
            crate::window::desk::kv(ui, &[(t(Key::StudioCurrencyThese), galeed_ui::kv::Val::mono(&r.token))]);
            crate::window::desk::kv(ui, &[(t(Key::ResignCaseId), galeed_ui::kv::Val::mono(&r.case_id))]);
            crate::window::desk::kv(ui, &[(t(Key::CasesDetailSeat), galeed_ui::kv::Val::mono(&r.seat.to_string()))]);
            crate::window::desk::kv(ui, &[(t(Key::WalletPayoutCol), galeed_ui::kv::Val::mono(&r.payout))]);
        });
    });
    ask_card(ui.ctx(), s);
}

fn split_group(ui: &mut egui::Ui, s: &mut Shell, x: &Split) {
    use galeed_ui::card::Show;
    crate::window::desk::common::section(ui, t(Key::WalletInstance), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let _ = fm.info(ui, t(Key::Address), Show::Copy(&super::referral::shown(&x.at)));
            fm.info_words(ui, t(Key::WalletSplitCases), &served(s, x).join(" · "));
            let _ = fm.info(ui, t(Key::WalletUnsettled), Show::Text(&units_of(s, x, x.unsettled)));
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let word = |s: &Shell, payee: &str| t(match part_key(s, x, payee) {
        Key::RefBrokerGets => Key::ToolsReferral,
        Key::RefJudgeGets => Key::WalletPayoutWallet,
        _ => Key::IdSeatGrantee,
    }).to_string();
    let rows: Vec<Vec<Cell>> = x.parts.iter().map(|p| vec![Cell::Two(word(s, &p.payee), super::referral::short(&p.payee)), Cell::Text(super::referral::pct(p.bps)), Cell::Text(units_of(s, x, p.paid)), Cell::Text(units_of(s, x, p.kept))]).collect();
    let cols = [Col::new(t(Key::WalletPayee)), Col::new(t(Key::WalletPart)), Col::new(t(Key::WalletPaid)), Col::new(t(Key::WalletHeld))];
    let idle = !s.worker.busy();
    let pressed = crate::window::desk::common::section(ui, t(Key::WalletSplitGroup), "", |ui| {
        let _ = galeed_ui::own::table::stacked_wide(ui, "wallet.split", &cols, &rows, true, false, "");
        let mut hit = false;
        if x.settles() {
            crate::window::desk::common::keys_row(ui, |ui| hit = crate::window::desk::keys::write_key(ui, t(Key::WalletSettle), galeed_ui::button::Role::Guide, idle).clicked());
        }
        hit
    });
    if pressed {
        read_settle(s, x);
        ask(ui.ctx(), Ask::Settle(x.key()));
    }
    let paid = settled_rows(s, x);
    if !paid.is_empty() {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        crate::window::desk::common::section(ui, t(Key::WalletSettleResult), "", |ui| {
            galeed_ui::card::form(ui, |ui, fm| {
                for (who, what) in &paid {
                    fm.row(ui, who, "", galeed_ui::card::Value::Text(what));
                }
            });
        });
    }
}

fn row_amount(s: &Shell, r: &wallet::Row, raw: &crate::money::Raw) -> galeed_ui::layer::Amount {
    crate::money::amount(&s.tokens_on(r.chain_id), &r.token, raw)
}


fn unread_on(s: &Shell) -> Vec<(u64, String)> {
    let mut out: Vec<(u64, String)> = s.chains_unread.iter().map(|(c, _, why)| (*c, why.clone())).collect();
    out.extend(s.wallet_off.iter().filter(|(c, _)| !s.chains_unread.iter().any(|(x, _, _)| x == c)).cloned());
    out
}

fn rows_card(ui: &mut egui::Ui, s: &mut Shell) {
    let rows = s.wallet_rows.clone();
    let early_col = !s.wallet_prefs.auto_register;
    let mut cols = vec![Col::new(t(Key::PrecedentVenue)), Col::new(t(Key::HomeJudgeWithdrawable)), Col::new(t(Key::WalletColPayout))];
    if early_col {
        cols.push(Col::new(""));
    }
    let lines: Vec<(usize, String, u64, bool)> = rows.iter().enumerate().flat_map(|(i, r)| seats_of(r).into_iter().enumerate().map(move |(k, (case, seat))| (i, case, seat, k == 0))).collect();
    let row_of = |at: usize| {
        let (i, case, seat, first) = &lines[at];
        let r = &rows[*i];
        let one = wallet::Row { case_id: case.clone(), seat: *seat, ..r.clone() };
        let (name, kind) = row_words(s, &one);
        let several = seats_of(r).len() > 1;
        let (mark, words, why) = seat_status(s, r, case, *seat);
        let lamp = if why.is_empty() { crate::window::desk::common::pill(mark, words) } else { Cell::Two(words, why) };
        let kind = if several { format!("{kind} · {}", crate::window::desk::rail::short(case)) } else { kind };
        let kind = if r.read_at == 0 { kind } else { format!("{kind} · {}", fill1(Key::WalletReadAt, &s.time_text(r.read_at))) };
        let amount = if waiting_seat(r, case, *seat) {
            Cell::Text("\u{2014}".to_string())
        } else if *first {
            crate::money::cell(&s.tokens_on(r.chain_id), &r.token, &r.claimable)
        } else {
            Cell::Text(t(Key::WalletInAbove).to_string())
        };
        let mut row = vec![Cell::Two(name, kind), amount, lamp];
        if early_col {
            row.push(if *first && early_key(s, r) { Cell::Key(t(Key::WalletEarly).to_string()) } else { Cell::Empty });
        }
        row
    };
    let generation = crate::window::desk::common::gen_of(s, (lines.clone(), early_col));
    let mut totals: Vec<String> = wallet::sums(&rows).iter().map(|(chain, token, sum)| crate::money::show(&s.tokens_on(*chain), token, &crate::money::Raw::units(*sum))).collect();
    let unread = wallet::unread_cells(&rows);
    if unread > 0 {
        totals.push(fill1(Key::WalletUnreadCells, &unread.to_string()));
    }
    let off = unread_on(s);
    if !off.is_empty() {
        let names: Vec<String> = off.iter().map(|(c, _)| crate::window::desk::cases::chain_named(s, *c)).collect();
        totals.push(fill1(Key::WalletTotalsWithout, &names.join(t(Key::ListJoin))));
    }
    if s.cases_unqueried > s.cases_unqueried_off {
        totals.push(fill1(Key::QualityUnqueried, &(s.cases_unqueried - s.cases_unqueried_off).to_string()));
    }
    let mut batch = false;
    let mut early: Option<usize> = None;
    let open = crate::window::desk::common::section(ui, t(Key::WalletRows), "", |ui| {
        let empty = match crate::deskcore::cases::none_said(s, Key::WalletRowsNone) {
            Key::ReadShort => t(Key::ReadShort),
            said => super::unread_or(said == Key::WalletRowsNone && s.wallet_landed && s.wallet_says.is_none(), said),
        };
        for (c, why) in &off {
            galeed_ui::states::hint(ui, &crate::lang_own::fill_named(Key::CasesChainOff, &[&crate::window::desk::cases::chain_named(s, *c), &super::refusal_sentence(&crate::actions::Refusal::named(why.clone()))], &[0]));
        }
        let pressed = galeed_ui::own::table::list(ui, "wallet.rows", galeed_ui::own::table::List { cols: &cols, head: true, clickable: true, empty, wide: true, generation }, lines.len(), row_of);
        let hit = pressed.row;
        if let Some((i, _)) = pressed.key {
            early = Some(i);
        }
        if !totals.is_empty() {
            galeed_ui::card::group_foot(ui, &format!("{} · {}", t(Key::WalletTotals), totals.join(" · ")));
        }
        ui.add_space(galeed_ui::tokens::S3);
        crate::window::desk::common::keys_row(ui, |ui| {
            if crate::window::desk::keys::write_key(ui, t(Key::WalletBatchWithdraw), galeed_ui::button::Role::Guide, !rows.is_empty() && !s.worker.busy()).clicked() {
                batch = true;
            }
        });
        if !s.wallet_sent.is_empty() {
            ui.add_space(galeed_ui::tokens::S3);
            galeed_ui::card::group_head(ui, t(Key::WalletRunTitle), |_| ());
        }
        for line in &s.wallet_sent {
            galeed_ui::paint::text(ui, &(line.clone()), galeed_ui::tokens::Type::Small, c(C::Ink3));
        }
        hit
    });
    if let Some(i) = open {
        if let Some((r, (_, case, seat, _))) = lines.get(i).and_then(|l| Some((rows.get(l.0)?, l))) {
            s.push(crate::desk_nav::Frame::Deployment(frame_of(r, case, *seat)));
        }
        return;
    }
    if batch {
        ask_reading(ui.ctx(), s, Ask::Batch);
    }
    if let Some(k) = early.and_then(|i| lines.get(i)).and_then(|l| rows.get(l.0)).map(wallet::key_of) {
        ask_reading(ui.ctx(), s, Ask::Early(k));
    }
    splits_table(ui, s);
}


fn payouts(ui: &mut egui::Ui, s: &mut Shell) {
    let stored = s.payout_to();
    let on = s.wallet_prefs.auto_register;
    let remind = s.wallet_prefs.remind_secs;
    let (mut flip, mut payout, mut secs) = (false, None, None);
    crate::window::desk::common::section(ui, "", "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            payout = crate::window::desk::common::setting(ui, fm, t(Key::WalletPayoutWallet), &mut s.payout_edit, &stored, payout_ok);
            secs = crate::window::desk::common::setting_lasts(ui, fm, "wallet.remind", t(Key::WalletRemindDaysDash), &mut s.remind_edit, remind);
            flip = fm.switch(ui, t(Key::WalletAutoRegister), "", on, !s.worker.busy());
        });
    });
    if flip {
        if let Err(e) = set_auto_register(s, !on) {
            s.fail(crate::actions::Refusal::named(e));
        }
    }
    if let Some(p) = payout {
        save_payout(s, p);
    }
    if let Some(n) = secs {
        save_remind(s, n);
    }
}

pub fn payout_ok(typed: &str) -> Result<(), &'static str> {
    crate::window::desk::panel::address_typed(typed)
}

pub use crate::deskcore::wallet::set_auto_register;


pub fn save_payout(s: &mut Shell, payout: String) {
    let me = s.account().unwrap_or_default();
    match crate::desk_action::set_payout(s, me, payout) {
        Ok(()) => {
            s.refusal = None;
            s.payout_edit.land();
        }
        Err(r) => s.fail(r),
    }
}


pub use crate::deskcore::wallet::save_remind;

fn one(ctx: &egui::Context, s: &mut Shell, i: usize, batched: bool) {
    let Some(row) = s.wallet_rows.get(i).cloned() else {
        if batched {
            crate::desk_action::apply(s, Some(ctx), crate::desk_action::Action::MissItem);
        }
        return;
    };
    let wire = match crate::endpoints::press_line(&s.data, &s.account().unwrap_or_default(), row.chain_id, "") {
        Ok(w) => w,
        Err(why) => {
            if batched {
                s.wallet_sent.push(format!("{} · {} · {}", row_words(s, &row).0, t(Key::WalletFailed), crate::window::own::why_said(&why)));
            }
            s.fail(crate::actions::Refusal::named(why));
            if batched {
                crate::desk_action::apply(s, Some(ctx), crate::desk_action::Action::MissItem);
            }
            return;
        }
    };
    let what = crate::work::Signing::Withdraw { wire, contract: row.contract.clone(), token: row.token.clone(), holder: row.holder.clone() };
    if batched {
        super::studio::batch_job(ctx, s, what);
    } else {
        super::studio::sign_job(ctx, s, what);
    }
}

fn run_batch(ctx: &egui::Context, s: &mut Shell) {
    s.wallet_sent.clear();
    s.wallet_run = crate::state::WalletRun::Running;
    let rows = s.wallet_rows.clone();
    let mut queue = Vec::new();
    for r in &rows {
        match wallet::plan(r) {
            Plan::Skip => {
                let why = super::referral::why_words(r.cover.as_ref().and_then(|c| c.undetermined.as_deref()).unwrap_or_default());
                let name = row_words(s, r).0;
                s.wallet_sent.push(format!("{name} · {} · {why}", crate::lang::t(Plan::Skip.sentence())));
            }
            Plan::Send => queue.push((wallet::key_of(r), true)),
            Plan::Nothing => {}
        }
    }
    if queue.is_empty() {
        s.wallet_run = crate::state::WalletRun::Ended;
    }
    crate::desk_action::apply(s, Some(ctx), crate::desk_action::Action::StartRun(crate::desk_action::RunItems::Wallet(queue)));
    next(ctx, s);
}

pub fn next(ctx: &egui::Context, s: &mut Shell) {
    let crate::desk_action::Applied::Next(crate::desk_action::RunItem::Wallet(key, _)) = crate::desk_action::apply(s, Some(ctx), crate::desk_action::Action::TakeNext(crate::desk_action::Run::Wallet)) else { return };
    match s.wallet_rows.iter().position(|r| wallet::key_of(r) == key) {
        Some(i) => one(ctx, s, i, true),
        None => {
            crate::desk_action::apply(s, Some(ctx), crate::desk_action::Action::MissItem);
        }
    }
}

pub fn batch_card(s: &Shell) -> Vec<(String, String, String)> {
    let to = s.payout_to();
    s.wallet_rows
        .iter()
        .map(|r| {
            let name = row_words(s, r).0;
            let covered = r.cover.clone().filter(|c| c.covered() && !r.registered());
            let read = goes_of(s, &wallet::key_of(r));
            let declared = read.map_or(covered.is_some(), |g| g.as_ref().is_ok_and(|x| x.cover.is_some()));
            let to_here = match (read, &covered, r.registered()) {
                (_, _, true) => r.payout.clone(),
                (Some(Ok(x)), ..) => x.to.clone(),
                (_, Some(c), _) => c.payout.clone(),
                _ => to.clone(),
            };
            let skipped = |why: &str| format!("{}\n{}", t(Key::CheckStateSKIPPED), super::referral::why_words(why));
            let v = match (wallet::plan(r), read) {
                (Plan::Skip, _) => skipped(r.cover.as_ref().and_then(|c| c.undetermined.as_deref()).unwrap_or_default()),
                (Plan::Nothing, _) => t(Key::WalletPlanNothing).to_string(),
                (Plan::Send, Some(Err(why))) => skipped(why),
                (Plan::Send, _) if r.registered() => row_amount(s, r, &r.claimable).whole,
                (Plan::Send, _) => format!("{}\n{}", row_amount(s, r, &r.claimable).whole, crate::lang::fill1(if declared { Key::WalletRegisterToDecl } else { Key::WalletRegisterTo }, &super::referral::short(&to_here))),
            };
            (name, to_here, v)
        })
        .collect()
}

pub fn run_batch_now(ctx: &egui::Context, s: &mut Shell) {
    run_batch(ctx, s);
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_wallet_inline_tests.rs"]
mod inline_tests;

pub fn basic_rows(s: &Shell, r: &wallet::Row, expected: &wallet::Expected, payout_words: &str, basis: &[(String, String)]) -> Vec<(String, String, String, bool)> {
    let amount = |x: Option<u128>| x.map_or_else(|| t(Key::SetNotRead).to_string(), |x| row_amount(s, r, &crate::money::Raw::units(x)).whole);
    let this_seat = format!("{} · {}", crate::window::desk::rail::short(&r.case_id), fill1(Key::CasesDetailSeatN, &(r.seat as usize).to_string()));
    let mut lines = payout_words.lines();
    let payout = lines.next().unwrap_or_default().to_string();
    let code = lines.collect::<Vec<_>>().join(" · ");
    let mut rows = vec![
        (t(Key::ResignCaseId).to_string(), String::new(), this_seat, false),
        (t(Key::HomeJudgeWithdrawable).to_string(), String::new(), row_amount(s, r, &r.claimable).whole, false),
        (t(Key::CasesDetailState).to_string(), String::new(), crate::window::desk::cases::state_word_of(&r.state_name), false),
        (t(Key::WalletExpectedStandby).to_string(), String::new(), amount(expected.standby), false),
        (t(Key::WalletExpectedLitigation).to_string(), String::new(), amount(expected.litigation), false),
        (t(Key::WalletPayoutCol).to_string(), code, payout.clone(), payout.starts_with("0x")),
    ];
    rows.extend(basis.iter().map(|(k, v)| (k.clone(), String::new(), v.clone(), false)));
    rows
}
