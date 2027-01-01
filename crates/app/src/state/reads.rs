use super::*;

pub fn quotes_in_force(versions: &[crate::amanah::Version], type_of: &dyn Fn(&str) -> Option<String>, named: &crate::quoteset::Named) -> Option<usize> {
    crate::amanah::personal(versions).last().map(|v| {
        let (read, unread) = crate::quoteset::typed(v.body.get(crate::amanah::member::QUOTES).unwrap_or(&galeed::json::Value::Null), type_of);
        crate::quoteset::count(&read, &unread, named)
    })
}

pub fn quote_bytes(quotes: &galeed::json::Value) -> Vec<(String, Option<Vec<u8>>)> {
    match quotes {
        galeed::json::Value::Obj(rows) => rows.iter().map(|(k, v)| (k.clone(), v.as_str().and_then(galeed::hexform::decode))).collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
thread_local! {
    pub static LEDGER_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl Shell {
    pub fn reread(&mut self) {
        crate::kept::forget();
        self.owed.take();
        let wire = (self.wire.chain_id, self.wire.registry.clone(), self.wire.endpoint.clone());
        let who = (self.seat, self.account(), self.key().map(str::to_string));
        self.refresh();
        self.read_ledger();
        if (self.wire.chain_id, self.wire.registry.clone(), self.wire.endpoint.clone()) != wire {
            crate::deskcore::cases::clear_chain(self);
            self.roster.estimate = None;
        }
        let same = (self.seat, self.account(), self.key().map(str::to_string)) == who;
        let kept = same.then(|| self.chain_reading());
        let audited = (same && self.audit.says.is_none() && self.audit.on.is_some() && self.audit.on == self.audit_ground()).then(|| (self.audit.report.clone(), self.audit.silent.clone(), self.audit.lone.clone(), self.audit.last));
        if self.audit.running() && self.audit.line != self.audit_line() {
            self.audit.drop_running();
        }
        self.forget_duty();
        if let Some((report, silent, lone, last)) = audited {
            (self.audit.report, self.audit.silent, self.audit.lone, self.audit.last) = (report, silent, lone, last);
        }
        if let Some(k) = kept {
            self.restore_chain_reading(k);
            self.duty = crate::duty::rows(self, None, crate::deskcore::now());
        }
        self.enter_reads(self.page);
        self.rereads += 1;
    }

    pub fn read_precedent(&mut self) {
        self.precedent = self.account().and_then(|a| crate::precedent::read(&self.data, &a));
    }

    pub fn read_ledger_behind(&mut self) {
        let Some(addr) = self.account() else { return self.read_ledger() };
        if self.ledger.is_none() {
            return self.read_ledger();
        }
        let at = self.ledger_asks.ask();
        let data = self.data.clone();
        crate::desk_action::read_again(self, None, crate::desk_task::Read::Ledger, move || {
            let read = crate::ledger::read(&data, &addr);
            let precedent = crate::precedent::read(&data, &addr);
            Box::new(move |s: &mut Shell| {
                if s.account().as_deref() == Some(addr.as_str()) && s.ledger_asks.land(at, ()) {
                    s.ledger = Some(read);
                    s.ledger_derived = Default::default();
                    s.kits_owed = None;
                    s.precedent = precedent;
                }
            })
        });
    }

    pub fn read_verifier_behind(&mut self, books: &'static [crate::verifier_books::Book]) {
        let me = match (self.seat == SEATS[2], self.account()) {
            (true, Some(me)) if self.verifier.holds(&me) => me,
            _ => return self.read_verifier(books),
        };
        let at = self.verifier_asks.ask();
        let data = self.data.clone();
        let asks = self.verifier.asks(&me, books).to_vec();
        crate::desk_action::read_again(self, None, crate::desk_task::Read::VerifierBooks, move || {
            let got = crate::verifier_books::Desk::fetch(&data, &me, &asks);
            Box::new(move |s: &mut Shell| {
                let still = s.seat == SEATS[2] && s.account().is_some_and(|k| k.eq_ignore_ascii_case(&got.for_seat));
                if still && s.verifier_asks.land(at, ()) {
                    s.verifier.take(got);
                }
            })
        });
    }

    pub fn read_ledger(&mut self) {
        #[cfg(test)]
        LEDGER_READS.with(|n| n.set(n.get() + 1));
        let _ = self.ledger_asks.ask();
        let account = self.account();
        let carried = self.carried.as_ref().filter(|c| account.as_deref() == Some(c.account.as_str())).and_then(|c| c.ledger.lock().ok().and_then(|mut l| l.take()));
        if let Some((read, precedent)) = carried {
            self.ledger = Some(read);
            self.ledger_derived = Default::default();
            self.kits_owed = None;
            self.precedent = precedent;
            return;
        }
        let Some(addr) = self.account() else {
            self.ledger = None;
            self.ledger_derived = Default::default();
            return;
        };
        self.ledger = Some(crate::ledger::read(&self.data, &addr));
        self.ledger_derived = Default::default();
        self.kits_owed = None;
        self.read_precedent();
    }

    pub fn read_roster(&mut self) {
        let (Some(g), Some(acct)) = (self.key().map(str::to_string), self.account()) else { return };
        let w = (self.wire.chain_id, self.wire.registry.to_ascii_lowercase());
        if self.roster.for_guild != g {
            let (section, tab) = (self.roster.section, self.roster.tab);
            self.roster = crate::roster::Desk { for_guild: g.clone(), section, tab, ..crate::roster::Desk::default() };
            self.clear_guild_readings();
        } else if self.roster.wire_at != w {
            (self.roster.logs, self.roster.shown, self.roster.built, self.roster.estimate, self.roster.verify, self.roster.read_says) = (None, None, None, None, None, None);
        }
        self.roster.wire_at = w;
        if self.roster.draft.is_none() {
            match crate::roster::Draft::read(&self.data, &acct) {
                Some(d) => {
                    self.roster_kept = Some(d.clone());
                    self.roster.draft = Some(d);
                    self.roster.unreadable = false;
                }
                None => {
                    self.roster.unreadable = true;
                    self.fail(crate::actions::Refusal::named(crate::roster::DRAFT_REFUSAL.to_string()));
                }
            }
        }
        let at = self.roster_asks.ask();
        let data = self.data.clone();
        crate::desk_action::read_again(self, None, crate::desk_task::Read::RosterBook, move || {
            let got = crate::roster::Book::read(&data, &acct);
            Box::new(move |s: &mut Shell| {
                if s.account().as_deref() == Some(acct.as_str()) && s.roster_asks.land(at, ()) {
                    match got {
                        Ok(b) => s.roster.book = b,
                        Err(e) => s.fail(crate::actions::Refusal::named(e)),
                    }
                }
            })
        });
    }

    pub fn read_roster_history(&mut self, pressed: bool) {
        self.read_roster_history_then(pressed, None);
    }

    pub fn read_roster_history_then(&mut self, pressed: bool, then: Option<Box<dyn FnOnce(&mut Shell) + Send>>) {
        let (Some(key), Some(acct)) = (self.key().map(str::to_string), self.account()) else { return };
        let g = self.guild_chain().unwrap_or(key);
        crate::desk_trace::mark(galeed::marks::Feature::G3);
        let wire = self.line_first();
        let data = self.data.clone();
        let at = g.clone();
        crate::desk_action::read(self, None, pressed, READ_ROSTER, move || {
            let got = crate::roster::fetch(&wire, &g);
            let known = got.as_ref().ok().map(|logs| crate::blocktime::settle_wire(&data, &acct, &wire, &crate::roster::history_blocks(logs, &g)));
            Box::new(move |s: &mut Shell| {
                if let Some(k) = known {
                    s.moments.merge(k);
                }
                match got {
                    Ok(logs) => {
                        match crate::roster::Book::confirm_on_disk(&s.data, &acct, &logs) {
                            Ok((book, _)) => s.roster.book = book,
                            Err(e) => s.fail(crate::actions::Refusal::named(e)),
                        }
                        s.roster.verify = Some(crate::roster::verify(&logs, s.wire.chain_id, &at));
                        s.roster.logs = Some(logs);
                        s.roster.read_says = None;
                    }
                    Err(e) => s.roster.read_says = Some(e),
                }
                crate::deskcore::roster::removal_landed(s);
                if let Some(guild) = s.roster.diff_due.take() {
                    match (&s.roster.built, &s.roster.logs, &s.roster.read_says) {
                        (Some(b), Some(logs), None) => {
                            s.roster.shown = Some(crate::roster::diff(b, logs, &guild));
                            crate::desk_trace::mark(galeed::marks::Feature::G2);
                        }
                        _ => s.fail(crate::actions::Refusal::named(s.roster.read_says.clone().unwrap_or_else(|| galeed_cli::names::R_READ.to_string()))),
                    }
                }
                if let Some(next) = then {
                    next(s);
                }
            })
        });
    }

    pub fn read_studio(&mut self) {
        self.read_templates();
        let Some(addr) = self.account() else {
            self.drop_draft();
            self.draft_unread = Some(crate::amanah::Unread::NoHome);
            self.cross = crate::amanah::Cross::default();
            return;
        };
        let disk = crate::amanah::Draft::look(&self.data, &addr);
        self.draft_unread = disk.as_ref().err().copied();
        self.draft_disk_moved = super::nav::follow_disk(&mut self.draft, &mut self.draft_kept, disk.ok(), crate::amanah::Draft::same_stored);
        if self.ledger.is_none() {
            self.read_ledger();
        }
        let Some(Ok(rows)) = self.ledger.as_ref().map(crate::ledger::Read::rows) else {
            self.cross = crate::amanah::Cross { says: Some(crate::ledger::REFUSED_KEY), ..crate::amanah::Cross::default() };
            return;
        };
        let all = crate::amanah::versions(rows);
        let mine = crate::amanah::personal(&all);
        self.cross = match crate::amanah::read_doc(&self.data, &addr) {
            Ok(doc) => crate::amanah::cross_check(doc.as_ref(), mine.last(), &crate::amanah::cross_copies(rows)),
            Err(why) => crate::amanah::Cross { says: Some(crate::amanah::CROSS_DOC_UNREAD), why: Some(why), ..crate::amanah::Cross::default() },
        };
        if self.cross.says.is_none() && mine.last().is_some_and(|v| crate::amanah::accept_apart(&v.body, &|key| self.quote_type_known(key))) {
            self.cross.says = Some(crate::amanah::CROSS_ACCEPT);
        }
        self.doc_stale = crate::amanah::doc_stale_at(&self.data, &addr, mine.last());
        if self.pipeline == crate::amanah::Pipeline::default() {
            if let Some((p, anchors)) = self.draft.clone().and_then(|d| self.stopped_at(&addr, &d, &mine, &self.cross)) {
                self.anchors = anchors;
                self.pipeline = p;
            }
        }
    }

    fn quote_type_known(&self, key: &str) -> Option<String> {
        let at = crate::venues::key_parts(key)?;
        let quotes = self.draft.as_ref().map_or(&[][..], |d| &d.quotes);
        let of = |same: &dyn Fn(u64, &str) -> bool| quotes.iter().find(|q| crate::venues::key_parts(&q.key).is_some_and(|(c, p)| same(c, p))).map(|q| q.type_string.clone());
        of(&|c, p| c == at.0 && p.eq_ignore_ascii_case(at.1))
            .or_else(|| of(&|_, p| p.eq_ignore_ascii_case(at.1)))
            .or_else(|| self.quote_types.iter().find(|((c, p), _)| *c == at.0 && p.eq_ignore_ascii_case(at.1)).and_then(|(_, r)| r.clone().ok()))
    }

    pub fn stopped_at(&self, addr: &str, draft: &crate::amanah::Draft, mine: &[crate::amanah::Version], cross: &crate::amanah::Cross) -> Option<(crate::amanah::Pipeline, Vec<galeed::json::Value>)> {
        let latest = mine.last();
        let unchanged = match (latest, crate::amanah::templates_read(&self.data, addr)) {
            (Some(l), Some(tp)) => crate::amanah::unchanged(l, draft, &tp),
            _ => false,
        };
        let same = cross.have_doc && cross.entry_matches && unchanged;
        let anchors: Vec<galeed::json::Value> = latest.and_then(|l| crate::publish::kit_anchor(&self.data, addr, &l.entry_id)).into_iter().collect();
        crate::amanah::resumed(latest, unchanged, same, &anchors, draft).map(|p| (p, anchors))
    }

    pub fn clear_guild_readings(&mut self) {
        self.quality = crate::quality::Desk::default();
        self.silence = crate::silence::Desk::default();
        self.seatreport = crate::seatreport::Desk::default();
        self.complaints = crate::complaints::Desk::default();
        self.tenure = crate::tenure::Desk::default();
        self.admission = crate::admission::Case::default();
        self.panel = crate::panel::Desk::default();
        self.draws = None;
        self.company = crate::company::Desk::default();
        self.receipts.clear();
        self.notified = None;
        self.notify_status.clear();
        self.send_failed.clear();
    }

    pub fn sync_guild(&mut self) {
        let Some(g) = self.key().map(str::to_string) else { return };
        if self.roster.for_guild != g || (self.roster.draft.is_none() && !self.roster.unreadable) {
            self.read_roster();
        }
    }

    pub fn read_name_card(&mut self, judge: &str) {
        let (w, judge, data, acct) = (self.line_first(), judge.trim().to_ascii_lowercase(), self.data.clone(), self.account().unwrap_or_default());
        crate::desk_action::read(self, None, true, crate::desk_task::Read::NameCard, move || {
            let got = crate::retire::card_on_desk(&w, &data, &acct, &judge);
            let known = got.as_ref().ok().and_then(crate::namecard::Reading::block).map(|b| crate::blocktime::settle_wire(&data, &acct, &w, &[b]));
            Box::new(move |s: &mut Shell| {
                if let Some(k) = known {
                    s.moments.merge(k);
                }
                if s.key().is_some_and(|k| k.eq_ignore_ascii_case(&judge)) && s.card == crate::amanah::Card::default() && !crate::publish::card_kept(&s.data, &acct) {
                    if let Some(card) = got.as_ref().ok().and_then(|r| crate::publish::card_over(&s.data, &acct, &crate::amanah::Card::default(), Some(r)).ok()) {
                        s.card = card;
                    }
                }
                s.name_cards.retain(|(a, _)| *a != judge);
                s.name_cards.push((judge, got));
            })
        });
    }

    pub fn read_card_at(&mut self, typed: &str) {
        let asked = typed.trim().to_string();
        let addr = galeed_roster::pointer(&asked).map_or_else(|| asked.to_ascii_lowercase(), |(_, a)| a.to_string());
        let w = self.line_first();
        crate::desk_action::read(self, None, true, crate::desk_task::Read::CardLookup, move || {
            let got = if galeed::hexform::decode(&addr).is_some_and(|b| b.len() == 20) { crate::namecard::read_guild(&w, &addr) } else { Err(crate::publish::SHAPE.to_string()) };
            Box::new(move |s: &mut Shell| s.roster.card_found = Some((asked, got)))
        });
    }

    pub fn read_guild_card(&mut self) {
        let Some(guild) = self.guild_chain() else { return };
        let (w, data, acct) = (self.line_first(), self.data.clone(), self.account().unwrap_or_default());
        crate::desk_action::read(self, None, false, crate::desk_task::Read::GuildCard, move || {
            let (got, standing) = match crate::namecard::read_guild_and_standing(&w, &guild) {
                Ok((now, standing)) => (Ok(now), Some(standing)),
                Err(e) => (Err(e), None),
            };
            let known = got.as_ref().ok().and_then(crate::namecard::Reading::block).map(|b| crate::blocktime::settle_wire(&data, &acct, &w, &[b]));
            Box::new(move |s: &mut Shell| {
                if s.guild_chain().as_deref() != Some(guild.as_str()) {
                    return;
                }
                if let Some(k) = known {
                    s.moments.merge(k);
                }
                s.roster.card = Some(got);
                s.roster.card_standing = standing;
            })
        });
    }

    pub fn read_status(&mut self) {
        let Some(key) = self.key().map(|k| k.trim().to_ascii_lowercase()) else { return };
        let me = if let crate::moves::Office::Retired(to) = self.office() { to } else { key.clone() };
        self.status = crate::seat_desk::Status::default();
        let w = self.line_first();
        crate::desk_action::read(self, None, false, crate::desk_task::Read::SeatStatus, move || {
            let got = crate::roster::active_now(&w, &me);
            Box::new(move |s: &mut Shell| {
                if s.key().map(|k| k.trim().to_ascii_lowercase()).as_deref() != Some(key.as_str()) {
                    return;
                }
                if let Ok(open) = got {
                    s.status.open = open;
                    s.status.known = true;
                }
            })
        });
    }

    pub fn name_card(&self, judge: &str) -> Option<&Result<crate::namecard::Reading, String>> {
        let judge = judge.trim().to_ascii_lowercase();
        self.name_cards.iter().find(|(a, _)| *a == judge).map(|(_, r)| r)
    }

    pub fn receipt(&mut self, kind: crate::work::SignedKind, sent: crate::roster::Sent) {
        self.receipts.retain(|(k, _)| *k != kind);
        self.receipts.push((kind, sent));
    }

    pub fn receipt_of(&self, kind: crate::work::SignedKind) -> Option<&crate::roster::Sent> {
        self.receipts.iter().find(|(k, _)| *k == kind).map(|(_, x)| x)
    }

    pub fn read_templates(&mut self) {
        self.templates = self.account().and_then(|a| crate::amanah::templates_read(&self.data, &a)).unwrap_or_default();
    }

    pub fn pick_case(&mut self, i: usize) {
        let pick = self.seats.get(i).map(|x| crate::verdict::Pick::of(x, self.seat_items.get(i))).unwrap_or_default();
        if pick.key() != self.pick.key() {
            self.dispatch_hand_pointer.clear();
        }
        self.pick = pick;
        self.case_parties = self.seats.get(i).map(|x| x.parties.clone()).unwrap_or_default();
        crate::desk_trace::mark(galeed::marks::Feature::J7);
    }

    pub fn dispatch_on(&mut self, key: &str) -> Option<usize> {
        let i = (0..self.seats.len()).find(|i| crate::verdict::Pick::of(&self.seats[*i], self.seat_items.get(*i)).key() == key)?;
        if self.pick.key() != key {
            self.pick_case(i);
        }
        Some(i)
    }

    pub fn my_versions(&self) -> Result<Vec<crate::amanah::Version>, String> {
        let Some(read) = self.ledger.as_ref() else { return Ok(Vec::new()) };
        let rows = read.rows()?;
        if let Some(m) = self.ledger_derived.borrow().mine.clone() {
            return Ok(m);
        }
        let mine = crate::amanah::following(&self.all_versions(), rows);
        self.ledger_derived.borrow_mut().mine = Some(mine.clone());
        Ok(mine)
    }

    pub fn coin_named(&self, chain: u64, address: &str) -> Option<(String, u8)> {
        self.tokens_on(chain).iter().find(|r| r.address.eq_ignore_ascii_case(address)).and_then(|r| r.decimals.map(|d| (r.label.trim().to_string(), d)))
    }

    pub fn quote_type_of(&self, key: &str) -> Option<String> {
        let part = crate::quoteset::part_of(key);
        let drafts = || self.draft.iter().map(|d| &d.quotes).chain(self.roster.draft.iter().map(|d| &d.terms_draft.quotes)).flatten();
        let own = drafts().find(|q| q.key == key).or_else(|| drafts().find(|q| crate::quoteset::part_of(&q.key) == part)).map(|q| q.type_string.clone());
        let at = crate::venues::key_parts(key).map(|(c, _)| (c, part.clone()));
        let read = || self.quote_types.iter().find(|(x, _)| Some(x) == at.as_ref()).and_then(|(_, r)| r.as_ref().ok().cloned());
        crate::amanah::kinds::by_code(&part).map(|p| p.quote_type.clone()).or(own).or_else(read)
    }

    pub fn quotes_in_force(&self) -> Option<usize> {
        if let Some(n) = self.ledger_derived.borrow().in_force_quotes {
            return n;
        }
        let n = quotes_in_force(&self.my_versions().ok()?, &|k| self.quote_type_of(k), &|c, a| self.coin_named(c, a));
        self.ledger_derived.borrow_mut().in_force_quotes = Some(n);
        n
    }
}

pub struct ChainReading {
    seats: Vec<crate::watch::Seat>,
    resolved: Vec<crate::resolve::Resolved>,
    seat_items: Vec<crate::watch::Item>,
    amount_cap: Vec<Option<String>>,
    case_rows: Vec<(String, String, String)>,
    seats_kept: Vec<String>,
    watch_rows: Vec<crate::watch::Row>,
    cases_read: bool,
    cases_unqueried: usize,
    seats_unread: Vec<(crate::watch::Item, String, String)>,
    chain_now: crate::chaintime::ChainNow,
    chain_times: Vec<(u64, crate::chaintime::ChainNow, Option<galeed_chain::chaintime::Interval>)>,
    chains_unread: Vec<(u64, String, String)>,
    chain_says: Option<String>,
    wallet_rows: Vec<crate::wallet::Row>,
    wallet_gas: Vec<(u64, String, Result<u128, String>)>,
}

impl Shell {
    fn chain_reading(&self) -> ChainReading {
        ChainReading {
            seats: self.seats.clone(),
            resolved: self.resolved.clone(),
            seat_items: self.seat_items.clone(),
            amount_cap: self.amount_cap.clone(),
            case_rows: self.case_rows.clone(),
            seats_kept: self.seats_kept.clone(),
            watch_rows: self.watch_rows.clone(),
            cases_read: self.cases_read,
            cases_unqueried: self.cases_unqueried,
            seats_unread: self.seats_unread.clone(),
            chain_now: self.chain_now,
            chain_times: self.chain_times.clone(),
            chains_unread: self.chains_unread.clone(),
            chain_says: self.chain_says.clone(),
            wallet_rows: self.wallet_rows.clone(),
            wallet_gas: self.wallet_gas.clone(),
        }
    }

    fn restore_chain_reading(&mut self, k: ChainReading) {
        (self.seats, self.resolved, self.seat_items, self.amount_cap, self.case_rows, self.watch_rows) = (k.seats, k.resolved, k.seat_items, k.amount_cap, k.case_rows, k.watch_rows);
        (self.cases_read, self.cases_unqueried, self.chain_now, self.chain_says) = (k.cases_read, k.cases_unqueried, k.chain_now, k.chain_says);
        (self.chain_times, self.chains_unread, self.seats_unread, self.seats_kept) = (k.chain_times, k.chains_unread, k.seats_unread, k.seats_kept);
        (self.wallet_rows, self.wallet_gas, self.gas_at) = (k.wallet_rows, k.wallet_gas, crate::state::ReadAt::default());
    }
}

#[cfg(test)]
mod in_force_tests {
    

    #[test]
    fn the_quotes_in_force_are_the_published_versions() {
        let q = |n: usize| galeed::json::Value::Obj((0..n).map(|i| (format!("1:0x{:040x}:", i + 1), galeed::json::Value::Str("0x00".into()))).collect());
        let v = |id: &str, seq: u64, track: &str, n: usize| crate::amanah::Version { entry_id: id.into(), seq, version: seq, text_sha256: String::new(), track: track.into(), body: galeed::json::Value::Obj(vec![(crate::amanah::member::QUOTES.to_string(), q(n))]) };
        let me = galeed_cli::names::TRACK_PERSONAL;
        let quotes_in_force = |v: &[crate::amanah::Version]| super::quotes_in_force(v, &|_| None, &|_, _| None);
        assert_eq!(quotes_in_force(&[]), None, "没发布过");
        let one = vec![v("0x1", 1, me, 2)];
        assert_eq!(quotes_in_force(&one), Some(2), "现行一版两份");
        let two = vec![v("0x1", 1, me, 2), v("0x2", 2, me, 3)];
        assert_eq!(quotes_in_force(&two), Some(3), "发布了下一版,读到即 3");
        let guild = vec![v("0x1", 1, me, 2), v("0xg", 3, "galeed:guild:1:0x00000000000000000000000000000000000000ab", 5)];
        assert_eq!(quotes_in_force(&guild), Some(2), "行会轨的版本不是本席的");
    }
}
