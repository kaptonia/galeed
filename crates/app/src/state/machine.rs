use crate::lang::Key;
use super::*;

impl Shell {
    pub fn offline(&self) -> bool {
        let Some(addr) = self.account() else { return false };
        let addr = addr.as_str();
        crate::audit::wire_of(&self.data, addr).is_none()
            || self.audit.says.is_some()
            || crate::audit::State::of(self.audit.report.as_ref()) == crate::audit::State::Unavailable
            || crate::exit::state(&self.data, addr).unread.is_some()
    }

    pub(super) fn recorded(&mut self, key: Key) {
        let line = crate::lang::t(key).to_string();
        if self.offline() {
            self.toast.say(format!("{line}\n{}", crate::lang::t(Key::OfflineCheckFirst)));
        } else {
            self.toast.say(line);
        }
    }

    pub(super) fn offline_line(&mut self) {
        if self.offline() {
            self.toast.say(crate::lang::t(Key::OfflineCheckFirst));
        }
    }

    pub fn retrieve(&mut self, from: &str, replace: bool, at: u64) {
        let Some(addr) = self.account() else { return };
        let (data, registry, from, pw) = (self.data.clone(), self.wire.registry.clone(), from.trim().to_string(), self.retrieve_pw.clone());
        let ctx = self.reader.ctx.clone();
        crate::desk_action::read(self, crate::work::of(&ctx), true, crate::desk_task::Read::ExitRetrieve, move || {
            let home = crate::exit::home_wire(&data, &addr, &registry);
            let w = home.as_ref().map(crate::exit::of).unwrap_or_else(|| crate::exit::nowhere());
            let path = std::path::PathBuf::from(&from);
            let is_backup = path.extension().is_some_and(|e| e.to_string_lossy() == crate::backup::EXT);
            let source = if is_backup { crate::exit::Source::Backup { file: &path, password: pw.expose().as_bytes() } } else { crate::exit::Source::Bundle(&path) };
            let got = crate::exit::retrieve(&data, &addr, &source, replace, &w, at);
            Box::new(move |s: &mut Shell| match got {
                Ok(crate::exit::Retrieved::Clashes(clashes)) => {
                    s.refusal = None;
                    s.modal = Some(Modal::RetrieveClash { from, clashes });
                }
                Ok(crate::exit::Retrieved::Placed { taken, anchored, aside }) => {
                    s.refusal = None;
                    s.modal = None;
                    s.swapped = aside.is_some();
                    s.retrieved = Some((taken, anchored, aside));
                    s.retrieve_pw.clear();
                    s.read_ledger();
                }
                Err(r) => {
                    s.modal = None;
                    s.fail(r);
                }
            })
        });
    }

    pub fn rotate_verifier(&self, to: &str, steps: Option<crate::work::Steps>) -> Result<crate::work::Job, crate::actions::Refusal> {
        if self.worker.busy() {
            return Err(crate::actions::Refusal::Busy);
        }
        let from = self.key().map(str::to_string).ok_or(crate::actions::Refusal::named(crate::audit::NO_KEY.into()))?;
        let to = to.trim().to_ascii_lowercase();
        if galeed_cli::succession::to_itself(&from, &to) {
            return Err(crate::actions::Refusal::named(crate::tenure::R_CYCLE.into()));
        }
        if !self.seat_keys().iter().any(|k| k.address.eq_ignore_ascii_case(&to)) {
            return Err(crate::actions::Refusal::named(crate::tenure::R_TO.into()));
        }
        let Some(who) = self.signer() else { return Err(crate::actions::Refusal::ScreenLocked) };
        let wire = crate::served::wire_of(&self.data, &from).map_err(crate::actions::Refusal::named)?;
        let to = crate::moves::NewKey::Held(crate::account::Signer::of(&self.data, &to));
        Ok(crate::work::Job::Desk { data: self.data.clone(), signer: who, what: crate::work::DeskJob::ServiceMigrate { wire, to, at: crate::deskcore::now(), out: None, steps } })
    }

    pub(super) fn bed_and_seed(&mut self, address: &str) {
        if let Err(r) = crate::archive::bed(&self.data, address) {
            self.fail(r);
            return;
        }
        if crate::endpoints::family_home(&self.data, address).is_some() {
            return;
        }
        if !crate::endpoints::seed(&self.data, address) {
            if let Err(why) = crate::endpoints::load(&self.data, address) {
                self.fail(crate::actions::Refusal::named(why.to_string()));
            }
        }
    }

    pub fn grey(&self) -> Option<&'static str> {
        if crate::audit::writes_locked(self.audit.report.as_ref()) {
            return Some(GREY_BROKEN_CHAIN);
        }
        let (Some(_), Some(_)) = (self.key(), self.account()) else {
            return Some(GREY_NO_KEY);
        };
        if !self.exit_state().behind.is_empty() {
            return Some(GREY_BEHIND_CHAIN);
        }
        if matches!(self.office(), crate::moves::Office::Retired(_)) {
            return Some(GREY_RETIRED);
        }
        self.pen_grey()
    }

    pub fn pen_grey(&self) -> Option<&'static str> {
        let current = self.account()?;
        match crate::pen::standing(self.pen_writer(), &self.data, &current, &self.machine) {
            _ if self.pen_unread.is_some() => Some(GREY_PEN_UNREAD),
            _ if self.pen_handed => Some(GREY_HANDED),
            _ if crate::pen::is_pending(&self.data, &current) => Some(GREY_PENDING),
            crate::pen::Mode::Writer => None,
            crate::pen::Mode::Reader if !self.pen_seen => Some(GREY_PEN_LOOKING),
            crate::pen::Mode::Reader => Some(GREY_OTHER_WINDOW),
            crate::pen::Mode::OtherMachine => Some(GREY_NO_PEN),
        }
    }

    pub fn grey_sentence(&self) -> Option<crate::lang::Key> {
        self.grey().map(|g| crate::lang::Key::of_said(g).unwrap_or(crate::lang::Key::CheckTokenOther))
    }


    pub fn wallet_read(&mut self) {
        self.wallet_run_after();
        self.wallet_read_async(None, false);
    }

    pub fn wallet_run_after(&mut self) {
        if self.wallet_run == crate::state::WalletRun::Ended {
            self.wallet_run = crate::state::WalletRun::Clearing;
        }
    }

    pub fn wallet_refresh(&mut self, ctx: Option<&dyn crate::work::Window>, pressed: bool) {
        self.wallet_run_after();
        self.gas_read_async(None, pressed);
        crate::deskcore::cases::read_chain_then(self, ctx, pressed, Some(|s: &mut Shell, ctx, pressed| s.wallet_read_async(ctx, pressed)));
    }

    pub fn wallet_read_async(&mut self, ctx: Option<&dyn crate::work::Window>, pressed: bool) {
        let (Some(me), Some(addr)) = (self.key().map(str::to_string), self.account()) else {
            self.wallet_rows.clear();
            self.wallet_pushed.clear();
            self.wallet_says = Some(crate::audit::NO_KEY);
            self.wallet_landed = false;
            return;
        };
        let first = if self.chain_id == 0 { crate::endpoints::listed(&self.data, &addr).first().map_or(0, |(c, _)| *c) } else { self.first_chain() };
        let (seats, items) = crate::deskcore::cases::seats_read(self);
        let data = self.data.clone();
        let still = crate::wallet::polled(&self.wallet_rows);
        let settled: Vec<crate::wallet::Row> = self.wallet_rows.iter().filter(|r| !still.contains(r)).cloned().collect();
        let read_against = self.read_at();
        let signing = self.wallet_reg.now.as_ref().map(|(k, _)| k.clone());
        if pressed {
            self.wallet_reg.tried.clear();
            self.wallet_reg.said.clear();
        }
        crate::desk_action::read(self, ctx, pressed, READ_WALLET, move || {
            for (seat, item) in seats.iter().zip(&items) {
                crate::money::learn(&data, &addr, item.chain_id, &seat.token);
            }
            let mut says = None;
            let mut off: Vec<(u64, String)> = Vec::new();
            let mut rows = Vec::new();
            let accounts = crate::wallet::accounts(&seats, &items, &me);
            let unsettled: Vec<(String, String, String)> = accounts
                .iter()
                .filter(|a| !settled.iter().any(|r| r.chain_id == a.item.chain_id && r.contract.eq_ignore_ascii_case(&a.at) && r.token.eq_ignore_ascii_case(&a.token) && r.holder.eq_ignore_ascii_case(&a.holder)))
                .map(|a| (a.at.clone(), a.holder.clone(), a.token.clone()))
                .collect();
            let line_of = |c: u64| crate::endpoints::read_line(&data, &addr, if c == 0 { first } else { c });
            let blank = crate::wallet::blank_marks(&crate::wallet::read(&data, &addr), signing.as_deref());
            let mut idle: Vec<u64> = blank.iter().filter_map(|k| crate::wallet::chain_of(k)).collect();
            idle.sort();
            idle.dedup();
            idle.retain(|c| crate::publish::waiting_of(&line_of(*c), &addr) == Ok(false));
            let mut fresh: Vec<String> = Vec::new();
            let mut on: Vec<u64> = accounts.iter().map(|a| a.item.chain_id).collect();
            on.sort();
            on.dedup();
            for c in &on {
                let these: Vec<(String, String, String)> = accounts.iter().filter(|a| a.item.chain_id == *c).filter(|a| unsettled.iter().any(|(at, h, t)| *at == a.at && *h == a.holder && *t == a.token)).map(|a| (a.at.clone(), a.holder.clone(), a.token.clone())).collect();
                crate::publish::accounts_ahead(&line_of(*c), &these);
            }
            let taken: Vec<(u64, String, u64)> = seats.iter().zip(&items).filter(|(x, _)| crate::stage::taken_on(x.accepted)).map(|(x, i)| (i.chain_id, x.case_id.to_ascii_lowercase(), x.seat)).collect();
            for crate::wallet::Account { item, at, token, holder, seats: list } in accounts {
                let wire = line_of(item.chain_id);
                let held: Vec<(String, u64)> = list.iter().filter(|(c, n, _)| taken.iter().any(|(on, x, k)| *on == item.chain_id && k == n && x.eq_ignore_ascii_case(c))).map(|(c, n, _)| (c.clone(), *n)).collect();
                let mine = |c: &str, n: u64| held.iter().any(|(x, k)| *k == n && x == c);
                let shown = list.iter().find(|(c, n, st)| mine(c, *n) && !galeed_venue::seat::is_final(st)).or(list.iter().find(|(c, n, _)| mine(c, *n))).or(list.first()).cloned().unwrap_or_default();
                if let Some(old) = settled.iter().find(|r| r.chain_id == item.chain_id && r.contract.eq_ignore_ascii_case(&at) && r.token.eq_ignore_ascii_case(&token) && r.holder.eq_ignore_ascii_case(&holder)) {
                    rows.push(crate::wallet::Row { seats: list.clone(), taken: held, ..old.clone() });
                    continue;
                }
                match crate::publish::account_of(&wire, &at, &holder, &token) {
                    Ok((payout, claimable)) => {
                        rows.push(crate::wallet::Row {
                            cover: None,
                            taken: held,
                            seat_covers: Vec::new(),
                            chain_id: item.chain_id,
                            contract: at.clone(),
                            item_key: if item.standard { item.code_hash.clone() } else { item.contract.clone() },
                            standard: item.standard,
                            token: token.clone(),
                            payout,
                            claimable: crate::money::Raw::of(&claimable),
                            case_id: shown.0,
                            seat: shown.1,
                            state_name: shown.2,
                            holder,
                            seats: list,
                            read_at: crate::deskcore::now(),
                        });
                        fresh.extend(rows.last().map(crate::wallet::key_of));
                    }
                    Err(why) => {
                        says = Some(why);
                        if !off.iter().any(|(c, _)| *c == item.chain_id) {
                            off.push((item.chain_id, why.to_string()));
                        }
                    }
                }
            }
            for c in &on {
                let these: Vec<usize> = rows.iter().enumerate().filter(|(_, r)| r.chain_id == *c && fresh.contains(&crate::wallet::key_of(r))).map(|(i, _)| i).collect();
                let asks: Vec<crate::publish::covered::RowAsk> = these.iter().map(|i| crate::publish::covered::RowAsk { contract: rows[*i].contract.clone(), holder: rows[*i].holder.clone(), payout: rows[*i].payout.clone(), taken: rows[*i].taken.clone() }).collect();
                for (i, cover) in these.into_iter().zip(crate::publish::covered::covers_on(&data, &addr, &line_of(*c), &asks)) {
                    (rows[i].cover, rows[i].seat_covers) = (cover.goes, cover.seats);
                }
            }
            let (mut splits, mut splits_unread) = (Vec::new(), Vec::new());
            for c in &on {
                let asks: Vec<(String, String)> = rows.iter().filter(|r| r.chain_id == *c && r.registered()).map(|r| (r.payout.clone(), r.token.clone())).collect();
                let (got, why) = crate::publish::settling::splits_on(&data, &addr, &line_of(*c), &asks);
                splits.extend(got);
                splits_unread.extend(why.map(|w| (*c, w)));
            }
            let gone = crate::wallet::blank_gone(&blank, &idle, &rows, &fresh);
            Box::new(move |s: &mut Shell| {
                if s.wallet_run == crate::state::WalletRun::Clearing {
                    s.wallet_sent.clear();
                    s.wallet_run = crate::state::WalletRun::Idle;
                }
                let mut pushed = Vec::new();
                let signing = s.wallet_reg.now.as_ref().map(|(k, _)| k.clone());
                s.wallet_prefs_change(&addr, |p| {
                    crate::wallet::settle_marks(p, &rows, &gone, signing.as_deref());
                    pushed = crate::wallet::note_read(p, &rows, crate::deskcore::now());
                });
                s.wallet_rows = rows;
                if splits_unread.is_empty() || !splits.is_empty() || s.wallet_splits.is_empty() {
                    s.wallet_splits = splits;
                }
                s.wallet_splits_unread = splits_unread;
                s.wallet_pushed = pushed;
                s.wallet_says = says;
                s.wallet_off = off;
                s.wallet_landed = true;
                s.wallet_chain_at = read_against;
                crate::desk_trace::mark(galeed::marks::Feature::J14);
                s.wallet_register_due();
            })
        });
    }

    pub fn gas_read_async(&mut self, ctx: Option<&dyn crate::work::Window>, pressed: bool) {
        let (Some(me), Some(addr)) = (self.key().map(str::to_string), self.account()) else {
            self.wallet_gas.clear();
            return;
        };
        let first = self.first_chain();
        let set = crate::endpoints::home_chains(&self.data, &addr).filter(|s| !s.is_empty()).unwrap_or_else(|| vec![first]);
        let data = self.data.clone();
        let read_against = self.read_at();
        if self.wallet_gas.is_empty() {
            self.wallet_gas = set.iter().map(|c| (*c, crate::own::chain_word(&data, &addr, *c), Err(String::new()))).collect();
        }
        let olds = self.old_keys();
        crate::desk_action::read(self, ctx, pressed, crate::desk_task::Read::WalletGas, move || {
            let own = set.iter().map(|c| (*c, (None, crate::endpoints::read_line(&data, &addr, *c))));
            let old = olds.iter().map(|(of, w)| (w.chain_id, (Some(of.clone()), w.clone())));
            let home = data.clone();
            let mut got = crate::endpoints::together(own.chain(old).collect(), move |_, (of, w): (Option<crate::moves::Former>, crate::publish::Wire)| match of {
                None => crate::publish::gas_of(&w, &me).map(|x| (x, None)).map_err(str::to_string),
                Some(of) => Ok((0, crate::moves::due_on(&home, &w, &of))),
            });
            let late = got.split_off(set.len());
            let gas: Vec<(u64, String, Result<u128, String>)> = got
                .into_iter()
                .map(|(c, g)| (c, crate::own::chain_word(&data, &addr, c), match g {
                    crate::endpoints::Got::Read((x, _)) => Ok(x),
                    other => Err(crate::endpoints::said_of(&other).unwrap_or_default()),
                }))
                .collect();
            let sweeps: Vec<crate::moves::Due> = late
                .into_iter()
                .zip(olds)
                .filter_map(|((chain, g), (of, _))| match g {
                    crate::endpoints::Got::Read((_, due)) => due,
                    other => Some(crate::moves::Due { of, chain, held: Err(crate::endpoints::said_of(&other).unwrap_or_default()) }),
                })
                .collect();
            Box::new(move |s: &mut Shell| {
                s.wallet_gas = gas;
                s.sweeps = sweeps;
                s.gas_at = read_against;
            })
        });
    }

    pub fn wallet_current(&mut self) {
        use crate::desk_task::Read;
        if self.locked() || self.key().is_none() {
            return;
        }
        let now = self.read_at();
        if !self.reading_now(Read::WalletGas) && (self.wallet_gas.is_empty() || self.gas_at.stale(&now)) {
            self.gas_read_async(None, false);
        }
        if self.cases_read && self.wallet_landed && !self.reading_now(READ_WALLET) && self.wallet_chain_at.stale(&now) {
            self.wallet_read_async(None, false);
        }
    }

    fn old_keys(&self) -> Vec<(crate::moves::Former, crate::publish::Wire)> {
        if self.vault.is_none() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for of in crate::moves::formers(&self.data) {
            let set = crate::endpoints::home_chains(&self.data, &of.household).filter(|s| !s.is_empty()).unwrap_or_else(|| vec![self.first_chain()]);
            out.extend(set.into_iter().map(|c| (of.clone(), self.old_line(&of, c))));
        }
        out
    }

    pub fn old_line(&self, of: &crate::moves::Former, chain: u64) -> crate::publish::Wire {
        let own = self.account().is_some_and(|a| crate::account::root_of(&self.data, &a).eq_ignore_ascii_case(&of.household));
        if own { self.line_on(chain) } else { crate::endpoints::read_line(&self.data, &of.household, chain) }
    }

    pub fn wallet_register_due(&mut self) {
        if self.worker.busy() || self.wallet_reg.now.is_some() || self.locked() {
            return;
        }
        let due = self.wallet_rows.iter().find(|r| crate::wallet::register_due(r, &self.wallet_prefs, &self.wallet_reg.tried, self.taken_up(r), true)).map(crate::wallet::key_of);
        if let Some(key) = due {
            let _ = self.wallet_register(None, &key, true);
        }
    }

    pub fn taken_up(&self, r: &crate::wallet::Row) -> bool {
        r.seats.iter().any(|(case, seat, _)| self.seats.iter().enumerate().any(|(i, x)| x.case_id.eq_ignore_ascii_case(case) && x.seat == *seat && x.accepted > 0 && !crate::deskcore::cases::kept_at(self, i)))
    }

    pub fn wallet_register(&mut self, ctx: Option<&dyn crate::work::Window>, key: &str, auto: bool) -> bool {
        let Some(r) = self.wallet_rows.iter().find(|r| crate::wallet::key_of(r) == key).cloned() else { return false };
        if !crate::wallet::register_due(&r, &self.wallet_prefs, if auto { &self.wallet_reg.tried } else { &[] }, self.taken_up(&r), auto) {
            return false;
        }
        let Some(payout) = r.cover.as_ref().filter(|c| c.covered()).map(|c| c.payout.clone()) else { return false };
        let me = self.account().unwrap_or_default();
        let say = |s: &mut Shell, why: String| {
            if auto {
                s.wallet_reg.tried.push(key.to_string());
                s.wallet_reg.said.retain(|(k, _)| k != key);
                s.wallet_reg.said.push((key.to_string(), why));
            } else {
                s.fail(crate::actions::Refusal::named(why));
            }
        };
        let wire = match crate::endpoints::press_line(&self.data, &me, r.chain_id, "") {
            Ok(w) => w,
            Err(why) => {
                say(self, why);
                return false;
            }
        };
        let what = crate::work::Signing::SetPayout { wire, contract: r.contract.clone(), payout, holder: r.holder.clone() };
        let a = crate::desk_action::Action::Sign { what, key: None, batched: false };
        if let Some(why) = crate::desk_action::held_back(self, &a) {
            say(self, why.name());
            return false;
        }
        if self.signer().is_none() {
            say(self, crate::actions::Refusal::ScreenLocked.name());
            return false;
        }
        self.wallet_prefs_change(&me, |p| {
            p.registering.retain(|m| m.key != key);
            p.registering.push(crate::wallet::Registering { key: key.to_string(), tx: String::new(), at: crate::deskcore::now() });
        });
        self.wallet_reg.now = Some((key.to_string(), auto));
        if auto {
            self.wallet_reg.tried.push(key.to_string());
        }
        let started = crate::desk_action::apply(self, ctx, a).started();
        if !started {
            self.wallet_reg.now = None;
            self.wallet_prefs_change(&me, |p| p.registering.retain(|m| m.key != key));
        }
        started
    }

    pub fn keep_settled(&mut self, face: galeed::json::Value) -> Key {
        let rows = crate::publish::settling::rows_of(&face);
        let said = if rows.iter().any(|(_, got)| got.is_none()) {
            Key::WalletSettledUnread
        } else if rows.iter().flat_map(|(_, got)| got).any(|(_, kept)| kept != "0") {
            Key::WalletSettledSome
        } else {
            Key::WalletSettled
        };
        let text = |k: &str| face.get(k).and_then(galeed::json::Value::as_str).unwrap_or_default().to_ascii_lowercase();
        self.wallet_settled = Some((format!("{}:{}", text(galeed_cli::names::K_INSTANCE), text(galeed_cli::names::K_TOKEN)), face));
        said
    }

    pub fn land_settled(&mut self, doc: &[u8]) -> Key {
        use galeed_cli::names as n;
        match galeed::json::read_open(doc).and_then(|d| d.get(crate::publish::settling::K_SETTLED).cloned()) {
            Some(f) if f.get(n::K_OK) == Some(&galeed::json::Value::Bool(true)) => self.keep_settled(f),
            Some(_) => Key::WalletSettleLater,
            None => Key::WalletWithdrawn,
        }
    }

    pub fn wallet_prefs_change(&mut self, me: &str, edit: impl FnOnce(&mut crate::wallet::Prefs)) {
        let (prefs, wrote) = crate::wallet::change(&self.data, me, edit);
        self.wallet_prefs = prefs;
        self.wallet_unwritten = wrote.err();
    }

    pub fn land_register(&mut self, step: &crate::publish::Step) -> bool {
        let Some((key, auto)) = self.wallet_reg.now.take() else { return false };
        let me = self.account().unwrap_or_default();
        if step.ok {
            self.wallet_prefs_change(&me, |p| {
                if let Some(m) = p.registering.iter_mut().find(|m| m.key == key) {
                    m.tx = step.says.clone();
                }
            });
            self.wallet_reg.said.retain(|(k, _)| *k != key);
            if !auto {
                self.toast.say(crate::lang::t(Key::WalletRegistered));
            }
        } else {
            self.wallet_prefs_change(&me, |p| p.registering.retain(|m| m.key != key));
            if auto {
                self.wallet_reg.said.retain(|(k, _)| *k != key);
                self.wallet_reg.said.push((key.clone(), step.says.clone()));
            } else {
                self.fail(crate::actions::Refusal::named(step.says.clone()));
            }
        }
        self.wallet_register_due();
        true
    }
}

#[cfg(test)]
mod wallet_read_tests {
    use super::*;

    #[test]
    fn the_wallet_rows_are_marked_against_the_chain_reading_they_started_from() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[9u8; 16], "judge");
        let mut s = Shell::new(d);
        s.seat = SEATS[0];
        s.seat_key = Some(me);
        s.chain_now = crate::chaintime::ChainNow::at(100);
        s.wallet_read_async(None, false);
        s.chain_now = crate::chaintime::ChainNow::at(200);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !s.wallet_landed && std::time::Instant::now() < until {
            s.settle_reads();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(s.wallet_landed, "the wallet read landed");
        assert_eq!(s.wallet_chain_at.now, crate::chaintime::ChainNow::at(100), "记读起点那份,不记落地时那份");
        assert!(s.wallet_chain_at.stale(&s.read_at()), "下次进页即重读");
    }

    fn landed(s: &mut Shell) {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !s.wallet_landed && std::time::Instant::now() < until {
            s.settle_reads();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(s.wallet_landed, "the wallet read landed");
    }

    #[test]
    fn the_withdraw_all_record_stays_through_its_run_and_goes_with_the_first_read_asked_after_it() {
        use crate::state::WalletRun;
        let (_turn, d, me) = crate::desk_port::bench::vault(&[10u8; 16], "judge");
        let mut s = Shell::new(d);
        s.seat = SEATS[0];
        s.seat_key = Some(me);
        s.wallet_sent = vec!["sent".to_string()];
        s.wallet_run = WalletRun::Running;
        s.wallet_read();
        landed(&mut s);
        assert_eq!(s.wallet_sent, vec!["sent".to_string()], "a read asked while the run goes on keeps the record");
        s.wallet_run = WalletRun::Ended;
        s.wallet_landed = false;
        s.wallet_read_async(None, false);
        landed(&mut s);
        assert_eq!((s.wallet_sent.len(), s.wallet_run), (1, WalletRun::Ended), "a read asked before the run ended keeps it");
        s.wallet_landed = false;
        s.wallet_read();
        assert_eq!(s.wallet_run, WalletRun::Clearing);
        landed(&mut s);
        assert_eq!((s.wallet_sent.is_empty(), s.wallet_run), (true, WalletRun::Idle), "the first read asked after the run clears it as it lands");
        s.wallet_sent = vec!["sent".to_string()];
        s.wallet_run = WalletRun::Ended;
        s.forget_duty();
        assert_eq!((s.wallet_sent.is_empty(), s.wallet_run), (true, WalletRun::Idle), "a seat or identity switch clears it");
    }

    #[test]
    fn a_withdrawal_that_fails_inside_withdraw_all_is_listed_with_the_results() {
        use crate::state::WalletRun;
        let (_turn, d, me) = crate::desk_port::bench::vault(&[11u8; 16], "judge");
        let mut s = Shell::new(d);
        s.seat = SEATS[0];
        s.seat_key = Some(me);
        s.wallet_run = WalletRun::Running;
        s.signed(crate::work::SignedKind::Withdraw, crate::publish::Step { ok: true, says: "0xaaaa".into(), entry_id: String::new() }, Vec::new(), Vec::new(), String::new());
        s.signed(crate::work::SignedKind::Withdraw, crate::publish::Step { ok: false, says: galeed_cli::names::R_NO_KEY.into(), entry_id: String::new() }, Vec::new(), Vec::new(), String::new());
        assert_eq!(s.wallet_sent.len(), 2, "victim: one who withdraws all reads a result list without the withdrawal that failed: {:?}", s.wallet_sent);
        assert!(s.wallet_sent[1].starts_with(crate::lang::t(crate::lang::Key::WalletFailed)), "{:?}", s.wallet_sent);
        s.wallet_run = WalletRun::Idle;
        s.signed(crate::work::SignedKind::Withdraw, crate::publish::Step { ok: false, says: galeed_cli::names::R_NO_KEY.into(), entry_id: String::new() }, Vec::new(), Vec::new(), String::new());
        assert_eq!(s.wallet_sent.len(), 2, "a single withdrawal outside the run keeps no result list");
    }

    #[test]
    fn a_wallet_setting_written_by_the_command_line_while_the_window_is_open_survives_the_window_writes() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[11u8; 16], "judge");
        let mut s = Shell::new(d);
        s.seat = SEATS[0];
        s.seat_key = Some(me);
        let addr = s.account().unwrap();
        use crate::wallet::Set;
        s.wallet_prefs = crate::wallet::read(&s.data, &addr);
        let cli = |s: &Shell, set: Set| crate::wallet::change(&s.data, &addr, |p| set.apply(p)).1.unwrap();
        let disk = |s: &Shell| {
            let p = crate::wallet::read(&s.data, &addr);
            (p.remind_secs, p.auto_register)
        };
        cli(&s, Set::RemindSecs(3 * 86_400));
        crate::deskcore::wallet::set_auto_register(&mut s, false).unwrap();
        assert_eq!(disk(&s), (3 * 86_400, false), "victim: a judge whose reminder, set on the command line, the window's switch set back");
        cli(&s, Set::AutoRegister(true));
        crate::deskcore::wallet::save_remind(&mut s, 5 * 86_400);
        assert_eq!(disk(&s), (5 * 86_400, true), "victim: a judge whose switch, set on the command line, the window's reminder set back");
        cli(&s, Set::AutoRegister(false));
        s.wallet_prefs_change(&addr, |p| p.registering.retain(|_| true));
        assert_eq!(disk(&s), (5 * 86_400, false), "victim: a judge whose switch, set on the command line, a register record from the window set back");
        cli(&s, Set::RemindSecs(7 * 86_400));
        s.wallet_read();
        landed(&mut s);
        assert_eq!(disk(&s), (7 * 86_400, false), "victim: a judge whose reminder, set on the command line, a landing wallet read set back");
        assert_eq!((s.wallet_prefs.remind_secs, s.wallet_prefs.auto_register), (7 * 86_400, false), "the window shows what is on disk after it writes");
    }
}
