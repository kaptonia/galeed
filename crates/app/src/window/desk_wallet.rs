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
    if let Some(why) = s.wallet_says {
        super::fault(ui, &crate::lang::with_detail(t(Key::WalletUnread), super::said(why)), "", why);
    }
    if let Some(why) = &s.wallet_unwritten {
        super::fault(ui, &super::said(wallet::SEEN_UNWRITTEN), "", why);
    }
    if let Some(crate::desk_nav::Frame::Deployment(key)) = s.nav.top(crate::state::Page::Wallet).cloned() {
        return match s.wallet_rows.iter().position(|r| wallet::key_of(r) == key) {
            Some(i) => deployment(ui, s, i),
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

fn gas_card(ui: &mut egui::Ui, s: &Shell) {
    if s.wallet_gas.is_empty() {
        return;
    }
    let reading = s.reading_now(crate::desk_task::Read::WalletGas);
    let rows: Vec<(String, String, bool)> = s.wallet_gas.iter().map(|(_, name, g)| (name.clone(), match g {
        Ok(w) => crate::window::common::eth_held(*w),
        Err(e) if e.is_empty() || reading => t(Key::PeekReading).to_string(),
        Err(_) => t(Key::CarryFeeUnread).to_string(),
    }, matches!(g, Ok(0)))).collect();
    crate::window::desk::common::section(ui, t(Key::IdGas), "", |ui| {
        galeed_ui::card::form(ui, |ui, f| {
            for (name, held, low) in &rows {
                f.row_with(ui, low.then_some(Mark::Warn), name, "", galeed_ui::card::Value::Mono(held), |_| ());
            }
        })
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
}

fn row_words(s: &Shell, r: &wallet::Row) -> (String, String) {
    (crate::window::desk::cases::venue_named(s, r.chain_id, &r.item_key).unwrap_or_else(|| crate::window::desk::rail::short(&r.contract)), format!("{} · {}", t(if r.standard { Key::StudioItemStandard } else { Key::StudioItemAddress }), fill1(Key::CasesDetailSeatN, &(r.seat as usize).to_string())))
}


#[derive(Clone, Debug, PartialEq, Eq)]
enum Ask {
    One(String),
    Batch,
    Early(String),
}

pub fn status_of(s: &Shell, r: &wallet::Row) -> (Mark, String, String) {
    let reg = wallet::reg_of(r, &s.wallet_prefs, s.wallet_reg.now.as_ref().map(|(k, _)| k.as_str()));
    let (mark, word) = match reg {
        wallet::Reg::Registered => (Mark::Ok, t(Key::WalletPayoutYes)),
        wallet::Reg::Registering => (Mark::Busy, t(Key::WalletRegistering)),
        wallet::Reg::Unregistered => (Mark::Warn, t(Key::WalletPayoutNo)),
    };
    let (tag, why) = match &r.cover {
        Some(c) if c.covered() => {
            let why = if reg == wallet::Reg::Unregistered && s.wallet_prefs.auto_register { s.wallet_reg.said.iter().find(|(k, _)| *k == wallet::key_of(r)).map(|(_, w)| super::refusal_sentence(&crate::actions::Refusal::named(w.clone()))).unwrap_or_default() } else { String::new() };
            (t(Key::WalletDeclTag), why)
        }
        Some(c) => (t(Key::WalletUndTag), if r.registered() { String::new() } else { super::referral::why_words(c.undetermined.as_deref().unwrap_or_default()) }),
        None => ("", String::new()),
    };
    (mark, if tag.is_empty() { word.to_string() } else { format!("{word} · {tag}") }, why)
}

fn basis_words(c: &crate::publish::referral::RowCover) -> String {
    let short = crate::window::desk::rail::short;
    if c.dues {
        crate::lang::fill2(Key::WalletBasisDues, &short(&c.issuer), &super::referral::pct(c.bps))
    } else {
        crate::lang::fill3(Key::WalletBasisDecl, &short(&c.declaration), &super::referral::short(&c.broker), &super::referral::pct(c.bps))
    }
}

fn goes_rows(s: &mut Shell, c: &crate::publish::referral::RowCover) -> Vec<(String, String)> {
    let code = super::referral::code_words(s, &c.payout);
    let mut rows = vec![(t(Key::RefPayout).to_string(), format!("{}\n{code}", super::referral::shown(&c.payout)))];
    rows.push((t(if c.dues { Key::WalletBasis } else { Key::RefBasis }).to_string(), basis_words(c)));
    if !c.dues && !c.client.is_empty() {
        rows.push((t(Key::RefColClients).to_string(), super::referral::short(&c.client)));
    }
    rows
}

pub fn early_key(s: &Shell, r: &wallet::Row) -> bool {
    let in_flight = s.wallet_reg.now.as_ref().is_some_and(|(k, _)| *k == wallet::key_of(r));
    !s.wallet_prefs.auto_register && !in_flight && wallet::register_due(r, &s.wallet_prefs, &[], s.taken_up(r), false)
}

const ASK: &str = "wallet.ask";

fn ask_id() -> egui::Id {
    egui::Id::new(ASK)
}

pub fn open_card(ctx: &egui::Context, s: &Shell, which: &str, i: usize) -> bool {
    let key = s.wallet_rows.get(i).map(wallet::key_of);
    let a = match (which, key) {
        ("batch", _) => Ask::Batch,
        ("one", Some(k)) => Ask::One(k),
        ("early", Some(k)) => Ask::Early(k),
        _ => return false,
    };
    ask(ctx, a);
    true
}

fn ask(ctx: &egui::Context, a: Ask) {
    ctx.data_mut(|d| d.insert_temp(ask_id(), Some(a)));
}

fn ask_card(ctx: &egui::Context, s: &mut Shell) {
    let Some(a) = ctx.data(|d| d.get_temp::<Option<Ask>>(ask_id())).flatten() else { return };
    let to = s.payout_to();
    let gas = (t(Key::StampGas).to_string(), t(Key::StampGasSays).to_string());
    let (title, rows, raw, go, note) = match &a {
        Ask::One(key) | Ask::Early(key) => {
            let Some(r) = s.wallet_rows.iter().find(|r| wallet::key_of(r) == *key).cloned() else {
                ctx.data_mut(|d| d.insert_temp::<Option<Ask>>(ask_id(), None));
                return;
            };
            let (name, _) = row_words(s, &r);
            let venue = (t(Key::CasesDetailVenue).to_string(), r.contract.clone());
            let covered = r.cover.clone().filter(|c| c.covered() && !r.registered());
            let payout = match crate::publish::payout_to(r.registered(), covered.as_ref().map(|c| c.payout.as_str()), &to) {
                Ok(None) => r.payout.clone(),
                Ok(Some(a)) => a,
                Err(_) => String::new(),
            };
            let early = matches!(a, Ask::Early(_));
            let mut rows = Vec::new();
            if !early {
                rows.push((t(Key::HomeJudgeWithdrawable).to_string(), row_amount(s, &r, &r.claimable).whole));
            }
            match &covered {
                Some(c) => rows.extend(goes_rows(s, c)),
                None if !r.registered() => rows.push((t(Key::WalletPayoutCol).to_string(), if to.trim().is_empty() { t(Key::WalletPayoutEmpty).to_string() } else { crate::window::desk::rail::short(&to) })),
                None => {}
            }
            rows.push(gas.clone());
            let mut raw = vec![venue, (t(Key::WalletPayoutCol).to_string(), payout)];
            if !early {
                raw.push((t(Key::HomeJudgeWithdrawable).to_string(), row_amount(s, &r, &r.claimable).whole));
                raw.push((t(Key::MoneyRawUnit).to_string(), crate::money::integer(&r.claimable)));
            }
            let note = covered.is_some().then(|| t(Key::WalletGoesSays));
            if early {
                (format!("{} · {name}", t(Key::WalletEarly)), rows, raw, t(Key::WalletEarlyGo), note)
            } else {
                (format!("{} · {name}", t(Key::WalletWithdraw)), rows, raw, t(Key::WalletWithdraw), note)
            }
        }
        Ask::Batch => {
            let mut rows: Vec<(String, String)> = Vec::new();
            let mut raw: Vec<(String, String)> = Vec::new();
            for (name, to_here, v) in batch_card(s) {
                rows.push((name.clone(), v));
                raw.push((name, to_here));
            }
            rows.push(gas.clone());
            (t(Key::WalletBatchWithdraw).to_string(), rows, raw, t(Key::WalletWithdraw), Some(t(Key::WalletBatchSays)))
        }
    };
    let c = crate::window::desk::sheets::Confirm { id: ASK, title: &title, rows: &rows, raw: &raw, details: t(Key::ToastDetail), note: note.map(|n| (n, false)), cancel: t(Key::CfBack), go, enabled: !s.worker.busy(), aligned: true, ..Default::default() };
    if let Some(yes) = crate::window::desk::sheets::confirm(ctx, &c) {
        ctx.data_mut(|d| d.insert_temp::<Option<Ask>>(ask_id(), None));
        if yes {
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
            }
        }
    }
}

pub(crate) fn seat_of_row<'a>(s: &'a Shell, r: &wallet::Row) -> Option<&'a crate::watch::Seat> {
    s.seats.iter().find(|x| x.case_id == r.case_id && x.seat == r.seat)
}

fn deployment(ui: &mut egui::Ui, s: &mut Shell, i: usize) {
    let Some(r) = s.wallet_rows.get(i).cloned() else {
        galeed_ui::states::empty(ui, galeed_ui::icons::Glyph::Others, t(Key::WalletRowsNone));
        return;
    };
    let shrank = s.wallet_pushed.contains(&wallet::key_of(&r));
    let (name, sub) = row_words(s, &r);
    let (mark, state, why) = status_of(s, &r);
    let tone = match mark {
        Mark::Ok => Tone::Ok,
        Mark::Busy => Tone::Blue,
        _ => Tone::Warn,
    };
    galeed_ui::card::hero(ui, &name, &sub, false, &[galeed_ui::card::HeroPill { words: state.clone(), tone, live: false }]);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let expected = seat_of_row(s, &r).map(wallet::credited).unwrap_or_default();
    let covered = r.cover.clone().filter(|c| c.covered());
    let payout_words = if r.registered() {
        r.payout.clone()
    } else if let Some(c) = &covered {
        format!("{}\n{}", super::referral::shown(&c.payout), super::referral::code_words(s, &c.payout))
    } else if r.undetermined() {
        format!("{} · {why}", t(Key::WalletUndTag))
    } else {
        let to = s.payout_to();
        if to.trim().is_empty() { t(Key::WalletPayoutEmpty).to_string() } else { to }
    };
    let basis = covered.as_ref().map(|c| (t(if c.dues { Key::WalletBasis } else { Key::RefBasis }), basis_words(c)));
    let rows = basic_rows(s, &r, &expected, &payout_words, basis.as_ref());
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
    let early = early_key(s, &r);
    let declared = r.cover.as_ref().filter(|c| c.covered() && !r.registered()).map(|c| c.payout.clone());
    let payout_ready = crate::publish::payout_to(r.registered(), declared.as_deref(), &s.payout_to());
    let can = r.can_withdraw() && payout_ready.is_ok();
    let idle = !s.worker.busy();
    let (mut early_hit, mut one_hit) = (false, false);
    if early || r.claimable_any() {
        crate::window::desk::common::keys_row(ui, |ui| {
            if early && crate::window::desk::keys::key(ui, t(Key::WalletEarly), galeed_ui::button::Role::Secondary, idle).clicked() {
                early_hit = true;
            }
            if r.claimable_any() && crate::window::desk::keys::write_key(ui, t(Key::WalletWithdraw), galeed_ui::button::Role::Guide, idle && can).clicked() {
                one_hit = true;
            }
        });
        if let (true, Err(why)) = (r.claimable_any(), &payout_ready) {
            galeed_ui::paint::text(ui, &super::said(why), galeed_ui::tokens::Type::Small, c(C::Ink2));
        }
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    if early_hit {
        ask(ui.ctx(), Ask::Early(wallet::key_of(&r)));
    } else if one_hit {
        ask(ui.ctx(), Ask::One(wallet::key_of(&r)));
    }
    galeed_ui::card::card(ui, |ui| {
        galeed_ui::fold::fold(ui, "wallet.deployment.more", t(Key::ToastDetail), |ui| {
            galeed_ui::kv::kv(ui, &[(t(Key::CasesDetailVenue), galeed_ui::kv::Val::mono(&r.contract))]);
            galeed_ui::kv::kv(ui, &[(t(Key::StudioCurrencyThese), galeed_ui::kv::Val::mono(&r.token))]);
            galeed_ui::kv::kv(ui, &[(t(Key::ResignCaseId), galeed_ui::kv::Val::mono(&r.case_id))]);
            galeed_ui::kv::kv(ui, &[(t(Key::CasesDetailSeat), galeed_ui::kv::Val::mono(&r.seat.to_string()))]);
            galeed_ui::kv::kv(ui, &[(t(Key::WalletPayoutCol), galeed_ui::kv::Val::mono(&r.payout))]);
        });
    });
    ask_card(ui.ctx(), s);
}

fn row_amount(s: &Shell, r: &wallet::Row, raw: &crate::money::Raw) -> galeed_ui::layer::Amount {
    crate::money::amount(&s.token_rows, &r.token, raw)
}


fn rows_card(ui: &mut egui::Ui, s: &mut Shell) {
    let rows = s.wallet_rows.clone();
    let early_col = !s.wallet_prefs.auto_register;
    let mut cols = vec![Col::new(t(Key::PrecedentVenue)), Col::new(t(Key::HomeJudgeWithdrawable)), Col::new(t(Key::WalletColPayout))];
    if early_col {
        cols.push(Col::new(""));
    }
    let row_of = |i: usize| {
        let r = &rows[i];
        let (name, kind) = row_words(s, r);
        let (mark, words, why) = status_of(s, r);
        let lamp = if why.is_empty() { crate::window::desk::common::pill(mark, words) } else { Cell::Two(words, why) };
        let kind = if r.read_at == 0 { kind } else { format!("{kind} · {}", fill1(Key::WalletReadAt, &s.time_text(r.read_at))) };
        let mut row = vec![Cell::Two(name, kind), crate::money::cell(&s.token_rows, &r.token, &r.claimable), lamp];
        if early_col {
            row.push(if early_key(s, r) { Cell::Key(t(Key::WalletEarly).to_string()) } else { Cell::Empty });
        }
        row
    };
    let generation = crate::window::desk::common::gen_of(s, (rows.len(), early_col));
    let mut per_token: Vec<(String, u128)> = Vec::new();
    for (_, token, sum) in wallet::totals(&rows) {
        match per_token.iter_mut().find(|(t, _)| t.eq_ignore_ascii_case(&token)) {
            Some(x) => x.1 = x.1.saturating_add(sum),
            None => per_token.push((token, sum)),
        }
    }
    let mut totals: Vec<String> = per_token.iter().map(|(token, sum)| crate::money::show(&s.token_rows, token, &crate::money::Raw::units(*sum))).collect();
    let unread = wallet::unread_cells(&rows);
    if unread > 0 {
        totals.push(fill1(Key::WalletUnreadCells, &unread.to_string()));
    }
    let mut batch = false;
    let mut early: Option<usize> = None;
    let open = crate::window::desk::common::section(ui, t(Key::WalletRows), "", |ui| {
        let pressed = crate::window::desk::common::rows(ui, "wallet.rows", &cols, true, true, super::unread_or(s.cases_read && s.wallet_landed && s.wallet_says.is_none(), Key::WalletRowsNone), generation, rows.len(), row_of);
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
        if let Some(k) = s.wallet_rows.get(i).map(wallet::key_of) {
            s.push(crate::desk_nav::Frame::Deployment(k));
        }
        return;
    }
    if batch {
        ask(ui.ctx(), Ask::Batch);
    }
    if let Some(k) = early.and_then(|i| s.wallet_rows.get(i).map(wallet::key_of)) {
        ask(ui.ctx(), Ask::Early(k));
    }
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

pub fn set_auto_register(s: &mut Shell, on: bool) -> Result<(), String> {
    let Some(addr) = s.account() else { return Err(crate::ledger::REFUSED_KEY.to_string()) };
    let prefs = crate::desk_action::save_wallet_prefs(s, addr, crate::wallet::Set::AutoRegister(on))?;
    s.wallet_prefs = prefs;
    s.refusal = None;
    s.wallet_register_due();
    Ok(())
}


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


pub fn save_remind(s: &mut Shell, n: u64) {
    let Some(addr) = s.account() else { return };
    match crate::desk_action::save_wallet_prefs(s, addr, crate::wallet::Set::RemindSecs(n)) {
        Ok(prefs) => {
            s.wallet_prefs = prefs;
            s.refusal = None;
            s.remind_edit.land();
            crate::desk_trace::mark(galeed::marks::Feature::J14);
        }
        Err(e) => s.fail(crate::actions::Refusal::named(e)),
    }
}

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
            let to_here = match (&covered, r.registered()) {
                (_, true) => r.payout.clone(),
                (Some(c), _) => c.payout.clone(),
                (None, _) => to.clone(),
            };
            let v = match wallet::plan(r) {
                Plan::Skip => format!("{}\n{}", t(Key::CheckStateSKIPPED), super::referral::why_words(r.cover.as_ref().and_then(|c| c.undetermined.as_deref()).unwrap_or_default())),
                Plan::Nothing => t(Key::WalletPlanNothing).to_string(),
                Plan::Send if r.registered() => row_amount(s, r, &r.claimable).whole,
                Plan::Send => format!("{}\n{}", row_amount(s, r, &r.claimable).whole, crate::lang::fill1(if covered.is_some() { Key::WalletRegisterToDecl } else { Key::WalletRegisterTo }, &crate::window::desk::rail::short(&to_here))),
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

pub fn basic_rows(s: &Shell, r: &wallet::Row, expected: &wallet::Expected, payout_words: &str, basis: Option<&(&str, String)>) -> Vec<(String, String, String, bool)> {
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
    if let Some((k, v)) = basis {
        rows.push((k.to_string(), String::new(), v.clone(), false));
    }
    rows
}
