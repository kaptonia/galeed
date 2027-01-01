use super::*;

impl Shell {
    pub(super) fn forget_duty(&mut self) {
        crate::deskcore::cases::clear_chain(self);
        self.chain_says = None;
        self.net_failed.clear();
        self.chain_now = crate::chaintime::ChainNow::default();
        self.wallet_rows.clear();
        self.wallet_gas.clear();
        self.wallet_pushed.clear();
        self.wallet_splits.clear();
        self.wallet_splits_unread.clear();
        self.wallet_off.clear();
        self.wallet_sent.clear();
        self.wallet_run = crate::state::WalletRun::Idle;
        self.wallet_says = None;
        self.audit.drop_read();
        (self.audit.says, self.audit.last) = (None, 0);
        self.duty_extra = crate::duty::Extra::default();
        self.bg.cases_wanted.clear();
        self.bg.cases_through.clear();
        self.bg.last_watch = None;
        self.notified = None;
        self.notify_status.clear();
        self.send_failed.clear();
        self.duty = crate::duty::rows(self, None, crate::deskcore::now());
    }


    pub fn background_tick(&mut self, now: u64, wake: Option<crate::work::Handle>) -> Vec<crate::background::Chore> {
        if self.locked() {
            self.bg.hold_all();
            crate::desk_trace::mark(galeed::marks::Feature::H2);
            return Vec::new();
        }
        crate::casepost::wake_with(wake.clone());
        crate::guildaudit::land(self, wake.clone());
        let mut ran = Vec::new();
        for c in crate::background::Chore::ALL {
            if self.chore(c, now, wake.clone(), false) {
                ran.push(c);
            }
        }
        self.watch_cases(now, &wake);
        self.follow_cases(now, crate::work::of(&wake));
        self.tell_pushed(&wake);
        crate::deskcore::accept::accept_waiting(self, crate::work::of(&wake));
        ran
    }

    pub fn next_chore_at(&self, now: u64) -> Option<u64> {
        if self.locked() || self.account().is_none() {
            return None;
        }
        let after = |last: u64| last.saturating_add(crate::background::CASES_EVERY).max(now);
        let wanted = (!self.bg.cases_wanted.is_empty()).then(|| after(self.bg.last_cases));
        let watched = (self.seat != SEATS[2]).then(|| self.bg.last_watch.map_or(now, after));
        crate::background::Chore::ALL.into_iter().filter_map(|c| self.chore_at(c, now)).chain(wanted).chain(watched).min()
    }

    fn chore_at(&self, c: crate::background::Chore, now: u64) -> Option<u64> {
        use crate::background::Chore;
        let after = |last: u64, every: u64| if last == 0 { now } else { last.saturating_add(every) };
        match c {
            Chore::Audit => (!self.audit.running() && !self.not_set_up()).then(|| after(self.audit.last, crate::audit::EVERY)),
            Chore::Remind => Some(after(self.bg.last_remind, crate::background::REMIND_EVERY)),
            Chore::Duty => Some(after(self.duty_extra.last, crate::duty::REFRESH_EVERY)),
            Chore::Post => Some(after(self.bg.last_post, crate::background::POST_EVERY)),
            Chore::Draw => {
                let (_, chains) = self.bg.draw_chains.as_ref().filter(|_| self.seat == SEATS[1])?;
                let first = self.first_chain();
                chains.iter().map(|c| after(self.bg.last_draws.iter().find(|(x, _)| x == c).map_or(0, |(_, at)| *at), self.draw_every(*c, first))).min()
            }
        }
    }

    fn tell_pushed(&mut self, wake: &Option<crate::work::Handle>) {
        let pushed = crate::casepost::pushed();
        if pushed == self.bg.pushed || self.reading_now(crate::casepost::READ) {
            return;
        }
        self.bg.pushed = pushed;
        if !self.face().interrupts() {
            return;
        }
        let (data, program) = (self.data.clone(), self.notify_program.clone());
        crate::desk_action::read(self, crate::work::of(wake), false, crate::casepost::READ, move || {
            let delivered = crate::casepost::notify_all(&data, crate::deskcore::now(), &program);
            Box::new(move |s: &mut Shell| {
                s.bg.sent += delivered;
                s.post_gen = crate::casepost::generation();
            })
        });
    }

    pub(super) fn chore(&mut self, c: crate::background::Chore, now: u64, wake: Option<crate::work::Handle>, forced: bool) -> bool {
        use crate::background::Chore;
        match c {
            Chore::Audit => {
                let before = self.audit.last;
                if forced {
                    self.audit.last = 0;
                }
                crate::desk_action::apply(self, crate::work::of(&wake), crate::desk_action::Action::AuditTick);
                forced || self.audit.last != before
            }
            Chore::Remind => {
                if !forced && now.saturating_sub(self.bg.last_remind) < crate::background::REMIND_EVERY && self.bg.last_remind != 0 {
                    return false;
                }
                self.bg.last_remind = now;
                self.remind(now);
                true
            }
            Chore::Duty => {
                if forced || self.lock_probed.is_none() {
                    self.keep_pen();
                }
                self.duty_refresh(now, wake, forced);
                true
            }
            Chore::Post => {
                if forced && !crate::casepost::catches_up() {
                    return false;
                }
                if !forced && self.bg.last_post != 0 && now.saturating_sub(self.bg.last_post) < crate::background::POST_EVERY {
                    return false;
                }
                self.bg.last_post = now;
                let kept = crate::casepost::kept(&self.data).filter(|p| p.set_up);
                let on = kept.as_ref().is_some_and(|p| p.on);
                if !on && !kept.is_some_and(|p| p.unsent) {
                    return false;
                }
                if !on {
                    let data = self.data.clone();
                    crate::desk_action::read(self, crate::work::of(&wake), false, crate::casepost::READ, move || {
                        crate::casepost::announce_unsent(&data, crate::deskcore::now());
                        Box::new(|_: &mut Shell| ())
                    });
                    return true;
                }
                crate::casepost::set_live(true);
                let (data, program, say) = (self.data.clone(), self.notify_program.clone(), self.face().interrupts());
                crate::desk_action::read(self, crate::work::of(&wake), false, crate::casepost::READ, move || {
                    let at = crate::deskcore::now();
                    crate::casepost::announce_unsent(&data, at);
                    let got = crate::casepost::round(&data, at);
                    let delivered = if say && got.is_ok() { crate::casepost::notify_all(&data, at, &program) } else { 0 };
                    Box::new(move |s: &mut Shell| s.post_landed(got, delivered))
                });
                true
            }
            Chore::Draw => {
                if self.seat != SEATS[1] {
                    return false;
                }
                let Some(acct) = self.account() else { return false };
                let first = self.first_chain();
                if forced || self.bg.draw_chains.as_ref().is_none_or(|(at, _)| now.saturating_sub(*at) >= crate::background::DRAW_EVERY) {
                    let rows = crate::panel::engagements(&self.data, &acct).unwrap_or_default();
                    self.bg.draw_chains = Some((now, crate::panel::engaged_chains(&rows, crate::panel::first_of(&self.data, &acct, first))));
                }
                let chains = self.bg.draw_chains.as_ref().map(|(_, c)| c.clone()).unwrap_or_default();
                let due = if forced { chains } else { crate::background::draws_due(&chains, &self.bg.last_draws, now, |c| self.draw_every(c, first)) };
                if due.is_empty() {
                    return false;
                }
                for c in &due {
                    self.bg.last_draws.retain(|(x, _)| x != c);
                    self.bg.last_draws.push((*c, now));
                }
                self.bg.last_draw = now;
                self.draw_tick_on(wake, due)
            }
        }
    }

    pub fn draw_every(&self, chain: u64, first: u64) -> u64 {
        crate::background::draw_every(chain, self.interval_on(chain), first, self.bg.draws_waiting.contains(&chain))
    }

    pub fn case_keys(&self) -> Vec<String> {
        if self.seat == SEATS[0] {
            let (Some(key), Some(addr)) = (self.key(), self.account()) else { return Vec::new() };
            return crate::ledger::seat_lineage(&self.data, &addr, key).unwrap_or_default();
        }
        let mut out: Vec<String> = Vec::new();
        for j in self.roster.draft.iter().flat_map(|d| &d.judges) {
            let listed = crate::roster::written_address(&j.addr);
            let read = self.quality.profiles.iter().find(|p| p.listed.eq_ignore_ascii_case(&listed)).map(crate::quality::Profile::keys).unwrap_or_default();
            for k in read.into_iter().chain([listed]) {
                if !out.iter().any(|x| x.eq_ignore_ascii_case(&k)) {
                    out.push(k);
                }
            }
        }
        out
    }

    fn watch_cases(&mut self, now: u64, wake: &Option<crate::work::Handle>) {
        if self.seat == SEATS[2] || self.bg.last_watch.is_some_and(|at| now.saturating_sub(at) < crate::background::CASES_EVERY) || self.reading_now(crate::desk_task::Read::NewCases) {
            return;
        }
        self.bg.last_watch = Some(now);
        let Some(acct) = self.account() else { return };
        let first = self.first_chain();
        let mut chains = crate::endpoints::home_chains(&self.data, &acct).unwrap_or_default();
        if self.seat == SEATS[1] {
            let rows = crate::panel::engagements(&self.data, &acct).unwrap_or_default();
            let drawn = crate::panel::engaged_chains(&rows, crate::panel::first_of(&self.data, &acct, first));
            chains.retain(|c| !drawn.contains(c));
        } else if !self.cases_read || self.chain_says.as_deref().is_some_and(crate::deskcore::cases::is_state) {
            return;
        }
        let keys = self.case_keys();
        if chains.is_empty() || keys.is_empty() {
            return;
        }
        self.load_wire();
        let lines: Vec<(u64, crate::publish::Wire)> = chains.iter().map(|c| (*c, self.line_on(*c))).collect();
        let (seat, through) = (self.seat, self.bg.cases_through.clone());
        crate::desk_action::read(self, crate::work::of(wake), false, crate::desk_task::Read::NewCases, move || {
            let got = crate::endpoints::together(lines, move |chain, wire: crate::publish::Wire| crate::panel::seated_since(&wire, chain, &keys, through.iter().find(|(c, _)| *c == chain).map(|(_, b)| *b)));
            Box::new(move |s: &mut Shell| {
                if s.seat != seat || s.account().as_deref() != Some(acct.as_str()) {
                    return;
                }
                for (c, g) in got {
                    if let crate::endpoints::Got::Read((tip, seated)) = g {
                        s.bg.cases_through.retain(|(x, _)| *x != c);
                        s.bg.cases_through.push((c, tip));
                        s.cases_told(c, seated);
                    }
                }
            })
        });
    }

    fn case_shown(&self, w: &crate::background::Wanted) -> bool {
        let same = |it: &crate::watch::Item, x: &crate::watch::Seat| it.chain_id == w.chain && x.seat == w.at.seat && x.case_id.eq_ignore_ascii_case(&w.at.case_id) && x.venue_at(it).eq_ignore_ascii_case(&w.at.address);
        if self.seat == SEATS[0] {
            return self.seat_items.iter().zip(&self.seats).any(|(it, x)| same(it, x));
        }
        self.quality.profiles.iter().flat_map(|p| &p.seats).any(|(it, x)| same(it, x))
    }

    pub(crate) fn cases_told(&mut self, chain: u64, seated: Vec<galeed_venue::read::SeatedAt>) {
        for at in seated {
            let w = crate::background::Wanted { chain, at, missed: 0 };
            if !self.case_shown(&w) && !self.bg.cases_wanted.iter().any(|x| (x.chain, &x.at) == (w.chain, &w.at)) {
                self.bg.cases_wanted.push(w);
            }
        }
    }

    pub(crate) fn cases_seen(&mut self) {
        let mut left = std::mem::take(&mut self.bg.cases_wanted);
        left.retain(|w| !self.case_shown(w));
        for w in &mut left {
            w.missed += 1;
        }
        let whole = |w: &crate::background::Wanted| {
            if self.seat == SEATS[0] {
                return self.chain_says.is_none() && self.chains_unread.is_empty() && self.cases_unqueried == 0;
            }
            self.quality.profiles.iter().any(|p| p.whole() && p.keys().iter().any(|k| k.eq_ignore_ascii_case(&w.at.judge)))
        };
        left.retain(|w| w.missed < if whole(w) { 2 } else { crate::background::WANTED_TRIES });
        self.bg.cases_wanted = left;
    }

    pub fn follow_cases(&mut self, now: u64, ctx: Option<&dyn crate::work::Window>) {
        if self.bg.cases_wanted.is_empty() || now.saturating_sub(self.bg.last_cases) < crate::background::CASES_EVERY {
            return;
        }
        let (Some(me), Some(acct)) = (self.key().map(str::to_string), self.account()) else { return };
        if self.seat == SEATS[0] && !self.reading_now(crate::deskcore::cases::READ_CHAIN) {
            self.bg.last_cases = now;
            crate::deskcore::cases::read_chain_then(self, ctx, false, Some(after_judge_chain));
        }
        if let Some(draft) = self.roster.draft.clone().filter(|_| self.seat == SEATS[1] && !self.reading_now(crate::duty::READ_PROFILES)) {
            self.read_members(now, ctx, me, &acct, &draft);
        }
    }

    fn read_members(&mut self, now: u64, ctx: Option<&dyn crate::work::Window>, guild: String, acct: &str, draft: &crate::roster::Draft) {
        self.bg.last_cases = now;
        let (data, acct) = (self.data.clone(), acct.to_string());
        let wire = self.reader_line().with_kits(crate::guildaudit::kits(&data, &acct));
        let pointer = crate::quality::pool_pointer(&data, &acct, wire.chain_id);
        let who: Vec<String> = draft.judges.iter().map(|j| j.addr.clone()).collect();
        crate::desk_action::read(self, ctx, false, crate::duty::READ_PROFILES, move || {
            let chains = crate::panel::guild_chains(&data, &acct, wire.chain_id);
            let profiles = pointer.map(|p| crate::quality::profiles_on(&wire, &p, &who, &chains, &crate::quality::other_lines(&data, &acct, wire.chain_id))).map(|p| crate::quality::counted(&data, &acct, p));
            Box::new(move |s: &mut Shell| {
                if s.key() == Some(guild.as_str()) {
                    match profiles {
                        Ok(p) => {
                            s.quality.profiles = crate::quality::landed(&s.quality.profiles, p);
                            s.cases_seen();
                        }
                        Err(why) => s.duty_extra.says.push(crate::duty::join(&[crate::duty::READ_PROFILES.as_str(), &why])),
                    }
                    s.duty_landed();
                }
            })
        });
    }

    pub fn draws_shown(&mut self, guild: &str) -> Result<crate::panel::Draws, String> {
        if let Some(d) = &self.draws {
            return Ok(d.clone());
        }
        let d = crate::panel::Draws::read(&self.data, guild)?;
        self.draws = Some(d.clone());
        Ok(d)
    }

    pub fn keep_drawer(&mut self, guild: &str, typed: &str) -> Result<(), String> {
        crate::desk_action::set_drawer_here(self, guild.to_string(), typed.to_string())?;
        let said = self.draws.as_ref().and_then(|d| d.said.clone());
        self.draws = Some(crate::panel::Draws { said, ..crate::panel::Draws::read(&self.data, guild)? });
        Ok(())
    }

    pub fn draw_tick(&mut self, wake: Option<crate::work::Handle>) -> bool {
        let Some(acct) = self.account() else { return false };
        let rows = crate::panel::engagements(&self.data, &acct).unwrap_or_default();
        let chains = crate::panel::engaged_chains(&rows, crate::panel::first_of(&self.data, &acct, self.first_chain()));
        self.draw_tick_on(wake, chains)
    }

    pub fn draw_tick_on(&mut self, wake: Option<crate::work::Handle>, chains: Vec<u64>) -> bool {
        let Some(acct) = self.account() else { return false };
        if self.seat != SEATS[1] || crate::panel::engagements(&self.data, &acct).map_or(true, |r| r.is_empty()) || chains.is_empty() {
            return false;
        }
        self.load_wire();
        let lines: Vec<(u64, crate::publish::Wire)> = chains.iter().map(|c| (*c, self.line_on(*c))).collect();
        let first = crate::panel::first_of(&self.data, &acct, self.first_chain());
        let data = self.data.clone();
        let (known, members, now) = (self.bg.draw_known.clone(), self.case_keys(), self.bg.last_draw);
        crate::desk_action::read(self, crate::work::of(&wake), false, crate::desk_task::Read::GuildDraw, move || {
            let (d, a) = (data.clone(), acct.clone());
            let got = crate::endpoints::together(lines, move |chain, wire: crate::publish::Wire| {
                let watch = crate::panel::Watch { known: known.iter().find(|(c, _)| *c == chain).map(|(_, k)| k.clone()), members: members.clone(), now };
                crate::panel::draw_beat(&d, &a, &crate::publish::Line::Wire(&wire), chain, None, None, &watch)
            });
            Box::new(move |s: &mut Shell| {
                if s.seat != SEATS[1] || s.account().as_deref() != Some(acct.as_str()) {
                    return;
                }
                let mut rows = Vec::new();
                let mut shown: Option<Result<crate::panel::Draws, String>> = None;
                s.bg.draws_waiting.retain(|c| got.iter().all(|(x, _)| x != c));
                for (c, g) in got {
                    let landed = match g {
                        crate::endpoints::Got::Read(beat) => {
                            if crate::panel::draw_waits(&beat.rows) {
                                s.bg.draws_waiting.push(c);
                            }
                            rows.extend(beat.rows);
                            s.bg.draw_known.retain(|(x, _)| *x != c);
                            s.bg.draw_known.extend(beat.known.map(|k| (c, k)));
                            s.cases_told(c, beat.seated);
                            Ok(beat.draws)
                        }
                        other => Err(crate::endpoints::said_of(&other).unwrap_or_default()),
                    };
                    if c == first || shown.is_none() {
                        shown = Some(landed);
                    }
                }
                s.panel.draw_rows = rows;
                if let Some(got) = shown {
                    s.draws = Some(crate::panel::draws_landed(&data, &acct, s.draws.take(), got));
                }
            })
        });
        true
    }

    pub fn read_office(&mut self, ctx: Option<&dyn crate::work::Window>) {
        use crate::moves::Office;
        let Some(key) = self.key().map(str::to_string) else { return };
        let wire = self.line_first();
        crate::desk_action::read(self, ctx, false, crate::desk_task::Read::MovedOn, move || {
            let got = crate::moves::office_on(&wire, &key);
            Box::new(move |s: &mut Shell| match got {
                Some(Office::Awaits(to)) => s.awaits = Some((key, to)),
                Some(Office::Holds) => s.awaits = None,
                Some(Office::Retired(to)) => {
                    s.awaits = None;
                    if crate::moves::successor(&s.data, &key).is_none() {
                        let household = crate::account::root_of(&s.data, &key);
                        let _ = crate::moves::settle_landed(&s.data, &household, &key, &to);
                        s.toast.say(crate::lang::fill1(crate::lang::Key::MovedElsewhere, &crate::deskcore::rail::short(&to)));
                        s.refresh();
                    }
                }
                None => {}
            })
        });
    }

    pub fn duty_refresh(&mut self, now: u64, wake: Option<crate::work::Handle>, forced: bool) -> bool {
        if !forced && self.duty_extra.last != 0 && now.saturating_sub(self.duty_extra.last) < crate::duty::REFRESH_EVERY {
            return false;
        }
        self.duty_extra.last = now;
        self.duty_extra.says.clear();
        let (Some(me), Some(acct)) = (self.key().map(str::to_string), self.account()) else { return false };
        self.load_wire();
        let ctx = crate::work::of(&wake);
        let data = self.data.clone();
        self.read_office(ctx);
        if self.seat == SEATS[0] {
            self.read_ledger();
            self.read_studio();
            self.bg.last_cases = now;
            crate::deskcore::cases::read_chain_then(self, ctx, false, Some(after_judge_chain));
        } else if self.seat == SEATS[1] {
            self.duty_chain_time(ctx);
            self.sync_guild();
            if let Some(draft) = self.roster.draft.clone() {
                crate::deskcore::tenure::read_watch(self, &me, &draft, false);
                let wire = self.reader_line().with_kits(crate::guildaudit::kits(&data, &acct));
                let who: Vec<String> = draft.judges.iter().map(|j| j.addr.clone()).collect();
                let guild = me.clone();
                if crate::guildaudit::auto(&data, &acct) {
                    let finals: Vec<String> = who.iter().map(|a| self.quality.profiles.iter().find(|p| p.listed.eq_ignore_ascii_case(&crate::roster::written_address(a))).map(|p| p.final_addr()).unwrap_or_else(|| crate::roster::written_address(a))).collect();
                    crate::guildaudit::ask(&wire, &finals, wake.clone());
                }
                self.read_members(now, ctx, guild, &acct, &draft);
            }
        } else if self.seat == SEATS[2] {
            self.duty_chain_time(ctx);
            let signed = crate::reports::signed(&data, &acct).unwrap_or_default();
            let who = crate::moves::record_of(&data, &crate::account::root_of(&data, &acct));
            crate::desk_action::read(self, ctx, false, crate::duty::READ_UNCOMMITTED, move || {
                let notes = crate::inbox::all_notes(&data, &acct).unwrap_or_default();
                let mut committed: Vec<String> = Vec::new();
                let mut landed: Vec<(String, u64)> = Vec::new();
                let mut said: Vec<String> = Vec::new();
                let mut by_chain: Vec<(u64, Vec<(crate::publish::CommittedAsk, crate::verdict::Submitters)>)> = Vec::new();
                for (note, _, _) in &signed {
                    let Some(n) = notes.iter().find(|n| n.hash.eq_ignore_ascii_case(note)) else { continue };
                    let chain = match n.case.get(galeed_cli::names::B_CHAIN_ID) {
                        Some(galeed::json::Value::Int(x)) => *x,
                        _ => 0,
                    };
                    let text = |k: &str| n.case.get(k).and_then(galeed::json::Value::as_str).unwrap_or_default().to_string();
                    let ask = crate::publish::CommittedAsk { contract: text(galeed_cli::names::B_CONTRACT), case_id: text(galeed_cli::names::B_ID), from_block: 0, page_blocks: None };
                    let set = crate::verdict::Submitters { verifiers: who.clone(), ..crate::verdict::Submitters::default() };
                    match by_chain.iter_mut().find(|(c, _)| *c == chain) {
                        Some((_, asks)) => asks.push((ask, set)),
                        None => by_chain.push((chain, vec![(ask, set)])),
                    }
                }
                for (chain, asks) in &by_chain {
                    crate::publish::submissions_ahead(&crate::endpoints::read_line(&data, &acct, *chain), asks);
                }
                for (note, pack, _) in &signed {
                    let Some(n) = notes.iter().find(|n| n.hash.eq_ignore_ascii_case(note)) else { continue };
                    let int = |k: &str| match n.case.get(k) {
                        Some(galeed::json::Value::Int(x)) => *x,
                        _ => 0,
                    };
                    let text = |k: &str| n.case.get(k).and_then(galeed::json::Value::as_str).unwrap_or_default().to_string();
                    let wire = crate::endpoints::read_line(&data, &acct, int(galeed_cli::names::B_CHAIN_ID));
                    let ask = crate::publish::CommittedAsk { contract: text(galeed_cli::names::B_CONTRACT), case_id: text(galeed_cli::names::B_ID), from_block: 0, page_blocks: None };
                    let set = crate::verdict::Submitters { verifiers: who.clone(), ..crate::verdict::Submitters::default() };
                    match crate::publish::submissions(&wire, &ask, &set) {
                        Ok(r) => {
                            if let Some(c) = r.rows.iter().find(|c| c.manifest.eq_ignore_ascii_case(pack)) {
                                committed.push(note.clone());
                                landed.push((note.clone(), c.block));
                            }
                        }
                        Err(why) => said.push(crate::duty::join(&[crate::duty::READ_UNCOMMITTED.as_str(), &why.says()])),
                    }
                }
                Box::new(move |s: &mut Shell| {
                    s.duty_extra.committed = Some(committed);
                    s.duty_extra.committed_at = landed;
                    s.duty_extra.says.extend(said);
                    s.duty_landed();
                })
            });
        }
        self.duty_subscriptions(ctx);
        crate::desk_trace::mark(galeed::marks::Feature::P2);
        true
    }

    pub(super) fn duty_subscriptions(&mut self, ctx: Option<&dyn crate::work::Window>) {
        let Some(acct) = self.account() else { return };
        let (data, now) = (self.data.clone(), crate::deskcore::now());
        if self.seat == SEATS[2] {
            crate::desk_action::read(self, ctx, false, crate::duty::READ_SERVED, move || {
                let got = crate::served::wire_of(&data, &acct).and_then(|w| {
                    let line = crate::publish::Line::Wire(&w);
                    crate::served::refresh(&data, &acct, &line, w.chain_id, &w.registry, now)?;
                    crate::inbox::check_tracks_over(&data, &acct, &w, now)
                });
                Box::new(move |s: &mut Shell| {
                    if let Err(why) = got {
                        s.duty_extra.says.push(crate::duty::join(&[crate::duty::READ_SERVED.as_str(), &why]));
                    }
                    s.duty_landed();
                })
            });
        } else {
            let (mine, wire) = (crate::deskcore::subscriptions::mine(self), self.line_first());
            if crate::panel::subs(&data, &acct).map_or(true, |r| r.iter().all(|x| x.released.is_some())) {
                return;
            }
            let lines = crate::panel::home_lines(&data, &acct, &wire);
            crate::desk_action::read(self, ctx, false, crate::duty::READ_SUBS, move || {
                let got = crate::panel::refresh_home(&data, &acct, &mine, &wire, lines, now);
                Box::new(move |s: &mut Shell| {
                    if let Err(why) = got {
                        s.duty_extra.says.push(crate::duty::join(&[crate::duty::READ_SUBS.as_str(), &why]));
                    }
                    s.duty_landed();
                })
            });
        }
    }

    pub fn sync_pages(&mut self, ctx: Option<&dyn crate::work::Window>, now: u64) {
        self.synced = self.synced.wrapping_add(1);
        self.follow_papers();
        self.duty_refresh(now, ctx.map(|c| c.handle()), true);
        if self.seat == SEATS[1] && matches!(self.page, crate::state::Page::Stats | crate::state::Page::Cases) && !self.reading_now(crate::desk_task::Read::GuildFigures) {
            crate::gstats::read_guild(self, ctx, true);
        }
    }

    pub(crate) fn duty_chain_time(&mut self, ctx: Option<&dyn crate::work::Window>) {
        let Some(me) = self.account() else { return };
        let listed: Vec<u64> = crate::endpoints::listed(&self.data, &me).into_iter().map(|(c, _)| c).collect();
        if listed.is_empty() {
            self.duty_extra.says.push(crate::endpoints::NO_SECTION.to_string());
            return;
        }
        let set = crate::endpoints::home_chains(&self.data, &me).filter(|s| !s.is_empty()).unwrap_or_else(|| listed[..1].to_vec());
        let lines: Vec<(u64, crate::publish::Wire)> = set.iter().map(|c| (*c, crate::endpoints::read_line(&self.data, &me, *c))).collect();
        let many = lines.len() > 1;
        let unspanned: Vec<u64> = set.iter().copied().filter(|c| self.offer_floor(*c).is_none()).collect();
        crate::desk_action::read(self, ctx, false, crate::duty::READ_CHAIN_TIME, move || {
            let got = crate::endpoints::together(lines, move |_, wire: crate::publish::Wire| {
                let (net, eps) = crate::publish::net_with_wire(&wire).map_err(|_| crate::publish::CHAIN_UNREAD.to_string())?;
                let (_, head) = galeed_chain::chaintime::head(&net.wire, &eps, wire.chain_id);
                let span = head.as_ref().filter(|_| unspanned.contains(&wire.chain_id)).and_then(|h| galeed_chain::chaintime::span_after(&net.wire, &eps, wire.chain_id, h, crate::state::OFFER_BLOCKS));
                head.filter(|h| h.seconds > 0).map(|h| (span, crate::chaintime::ChainNow::at(h.seconds), galeed_chain::chaintime::interval_after(&net.wire, &eps, wire.chain_id, &h, galeed_cli::chain::slot_secs(wire.chain_id)))).ok_or_else(|| crate::publish::CHAIN_UNREAD.to_string())
            });
            Box::new(move |s: &mut Shell| {
                let mut any = false;
                for (c, g) in got {
                    match g {
                        crate::endpoints::Got::Read((span, t, interval)) => {
                            s.keep_time(c, t, Some(interval));
                            s.offer_spans.extend(span.map(|x| (c, x)));
                            any = true;
                        }
                        other => {
                            let why = crate::endpoints::said_of(&other).unwrap_or_default();
                            let named = if many { crate::lang::with_detail(&why, &c.to_string()) } else { why };
                            s.duty_extra.says.push(crate::duty::join(&[crate::duty::READ_CHAIN_TIME.as_str(), &named]));
                        }
                    }
                }
                if any {
                    s.duty_landed();
                }
            })
        });
    }

    pub fn post_landed(&mut self, got: Result<galeed_casepost::post::Pulled, galeed_casepost::host::Said>, delivered: usize) {
        self.post_said = got.err().map(|s| crate::casepost::said_text(&s));
        self.bg.sent += delivered;
        self.post_gen = crate::casepost::generation();
    }

    pub fn duty_landed(&mut self) {
        if !self.locked() {
            self.remind(self.duty_extra.last);
        }
    }

    pub fn remind(&mut self, now: u64) -> usize {
        let Some(addr) = self.account() else { return 0 };
        let chain = self.chain_now.known().then(|| self.chain_now.secs());
        let rows = crate::duty::rows(self, chain, now);
        let times: Vec<(u64, u64)> = self.chain_times.iter().filter(|(_, t, _)| t.known()).map(|(c, t, _)| (*c, t.secs())).collect();
        let notes = crate::duty::notes(&rows, chain, &times, &|c| self.tokens_on(c));
        self.duty = rows;
        let mut status: Vec<String> = self.duty_extra.says.clone();
        if self.seat == SEATS[0] {
            if let Some(why) = self.chain_says.as_ref().filter(|w| !crate::deskcore::cases::is_state(w)) {
                status.push(why.clone());
            }
            if self.chain_says.is_none() {
                status.extend(self.chains_unread.iter().map(|(_, name, why)| crate::lang::with_detail(name, why)));
            }
        }
        let join = crate::deskcore::alerts::STATUS_JOIN;
        if notes.is_empty() || !self.face().interrupts() {
            self.notify_status = status.join(join);
            self.send_failed.clear();
            return 0;
        }
        let before = self.bg.sent;
        let (data, program) = (self.data.clone(), self.notify_program.clone());
        crate::desk_action::read(self, None, false, crate::notify::SEND_READ, move || {
            let got = crate::notify::deliver(&data, &addr, &notes, &program);
            Box::new(move |s: &mut Shell| s.reminded(status, got))
        });
        self.bg.sent - before
    }

    fn reminded(&mut self, mut status: Vec<String>, got: crate::notify::Delivered) {
        let mut failed: Vec<String> = Vec::new();
        match got {
            crate::notify::Delivered::Unread => failed.push(crate::notify::NOTIFIED_FILE.to_string()),
            crate::notify::Delivered::Done { out, book, unwritten } => {
                if unwritten {
                    crate::desk_trace::mark(galeed::marks::Feature::P2);
                    failed.push(crate::notify::NOTIFIED_FILE.to_string());
                }
                failed.extend(out.errors.iter().cloned());
                self.notified = Some(book);
                self.bg.sent += out.sent;
            }
        }
        status.extend(failed.iter().cloned());
        self.notify_status = status.join(crate::deskcore::alerts::STATUS_JOIN);
        self.send_failed = failed;
    }

    pub(crate) fn audit_line(&self) -> Option<u64> {
        use std::hash::{Hash, Hasher};
        let addr = self.account()?;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        addr.hash(&mut h);
        crate::audit::wire_of(&self.data, &addr)?.with_home_nodes(&self.data, &addr).asked_on(&mut h);
        Some(h.finish())
    }

    pub(crate) fn audit_ground(&self) -> Option<u64> {
        use std::hash::{Hash, Hasher};
        let addr = self.account()?;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.audit_line()?.hash(&mut h);
        for r in self.ledger.as_ref()?.rows().ok()? {
            r.entry_id.hash(&mut h);
        }
        crate::amanah::stored_docs(&self.data, &addr).hash(&mut h);
        Some(h.finish())
    }

    pub(crate) fn lamps_follow_audit(&mut self) {
        let (Some(report), Some(rows)) = (self.audit.report.as_ref(), self.ledger.as_ref().and_then(|l| l.rows().ok())) else { return };
        let on_chain = crate::onchain::anchored(report);
        if rows.iter().any(|r| (r.lamp == crate::ledger::Lamp::Ok) != on_chain.contains(&r.entry_id.to_ascii_lowercase())) {
            self.read_ledger_behind();
        }
    }

    pub fn audit_tick(&mut self, now: u64, wake: Option<crate::work::Handle>) {
        let was = self.audit.landed;
        self.audit.take();
        if self.audit.landed != was {
            self.lamps_follow_audit();
        }
        if !self.audit.due(now, self.locked()) {
            return;
        }
        let Some(addr) = self.account() else { return };
        if self.not_set_up() {
            self.audit.last = now;
            self.audit.drop_read();
            self.audit.says = None;
            return;
        }
        let Some(wire) = crate::audit::wire_of(&self.data, &addr).map(|w| w.with_home_nodes(&self.data, &addr)) else {
            self.audit.last = now;
            self.audit.says = Some(crate::endpoints::NO_SECTION.to_string());
            return;
        };
        (self.audit.on, self.audit.line) = (self.audit_ground(), self.audit_line());
        self.audit.start(now, self.data.clone(), addr, wire, wake);
        crate::desk_trace::mark(galeed::marks::Feature::J13);
    }

    pub fn keep_pen(&mut self) {
        let Some(addr) = self.account() else { return };
        if self.locked() {
            return;
        }
        let pen = crate::desk_watch::pen_of(&(self.pen_mode, self.pen_holder.clone(), self.pen_trouble.clone()), self.pen_mark.as_deref(), &self.data, &addr, &self.machine);
        self.pen_landed(pen);
    }

    pub fn pen_landed(&mut self, pen: crate::desk_watch::Pen) {
        let elsewhere = pen.elsewhere.filter(|w| self.pen_seen || !matches!(w, crate::state::Writer::Window(_)));
        (self.pen_handed, self.pen_unread, self.pen_elsewhere) = (pen.handed, pen.unread, elsewhere);
    }

    pub fn pen_writer(&self) -> crate::lock::Mode {
        self.pen_mode
    }

    pub fn mark_moved(&self) -> bool {
        if self.pen_mode != crate::lock::Mode::Writer {
            return false;
        }
        let (Some(root), Some(me)) = (self.pen_root.as_ref(), self.pen_me.as_ref()) else { return false };
        let moved = match crate::lock::mark_at(root) {
            crate::lock::Mark::Machine(m) => m != *me,
            crate::lock::Mark::Unread(_) => true,
            crate::lock::Mark::None => false,
        };
        if moved {
            self.probe_now.set(true);
        }
        moved
    }

    pub fn exit_state(&self) -> galeed_cli::exit::State {
        let Some(a) = self.account() else { return galeed_cli::exit::State::default() };
        match &self.exit_held {
            Some((held, st)) if held.eq_ignore_ascii_case(&a) => st.clone(),
            _ => crate::exit::state(&self.data, &a),
        }
    }

    pub fn take_over(&mut self) {
        if self.account().is_some() {
            self.take_over_asked = true;
        }
    }
}
