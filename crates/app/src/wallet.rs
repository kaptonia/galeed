use galeed::json::{self, Value};
use std::path::Path;

pub fn zero_address() -> String {
    galeed::hexform::encode(&[0u8; 20])
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub chain_id: u64,
    pub contract: String,
    pub item_key: String,
    pub standard: bool,
    pub token: String,
    pub payout: String,
    pub claimable: crate::money::Raw,
    pub case_id: String,
    pub seat: u64,
    pub state_name: String,
    pub holder: String,
    pub seats: Vec<(String, u64, String)>,
    pub read_at: u64,
    pub cover: Option<crate::publish::covered::RowCover>,
    pub taken: Vec<(String, u64)>,
    pub seat_covers: Vec<crate::publish::covered::SeatCover>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Session {
    pub now: Option<(String, bool)>,
    pub tried: Vec<String>,
    pub said: Vec<(String, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reg {
    Registered,
    Registering,
    Unregistered,
}

pub fn reg_of(row: &Row, prefs: &Prefs, in_flight: Option<&str>) -> Reg {
    let key = key_of(row);
    if row.registered() {
        Reg::Registered
    } else if prefs.registering.iter().any(|m| m.key == key) || in_flight == Some(key.as_str()) {
        Reg::Registering
    } else {
        Reg::Unregistered
    }
}

pub fn blank_marks(prefs: &Prefs, signing: Option<&str>) -> Vec<String> {
    prefs.registering.iter().filter(|m| m.tx.is_empty() && signing != Some(m.key.as_str())).map(|m| m.key.clone()).collect()
}

pub fn blank_gone(blank: &[String], idle: &[u64], rows: &[Row], fresh: &[String]) -> Vec<String> {
    blank.iter().filter(|k| chain_of(k).is_some_and(|c| idle.contains(&c)) && fresh.contains(k) && rows.iter().any(|r| key_of(r) == **k && !r.registered())).cloned().collect()
}

pub fn settle_marks(prefs: &mut Prefs, rows: &[Row], gone: &[String], signing: Option<&str>) {
    let open: Vec<String> = rows.iter().filter(|r| !r.registered()).map(key_of).collect();
    prefs.registering.retain(|m| !(m.tx.is_empty() && gone.contains(&m.key) && signing != Some(m.key.as_str())) && (open.contains(&m.key) || !rows.iter().any(|r| key_of(r) == m.key)));
}

pub fn register_due(row: &Row, prefs: &Prefs, tried: &[String], accepted: bool, auto: bool) -> bool {
    let key = key_of(row);
    let covered = row.cover.as_ref().is_some_and(|c| c.covered() && !c.payout.is_empty());
    let sent = prefs.registering.iter().any(|m| m.key == key);
    covered && !row.registered() && accepted && !sent && (!auto || (prefs.auto_register && !tried.contains(&key)))
}

impl Row {
    pub fn taken_seat(&self, case: &str, seat: u64) -> bool {
        self.taken.iter().any(|(c, n)| *n == seat && c.eq_ignore_ascii_case(case))
    }

    pub fn seat_cover(&self, case: &str, seat: u64) -> Option<&crate::publish::covered::RowCover> {
        self.seat_covers.iter().find(|s| s.seat == seat && s.case.eq_ignore_ascii_case(case)).and_then(|s| s.cover.as_ref())
    }

    pub fn registered(&self) -> bool {
        !self.payout.trim().is_empty() && self.payout.to_ascii_lowercase() != zero_address()
    }

    pub fn can_withdraw(&self) -> bool {
        amount(&self.claimable) > 0 && !self.undetermined()
    }

    pub fn undetermined(&self) -> bool {
        !self.registered() && self.cover.as_ref().is_some_and(|c| c.undetermined.is_some())
    }

    pub fn claimable_any(&self) -> bool {
        amount(&self.claimable) > 0
    }


    pub fn final_seat(&self) -> bool {
        if self.seats.is_empty() {
            return galeed_venue::seat::is_final(&self.state_name);
        }
        self.seats.iter().all(|(_, _, st)| galeed_venue::seat::is_final(st))
    }
}

pub fn amount(s: &crate::money::Raw) -> u128 {
    s.or_zero()
}

pub fn unread_cells(rows: &[Row]) -> usize {
    rows.iter().filter(|r| r.claimable.value().is_none()).count()
}

pub fn totals(rows: &[Row]) -> Vec<(String, String, u128)> {
    let mut out: Vec<(String, String, u128)> = Vec::new();
    for r in rows.iter().filter(|r| r.claimable.value().is_some()) {
        let key = (r.item_key.clone(), r.token.clone());
        match out.iter_mut().find(|(i, t, _)| *i == key.0 && *t == key.1) {
            Some(row) => row.2 = row.2.saturating_add(amount(&r.claimable)),
            None => out.push((key.0, key.1, amount(&r.claimable))),
        }
    }
    out
}

pub fn sums(rows: &[Row]) -> Vec<(u64, String, u128)> {
    let mut out: Vec<(u64, String, u128)> = Vec::new();
    let mut chains: Vec<u64> = Vec::new();
    for r in rows {
        if !chains.contains(&r.chain_id) {
            chains.push(r.chain_id);
        }
    }
    for chain in chains {
        let here: Vec<Row> = rows.iter().filter(|r| r.chain_id == chain).cloned().collect();
        for (_, token, sum) in totals(&here) {
            match out.iter_mut().find(|(c, t, _)| *c == chain && t.eq_ignore_ascii_case(&token)) {
                Some(x) => x.2 = x.2.saturating_add(sum),
                None => out.push((chain, token, sum)),
            }
        }
    }
    out
}


#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Expected {
    pub standby: Option<u128>,
    pub litigation: Option<u128>,
}

impl Expected {
    pub fn sum(&self) -> Option<u128> {
        Some(self.standby?.saturating_add(self.litigation?))
    }

}

pub fn credited(seat: &crate::watch::Seat) -> Expected {
    let read = |r: &crate::money::Raw| r.value();
    Expected { standby: read(&seat.standby_credited), litigation: read(&seat.ruling_credited) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    NotWithdrawn,
    Pushed,
}

impl Why {
    pub fn key(self) -> &'static str {
        match self {
            Why::NotWithdrawn => "wallet.why.not-withdrawn",
            Why::Pushed => "wallet.why.pushed",
        }
    }

    pub fn sentence(self) -> crate::lang::Key {
        match self {
            Why::NotWithdrawn => crate::lang::Key::WalletWhyNotWithdrawn,
            Why::Pushed => crate::lang::Key::WalletWhyPushed,
        }
    }
}

pub fn explain(e: &Expected, claimable: u128, state_name: &str, shrank: bool) -> Vec<Why> {
    let _ = state_name;
    let mut out = Vec::new();
    if shrank {
        out.push(Why::Pushed);
    }
    if claimable > 0 && e.sum().is_some_and(|sum| sum > 0 && claimable >= sum) {
        out.push(Why::NotWithdrawn);
    }
    out
}

pub fn explain_row(e: &Expected, r: &Row, shrank: bool) -> Vec<Why> {
    let scoped = if r.seats.len() > 1 { Expected { standby: None, litigation: e.litigation } } else { e.clone() };
    explain(&scoped, amount(&r.claimable), &r.state_name, shrank)
}


pub fn pushed(before: &crate::money::Raw, after: &crate::money::Raw) -> bool {
    amount(after) < amount(before)
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    Send,
    Nothing,
    Skip,
}

impl Plan {
    pub fn key(self) -> &'static str {
        match self {
            Plan::Send => "wallet.plan.send",
            Plan::Nothing => "wallet.plan.nothing",
            Plan::Skip => "wallet.plan.skip",
        }
    }

    pub fn sentence(self) -> crate::lang::Key {
        match self {
            Plan::Send => crate::lang::Key::WalletPlanSend,
            Plan::Nothing => crate::lang::Key::WalletPlanNothing,
            Plan::Skip => crate::lang::Key::CheckStateSKIPPED,
        }
    }
}

pub fn plan(row: &Row) -> Plan {
    if !row.claimable_any() {
        Plan::Nothing
    } else if row.undetermined() {
        Plan::Skip
    } else {
        Plan::Send
    }
}

pub fn polled(rows: &[Row]) -> Vec<Row> {
    rows.iter().filter(|r| !(r.final_seat() && amount(&r.claimable) == 0)).cloned().collect()
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reminder {
    pub chain_id: u64,
    pub token: String,
    pub contract: String,
    pub claimable: crate::money::Raw,
    pub days: u64,
}

pub fn reminders(rows: &[Row], since: &[(String, u64)], now: u64, secs: u64) -> Vec<Reminder> {
    rows.iter()
        .filter(|r| r.final_seat() && amount(&r.claimable) > 0)
        .filter_map(|r| {
            let at = since.iter().find(|(k, _)| *k == key_of(r)).map(|(_, t)| *t)?;
            let waited = now.saturating_sub(at);
            (waited >= secs).then(|| Reminder { chain_id: r.chain_id, token: r.token.clone(), contract: r.contract.clone(), claimable: r.claimable.clone(), days: waited / 86_400 })
        })
        .collect()
}


pub fn key_of(row: &Row) -> String {
    format!("{}{SEP}{}{SEP}{}{SEP}{}", row.chain_id, row.contract.to_ascii_lowercase(), row.token.to_ascii_lowercase(), row.holder.to_ascii_lowercase())
}

pub const SEP: &str = ":";

pub fn chain_of(key: &str) -> Option<u64> {
    key.split(SEP).next()?.parse().ok()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub key: String,
    pub claimable: crate::money::Raw,
    pub at: u64,
}

pub fn note_read(prefs: &mut Prefs, rows: &[Row], now: u64) -> Vec<String> {
    let mut shrank = Vec::new();
    for r in rows {
        let key = key_of(r);
        match prefs.seen.iter_mut().find(|s| s.key == key) {
            Some(seen) => {
                if pushed(&seen.claimable, &r.claimable) {
                    shrank.push(key.clone());
                }
                if amount(&seen.claimable) != amount(&r.claimable) {
                    seen.claimable = r.claimable.clone();
                    seen.at = now;
                }
            }
            None => prefs.seen.push(Seen { key, claimable: r.claimable.clone(), at: now }),
        }
    }
    prefs.seen.sort_by(|a, b| a.key.cmp(&b.key));
    shrank
}

pub fn reminders_now(prefs: &Prefs, rows: &[Row], now: u64) -> Vec<Reminder> {
    let since: Vec<(String, u64)> = prefs.seen.iter().map(|s| (s.key.clone(), s.at)).collect();
    reminders(rows, &since, now, prefs.remind_secs)
}

pub const SEEN_UNWRITTEN: &str = "wallet.seen-unwritten";
pub const SECTION: &str = "wallet";
pub const KEY_REMIND_SECS: &str = "remindSecs";
pub const KEY_REMIND_DAYS: &str = "remindDays";
pub const KEY_SEEN: &str = "seen";
pub const KEY_SEEN_KEY: &str = "key";
pub const KEY_SEEN_CLAIMABLE: &str = "claimable";
pub const KEY_SEEN_AT: &str = "at";
pub const REMIND_SECS: u64 = 7 * 86_400;
pub const KEY_AUTO_REGISTER: &str = "autoRegister";
pub const KEY_REGISTERING: &str = "registering";
pub const KEY_TX: &str = "tx";
pub const AUTO_REGISTER: bool = true;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Registering {
    pub key: String,
    pub tx: String,
    pub at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prefs {
    pub remind_secs: u64,
    pub seen: Vec<Seen>,
    pub auto_register: bool,
    pub registering: Vec<Registering>,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs { remind_secs: REMIND_SECS, seen: Vec::new(), auto_register: AUTO_REGISTER, registering: Vec::new() }
    }
}

impl Prefs {
    pub fn of(section: Option<&Value>) -> Prefs {
        let Some(v) = section else { return Prefs::default() };
        let secs = match (v.get(KEY_REMIND_SECS), v.get(KEY_REMIND_DAYS)) {
            (Some(Value::Int(n)), _) => *n,
            (_, Some(Value::Int(days))) => days.saturating_mul(86_400),
            _ => REMIND_SECS,
        };
        let auto_register = match v.get(KEY_AUTO_REGISTER) {
            Some(Value::Bool(b)) => *b,
            _ => AUTO_REGISTER,
        };
        Prefs { remind_secs: secs, seen: seen_of(v), auto_register, registering: registering_of(v) }
    }

    pub fn value(&self) -> Value {
        let mut m = vec![
            (KEY_AUTO_REGISTER.to_string(), Value::Bool(self.auto_register)),
            (
                KEY_REGISTERING.to_string(),
                Value::Arr(self.registering.iter().map(|r| Value::Obj(vec![(KEY_SEEN_AT.to_string(), Value::Int(r.at)), (KEY_SEEN_KEY.to_string(), Value::Str(r.key.clone())), (KEY_TX.to_string(), Value::Str(r.tx.clone()))])).collect()),
            ),
            (KEY_REMIND_SECS.to_string(), Value::Int(self.remind_secs)),
            (
                KEY_SEEN.to_string(),
                Value::Arr(
                    self.seen
                        .iter()
                        .map(|s| {
                            Value::Obj(vec![
                                (KEY_SEEN_AT.to_string(), Value::Int(s.at)),
                                (KEY_SEEN_CLAIMABLE.to_string(), s.claimable.face()),
                                (KEY_SEEN_KEY.to_string(), Value::Str(s.key.clone())),
                            ])
                        })
                        .collect(),
                ),
            ),
        ];
        m.sort_by(|a, b| a.0.cmp(&b.0));
        Value::Obj(m)
    }
}

fn registering_of(v: &Value) -> Vec<Registering> {
    match v.get(KEY_REGISTERING) {
        Some(Value::Arr(rows)) => rows
            .iter()
            .filter_map(|r| {
                Some(Registering {
                    key: r.get(KEY_SEEN_KEY)?.as_str()?.to_string(),
                    tx: r.get(KEY_TX).and_then(Value::as_str).unwrap_or_default().to_string(),
                    at: r.get(KEY_SEEN_AT).and_then(Value::as_int).unwrap_or(0),
                })
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn seen_of(v: &Value) -> Vec<Seen> {
    match v.get(KEY_SEEN) {
        Some(Value::Arr(rows)) => rows
            .iter()
            .filter_map(|r| {
                Some(Seen {
                    key: r.get(KEY_SEEN_KEY)?.as_str()?.to_string(),
                    claimable: crate::money::Raw::of(r.get(KEY_SEEN_CLAIMABLE)?.as_str()?),
                    at: match r.get(KEY_SEEN_AT) {
                        Some(Value::Int(n)) => *n,
                        _ => 0,
                    },
                })
            })
            .collect(),
        _ => Vec::new(),
    }
}



pub fn read(data: &Path, addr: &str) -> Prefs {
    let section = galeed_store::identity::read_settings(data, addr).ok().and_then(|v| v.get(SECTION).cloned());
    Prefs::of(section.as_ref())
}

pub fn change(data: &Path, addr: &str, edit: impl FnOnce(&mut Prefs)) -> (Prefs, Result<(), String>) {
    let _turn = crate::kept::changing();
    let mut prefs = read(data, addr);
    edit(&mut prefs);
    let wrote = write(data, addr, &prefs);
    (prefs, wrote)
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Set {
    RemindSecs(u64),
    AutoRegister(bool),
}

impl Set {
    pub fn apply(self, prefs: &mut Prefs) {
        match self {
            Set::RemindSecs(n) => prefs.remind_secs = n,
            Set::AutoRegister(on) => prefs.auto_register = on,
        }
    }
}

fn write(data: &Path, addr: &str, prefs: &Prefs) -> Result<(), String> {
    let _turn = crate::kept::changing();
    galeed_store::identity::bed(data, addr).map_err(|e| e.kind().to_string())?;
    let current = galeed_store::identity::read_settings(data, addr).map_err(|e| e.kind().to_string())?;
    let Value::Obj(mut members) = current else { return Err(galeed_store::places::SETTINGS.to_string()) };
    members.retain(|(k, _)| k != SECTION);
    members.push((SECTION.to_string(), prefs.value()));
    members.sort_by(|a, b| a.0.cmp(&b.0));
    let at = galeed_store::places::settings_path(data, addr).ok_or_else(|| addr.to_string())?;
    galeed_store::local::write(&at, &json::canonical(&Value::Obj(members)).map_err(|t| t.name().to_string())?).map_err(|e| e.to_string())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub item: crate::watch::Item,
    pub at: String,
    pub token: String,
    pub holder: String,
    pub seats: Vec<(String, u64, String)>,
}

pub fn accounts(seats: &[crate::watch::Seat], items: &[crate::watch::Item], me: &str) -> Vec<Account> {
    group(seats, items, |seat| if seat.judge.trim().is_empty() { me.to_ascii_lowercase() } else { seat.judge.to_ascii_lowercase() })
}


fn group(seats: &[crate::watch::Seat], items: &[crate::watch::Item], holder_of: impl Fn(&crate::watch::Seat) -> String) -> Vec<Account> {
    let mut out: Vec<Account> = Vec::new();
    for (seat, item) in seats.iter().zip(items) {
        let at = seat.venue_at(item).to_ascii_lowercase();
        if at.is_empty() || seat.token.is_empty() {
            continue;
        }
        let (holder, token) = (holder_of(seat), seat.token.to_ascii_lowercase());
        let entry = (seat.case_id.clone(), seat.seat, seat.state_name.clone());
        match out.iter_mut().find(|a| a.item.chain_id == item.chain_id && a.at == at && a.token == token && a.holder == holder) {
            Some(acc) => acc.seats.push(entry),
            None => out.push(Account { item: item.clone(), at, token, holder, seats: vec![entry] }),
        }
    }
    out
}

#[cfg(test)]
mod accounts_tests {
    use super::*;
    use crate::watch::{Item, Seat};

    #[test]
    fn an_old_keys_fees_are_its_own_account() {
        let me = "0xAAAA000000000000000000000000000000000001";
        let old = "0xbbbb000000000000000000000000000000000002";
        let item = Item { chain_id: 1, contract: "0xVenue".into(), ..Item::default() };
        let seat = |case: &str, judge: &str, token: &str| Seat { case_id: case.into(), seat: 0, judge: judge.into(), token: token.into(), state_name: "Seated".into(), ..Seat::default() };
        let seats = vec![seat("0xc1", "", "0xT"), seat("0xc2", &me.to_ascii_lowercase(), "0xt"), seat("0xc3", old, "0xT"), seat("0xc4", "", ""), seat("0xc5", "", "0xU")];
        let other_chain = Item { chain_id: 2, ..item.clone() };
        let mut items = vec![item.clone(); 5];
        let got = accounts(&seats, &items, me);
        let view: Vec<(&str, &str, Vec<&str>)> = got.iter().map(|a| (a.holder.as_str(), a.token.as_str(), a.seats.iter().map(|s| s.0.as_str()).collect())).collect();
        let me_l = me.to_ascii_lowercase();
        assert_eq!(view, vec![(me_l.as_str(), "0xt", vec!["0xc1", "0xc2"]), (old, "0xt", vec!["0xc3"]), (me_l.as_str(), "0xu", vec!["0xc5"])]);
        assert!(got.iter().all(|a| a.at == "0xvenue"));
        items[1] = other_chain;
        assert_eq!(accounts(&seats, &items, me).len(), 4, "another chain is another account");
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn an_account_with_several_seats_is_never_explained_by_one_seats_figures() {
        let e = Expected { standby: Some(100), litigation: Some(50) };
        let row = |seats: usize, state: &str| Row { claimable: crate::money::Raw::units(150), state_name: state.into(), seats: (0..seats).map(|i| ("0xc".to_string(), i as u64, state.to_string())).collect(), ..Row::default() };
        let done = galeed_venue::seat::STATES.iter().copied().find(|s| galeed_venue::seat::is_final(s)).expect("a final state");
        assert_eq!(explain_row(&e, &row(1, done), false), vec![Why::NotWithdrawn], "one seat: the account is that seat");
        assert!(explain_row(&e, &row(2, done), false).is_empty(), "several seats: no cross-scope comparison");
    }
    use super::*;

    fn row(contract: &str, item: &str, token: &str, payout: &str, claimable: &str, state: &str) -> Row {
        Row {
            chain_id: 31337,
            contract: contract.into(),
            item_key: item.into(),
            standard: true,
            token: token.into(),
            payout: payout.into(),
            claimable: crate::money::Raw::of(claimable),
            case_id: "0xc".into(),
            seat: 0,
            state_name: state.into(),
            ..Row::default()
        }
    }

    const SEATED: &str = galeed_venue::seat::STATES[0];
    const DISPUTED: &str = galeed_venue::seat::STATES[1];
    const RULED: &str = galeed_venue::seat::STATES[2];
    const PAYOUT: &str = "0x00000000000000000000000000000000000000aa";

    #[test]
    fn the_rows_add_up_by_item_and_never_across_items() {
        let rows = vec![
            row("0x1", "0xitemA", "0xtok", PAYOUT, "100", RULED),
            row("0x2", "0xitemA", "0xtok", PAYOUT, "50", RULED),
            row("0x3", "0xitemB", "0xtok", PAYOUT, "7", RULED),
        ];
        let t = totals(&rows);
        assert_eq!(t.len(), 2, "两项各一行合计,**永不并成一个数**");
        assert_eq!(t[0], ("0xitemA".to_string(), "0xtok".to_string(), 150));
        assert_eq!(t[1].2, 7);
    }

    #[test]
    fn the_same_token_address_on_two_chains_is_two_sums_whatever_order_the_rows_come_in() {
        let on = |chain_id: u64, contract: &str, claimable: &str| Row { chain_id, ..row(contract, "0xitemA", "0xTok", PAYOUT, claimable, RULED) };
        let (a, b, c) = (on(1, "0x1", "100"), on(10, "0x1", "7"), on(1, "0x2", "50"));
        for rows in [vec![a.clone(), b.clone(), c.clone()], vec![a.clone(), c.clone(), b.clone()], vec![b, a, c]] {
            let mut got = sums(&rows);
            got.sort();
            assert_eq!(got, vec![(1, "0xTok".to_string(), 150), (10, "0xTok".to_string(), 7)], "victim: a judge who reconciles by a total that counts another network's coins, or one network's twice");
        }
    }

    #[test]
    fn a_claimable_that_does_not_read_is_left_out_of_the_total_and_counted() {
        let rows = vec![row("0x1", "0xitemA", "0xtok", PAYOUT, "100", RULED), row("0x2", "0xitemA", "0xtok", PAYOUT, "不是数", RULED)];
        assert_eq!(totals(&rows), vec![("0xitemA".to_string(), "0xtok".to_string(), 100)]);
        assert_eq!(unread_cells(&rows), 1);
        let foot = include_str!("window/desk_wallet.rs");
        assert!(foot.contains("totals.push(fill1(Key::WalletUnreadCells"), "页脚说几格未读");
    }

    #[test]
    fn the_difference_is_explained_by_the_two_ways_the_credited_fields_show() {
        let e = Expected { standby: Some(100), litigation: Some(900) };
        assert_eq!(explain(&e, 1_000, RULED, false), vec![Why::NotWithdrawn]);
        assert_eq!(explain(&e, 1_000, SEATED, false), vec![Why::NotWithdrawn], "在途席已记的也是已记");
        assert_eq!(explain(&e, 0, RULED, true), vec![Why::Pushed]);
        assert!(explain(&e, 0, RULED, false).is_empty());
        assert!(explain(&e, 0, DISPUTED, false).is_empty());
        let unknown = Expected { standby: None, litigation: Some(900) };
        assert_eq!(unknown.sum(), None);
        assert!(explain(&unknown, 900, RULED, false).is_empty(), "no total to compare against: nothing said");
        assert_eq!(e.sum(), Some(1_000));
        let mut seat = crate::watch::Seat::default();
        seat.standby_credited = crate::money::Raw::of("0x64");
        seat.ruling_credited = crate::money::Raw::of("0x0");
        assert_eq!(credited(&seat), Expected { standby: Some(100), litigation: Some(0) }, "两格照值读");
        assert_eq!(credited(&crate::watch::Seat::default()).standby, None, "脸上没有即未读");
    }

    #[test]
    fn a_row_with_no_payout_withdraws_and_registers_by_it() {
        let none = row("0x1", "0xi", "0xtok", &zero_address(), "100", RULED);
        assert!(!none.registered());
        assert!(none.can_withdraw());
        assert_eq!(plan(&none), Plan::Send);
        let ok = row("0x1", "0xi", "0xtok", PAYOUT, "100", RULED);
        assert!(ok.can_withdraw());
        assert_eq!(plan(&ok), Plan::Send);
        assert_eq!(plan(&row("0x1", "0xi", "0xtok", PAYOUT, "0", RULED)), Plan::Nothing);
    }

    #[test]
    fn a_venue_that_pushed_is_money_arrived_not_an_error() {
        let r = crate::money::Raw::of;
        assert!(pushed(&r("100"), &r("0")), "可提额自己变小即是场所推了");
        assert!(!pushed(&r("100"), &r("100")));
        assert!(!pushed(&r("100"), &r("120")), "变大是又结了一笔,不是推付");
    }

    #[test]
    fn the_reminder_waits_for_a_final_seat_and_goes_the_moment_it_is_emptied() {
        let r = row("0x1", "0xi", "0xtok", PAYOUT, "100", RULED);
        let since = vec![(key_of(&r), 0u64)];
        let day = 86_400;
        assert!(reminders(&[r.clone()], &since, 6 * day, REMIND_SECS).is_empty(), "不到七天不提醒");
        let out = reminders(&[r.clone()], &since, 7 * day, REMIND_SECS);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].days, 7);
        let emptied = Row { claimable: "0".into(), ..r.clone() };
        assert!(reminders(&[emptied], &since, 30 * day, REMIND_SECS).is_empty());
        let flying = Row { state_name: SEATED.into(), ..r };
        assert!(reminders(&[flying], &since, 30 * day, REMIND_SECS).is_empty());
    }

    #[test]
    fn a_settled_deployment_leaves_the_polling_set() {
        let settled = row("0x1", "0xi", "0xtok", PAYOUT, "0", RULED);
        let owing = row("0x2", "0xi", "0xtok", PAYOUT, "5", RULED);
        let flying = row("0x3", "0xi", "0xtok", PAYOUT, "0", SEATED);
        let left = polled(&[settled, owing, flying]);
        assert_eq!(left.len(), 2, "终局且为零的那一处出;还在途的留着");
        assert!(left.iter().all(|r| r.contract != "0x1"));
    }

    #[test]
    fn the_wallet_section_reads_back_what_it_wrote() {
        let p = Prefs::of(None);
        assert_eq!(p.remind_secs, REMIND_SECS);
        let kept = Prefs { remind_secs: 3 * 86_400, seen: Vec::new(), auto_register: false, registering: vec![Registering { key: "1:0xd:0xt:0xh".into(), tx: format!("0x{}", "ab".repeat(32)), at: 7 }] };
        assert_eq!(Prefs::of(Some(&kept.value())), kept);
    }

    #[test]
    fn the_reminder_is_seconds_and_old_days_still_read() {
        let old = galeed::json::read_open(br#"{"remindDays":3,"seen":[]}"#).unwrap();
        assert_eq!(Prefs::of(Some(&old)).remind_secs, 3 * 86_400, "旧档的天数照认");
        let both = galeed::json::read_open(br#"{"remindDays":3,"remindSecs":5400}"#).unwrap();
        assert_eq!(Prefs::of(Some(&both)).remind_secs, 5_400, "新格为准");
        let written = Prefs { remind_secs: 5_400, ..Prefs::default() }.value();
        assert!(written.get(KEY_REMIND_DAYS).is_none() && written.get(KEY_REMIND_SECS) == Some(&Value::Int(5_400)), "写出只带秒");
    }

    #[test]
    fn automatic_registration_reads_on_where_the_key_is_absent() {
        assert!(Prefs::of(None).auto_register);
        let old = galeed::json::read_open(br#"{"remindDays":7,"seen":[]}"#).unwrap();
        assert!(Prefs::of(Some(&old)).auto_register);
        assert!(Prefs::of(Some(&old)).registering.is_empty());
        let off = galeed::json::read_open(br#"{"autoRegister":false,"remindDays":7}"#).unwrap();
        assert!(!Prefs::of(Some(&off)).auto_register);
    }

    #[test]
    fn a_register_mark_left_by_a_closed_desk_goes_once_no_node_holds_a_transaction_of_the_account_and_stays_while_one_does() {
        let cover = crate::publish::covered::RowCover { payout: "0x00000000000000000000000000000000000000d1".into(), declaration: "0x01".into(), dues: true, ..Default::default() };
        let row = Row { chain_id: 1, contract: "0xc0".into(), token: "0x70".into(), holder: "0xh1".into(), claimable: crate::money::Raw::units(5), cover: Some(cover), ..Row::default() };
        let other = Row { contract: "0xc1".into(), ..row.clone() };
        let (k, ko) = (key_of(&row), key_of(&other));
        assert_eq!(chain_of(&k), Some(1));
        let tx = format!("0x{}", "ab".repeat(32));
        let left = Prefs { registering: vec![Registering { key: k.clone(), tx: String::new(), at: 1 }, Registering { key: ko.clone(), tx: tx.clone(), at: 1 }], ..Prefs::default() };
        let rows = vec![row.clone(), other.clone()];
        let fresh = vec![k.clone(), ko.clone()];
        let blank = blank_marks(&left, None);
        assert_eq!(blank, vec![k.clone()], "only a mark with no transaction is in doubt");
        assert!(blank_marks(&left, Some(&k)).is_empty(), "the registration this desk is signing now is not in doubt");
        let held = blank_gone(&blank, &[], &rows, &fresh);
        let mut p = left.clone();
        settle_marks(&mut p, &rows, &held, None);
        assert!(!register_due(&row, &p, &[], true, true) && !register_due(&row, &p, &[], true, false), "victim: a judge whose desk closed after a node took the registration; while the node holds a transaction of the account the registration is not sent again");
        assert_eq!(reg_of(&row, &p, None), Reg::Registering);
        let gone = blank_gone(&blank, &[1], &rows, &fresh);
        assert_eq!(gone, vec![k.clone()]);
        let mut p = left.clone();
        settle_marks(&mut p, &rows, &gone, None);
        assert_eq!(p.registering.iter().map(|m| (m.key.clone(), m.tx.clone())).collect::<Vec<_>>(), vec![(ko.clone(), tx.clone())], "a mark with its transaction stays");
        assert!(register_due(&row, &p, &[], true, true) && register_due(&row, &p, &[], true, false), "victim: a judge whose desk closed while it was signing a registration no node took; the deployment registers again, by itself and by hand");
        assert_eq!(reg_of(&row, &p, None), Reg::Unregistered);
        let mut p = left.clone();
        settle_marks(&mut p, &rows, &gone, Some(&k));
        assert!(p.registering.iter().any(|m| m.key == k), "a registration this desk began signing after the read stays marked");
        assert!(blank_gone(&blank, &[1], &rows, std::slice::from_ref(&ko)).is_empty(), "a row kept from an earlier read decides nothing");
        assert!(blank_gone(&blank, &[10], &rows, &fresh).is_empty(), "the pool of another chain decides nothing");
    }

    #[test]
    fn a_covered_row_registers_once_by_itself() {
        let cover = crate::publish::covered::RowCover { payout: "0x00000000000000000000000000000000000000d1".into(), declaration: "0x01".into(), dues: true, ..Default::default() };
        let r = Row { contract: "0xc0".into(), token: "0x70".into(), claimable: crate::money::Raw::units(5), cover: Some(cover.clone()), ..Row::default() };
        let on = Prefs::default();
        assert!(register_due(&r, &on, &[], true, true), "被覆盖、未登记、已接下、出厂开即发");
        assert!(!register_due(&r, &on, &[], false, true), "只是入席还没接下:不发");
        assert!(!register_due(&r, &on, &[key_of(&r)], true, true), "这一轮试过的不再发");
        assert!(register_due(&r, &on, &[key_of(&r)], true, false), "提前登记照按");
        let marked = Prefs { registering: vec![Registering { key: key_of(&r), tx: String::new(), at: 1 }], ..Prefs::default() };
        assert!(!register_due(&r, &marked, &[], true, true) && !register_due(&r, &marked, &[], true, false), "一部署一笔:发过的(连没上链的)不再发");
        assert_eq!(reg_of(&r, &marked, None), Reg::Registering);
        let off = Prefs { auto_register: false, ..Prefs::default() };
        assert!(!register_due(&r, &off, &[], true, true) && register_due(&r, &off, &[], true, false), "设置关:不自动发,留提前登记");
        let mine = Row { cover: None, ..r.clone() };
        assert!(!register_due(&mine, &on, &[], true, true), "未被覆盖的一笔不多");
        let und = Row { cover: Some(crate::publish::covered::RowCover { undetermined: Some("payout-undetermined".into()), ..Default::default() }), ..r.clone() };
        assert!(!register_due(&und, &on, &[], true, true), "判不出不发");
        assert_eq!(plan(&und), Plan::Skip, "批量跳过判不出的行");
        assert!(und.claimable_any() && und.undetermined() && !und.can_withdraw(), "未登记而判不出:有可领也不能提");
        assert!(r.can_withdraw() && !r.undetermined(), "被覆盖而判得出:能提(去声明的地址)");
        let done = Row { payout: "0x00000000000000000000000000000000000000d1".into(), ..r.clone() };
        assert!(!register_due(&done, &on, &[], true, true) && reg_of(&done, &marked, None) == Reg::Registered);
        assert_eq!(plan(&Row { cover: und.cover.clone(), ..done }), Plan::Send, "已登记的照提,不判覆盖");
    }
}
