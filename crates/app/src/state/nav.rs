use super::*;

impl Shell {
    pub fn go(&mut self, page: Page) {
        if self.page != page && self.unsaved() {
            self.leave_ask = Some(super::Leave::Page(page));
            return;
        }
        self.go_now(page);
    }

    pub fn go_into(&mut self, page: Page, to: Vec<crate::desk_nav::Frame>) {
        self.nav.root(page);
        self.go(page);
        for f in to {
            self.nav.push(page, f);
        }
    }

    pub fn write_report(&mut self) {
        self.desk.report_tab = 0;
        self.go_into(Page::Report, Vec::new());
    }

    pub fn go_place(&mut self, place: crate::nav::Place) {
        let Some(page) = crate::deskcore::deskwin::page_at(place) else { return };
        if self.page != page && self.unsaved() {
            self.leave_ask = Some(super::Leave::Place(place));
            return;
        }
        self.go_place_now(page, place);
    }

    fn go_place_now(&mut self, page: Page, place: crate::nav::Place) {
        self.go_now(page);
        self.go_wanted = Some(super::Go::Place(place));
    }

    pub fn unsaved(&self) -> bool {
        if self.seat == SEATS[1] {
            return self.roster_unsaved();
        }
        self.page == Page::Studio && self.covenant_unsaved()
    }

    pub fn covenant_unsaved(&self) -> bool {
        matches!((&self.draft, &self.draft_kept), (Some(hand), Some(kept)) if !hand.same_stored(kept))
    }

    pub fn roster_unsaved(&self) -> bool {
        matches!((&self.roster.draft, &self.roster_kept), (Some(hand), Some(kept)) if !hand.same_stored(kept))
    }

    pub fn answer_leave(&mut self, answer: super::LeaveAnswer) {
        let Some(ask) = self.leave_ask.take() else { return };
        match answer {
            super::LeaveAnswer::Cancel => return,
            super::LeaveAnswer::Save => {
                return self.save_draft_then(None, Box::new(move |s, got| match got {
                    Ok(()) => s.leave_for(ask),
                    Err(r) => s.fail(r),
                }));
            }
            super::LeaveAnswer::Discard => {
                if self.seat == SEATS[1] {
                    self.roster.draft = self.roster_kept.clone();
                } else {
                    self.draft = self.draft_kept.clone();
                }
            }
        }
        self.leave_for(ask);
    }

    fn leave_for(&mut self, ask: super::Leave) {
        match ask {
            super::Leave::Page(p) => {
                self.go_now(p);
                self.go_wanted = Some(super::Go::Page(p));
            }
            super::Leave::Place(place) => {
                if let Some(page) = crate::deskcore::deskwin::page_at(place) {
                    self.go_place_now(page, place);
                }
            }
            super::Leave::Seat(seat) => self.pick_seat(seat),
            super::Leave::Role(role) => self.role_now = Some(role),
            super::Leave::Close => self.close_now = true,
        }
    }

    pub fn follow_roster_disk(&mut self) {
        if self.seat != SEATS[1] {
            return;
        }
        let Some(addr) = self.account() else { return };
        let disk = crate::roster::Draft::read(&self.data, &addr);
        self.roster.disk_moved = follow_disk(&mut self.roster.draft, &mut self.roster_kept, disk, crate::roster::Draft::same_stored);
    }

    pub fn follow_draft_disk(&mut self) {
        let Some(addr) = self.account() else { return };
        let disk = crate::amanah::Draft::look(&self.data, &addr).ok();
        self.draft_disk_moved = follow_disk(&mut self.draft, &mut self.draft_kept, disk, crate::amanah::Draft::same_stored);
    }

    pub fn follow_papers(&mut self) {
        crate::kept::forget();
        self.owed.take();
        let Some(addr) = self.account() else { return };
        if self.seat == SEATS[0] {
            self.read_studio();
        } else if self.seat == SEATS[1] {
            if crate::roster::Draft::read(&self.data, &addr).is_some() {
                self.follow_roster_disk();
            }
            let logs = self.panel.pool.iter().find_map(|(_, _, r)| r.as_ref().ok().cloned());
            if let Some(logs) = logs {
                crate::engaged::ask(self, &logs, false);
            }
        }
    }

    pub fn reread_judge_draft(&mut self) {
        let Some(addr) = self.account() else { return };
        let disk = crate::amanah::Draft::look(&self.data, &addr).ok();
        self.draft = disk.clone();
        self.draft_kept = disk;
        self.draft_disk_moved = false;
        self.fees_before = None;
    }

    pub fn reread_roster_draft(&mut self) {
        let Some(addr) = self.account() else { return };
        let disk = crate::roster::Draft::read(&self.data, &addr);
        self.roster.draft = disk.clone();
        self.roster_kept = disk;
        self.roster.disk_moved = false;
        self.fees_before = None;
    }

    fn decimals_wanted(&self) -> Vec<(u64, String)> {
        let hand = if self.seat == SEATS[1] { self.roster.draft.as_ref().map(|d| d.terms_draft.clone()) } else { self.draft.clone() };
        let mut wanted: Vec<(u64, String)> = Vec::new();
        if let Some(mut d) = hand {
            let _ = d.settle_amounts(&mut |c, t| {
                crate::money::action_decimals_by(&self.tokens_on(c), t, &mut || {
                    let ask = (c, t.trim().to_ascii_lowercase());
                    if !wanted.contains(&ask) && !self.decimals_asked.iter().any(|(k, _)| *k == ask) {
                        wanted.push(ask);
                    }
                    galeed_cli::units::Asked::Decimals(galeed_cli::units::DECIMALS_MAX)
                })
            });
        }
        wanted
    }

    pub fn save_draft_then(&mut self, ctx: Option<&dyn crate::work::Window>, then: Box<dyn FnOnce(&mut Shell, Result<(), crate::actions::Refusal>) + Send>) {
        let wanted = self.decimals_wanted();
        let Some(addr) = self.account().filter(|_| !wanted.is_empty()) else {
            let got = self.save_draft_here();
            self.decimals_asked.clear();
            return then(self, got);
        };
        let data = self.data.clone();
        let started = crate::desk_action::read(self, ctx, true, crate::desk_task::Read::TokenFill, move || {
            let got: Vec<((u64, String), galeed_cli::units::Asked)> = wanted.into_iter().map(|(c, t)| { let a = crate::money::ask_decimals(&data, &addr, c, &t); ((c, t), a) }).collect();
            Box::new(move |s: &mut Shell| {
                s.decimals_asked.extend(got);
                s.save_draft_then(None, then);
            })
        });
        if !started {
            self.fail(crate::actions::Refusal::Busy);
        }
    }

    pub fn save_draft_here(&mut self) -> Result<(), crate::actions::Refusal> {
        let addr = self.account().ok_or_else(|| crate::actions::Refusal::named(galeed_cli::names::R_NO_KEY.to_string()))?;
        let data = self.data.clone();
        let asked = self.decimals_asked.clone();
        let answer = |c: u64, t: &str| asked.iter().find(|((x, k), _)| *x == c && k.eq_ignore_ascii_case(t.trim())).map_or_else(|| crate::money::ask_decimals(&data, &addr, c, t), |(_, a)| *a);
        let settled = |s: &Self, d: &mut crate::amanah::Draft| d.settle_amounts(&mut |c, t| crate::money::action_decimals_by(&s.tokens_on(c), t, &mut || answer(c, t))).map_err(|(why, label)| crate::actions::Refusal::named(crate::lang::with_detail(why, label.name())));
        if self.seat == SEATS[1] {
            let in_hand = self.roster.draft.clone();
            self.follow_roster_disk();
            if self.roster.disk_moved {
                self.roster.draft = in_hand;
                return Err(crate::actions::Refusal::named(crate::roster::R_DRAFT_MOVED.to_string()));
            }
            let Some(mut draft) = self.roster.draft.clone() else { return Ok(()) };
            settled(self, &mut draft.terms_draft)?;
            let draft = crate::desk_action::save_roster(self, addr.clone(), draft).map_err(crate::actions::Refusal::named)?;
            self.roster.draft = Some(draft.clone());
            self.roster_kept = Some(draft);
        } else {
            let in_hand = self.draft.clone();
            self.follow_draft_disk();
            if self.draft_disk_moved {
                self.draft = in_hand;
                return Err(crate::actions::Refusal::named(crate::desk_action::drafts::R_COVENANT_MOVED.to_string()));
            }
            let Some(mut draft) = self.draft.clone() else { return Ok(()) };
            draft = draft.by_acceptance().draft.with_shipped_views();
            settled(self, &mut draft)?;
            crate::desk_action::save_judge_draft(self, addr.clone(), draft.clone()).map_err(crate::actions::Refusal::named)?;
            self.draft = Some(draft.clone());
            self.draft_kept = Some(draft);
        }
        self.toast.say(crate::lang::t(crate::lang::Key::DoneDraftSaved));
        Ok(())
    }

    fn go_now(&mut self, page: Page) {
        if self.page == page {
            self.nav.root(page);
        } else {
            if self.page == Page::Tasks {
                crate::deskcore::desk::leave_failed_scans(self, None);
            }
            self.page = page;
            self.nav.entered();
            self.go_wanted = Some(super::Go::Page(page));
        }
        self.refusal = None;
        self.refusal_states.clear();
        self.slot.clear();
        self.slot_hit = None;
        self.case_confirm = None;
        self.case_label = None;
        self.page_entered(page);
        self.enter_reads(page);
        self.apply_frame();
        crate::desk_trace::mark(galeed::marks::Feature::H1);
    }

    pub fn page_entered(&mut self, page: Page) {
        self.reader_chains = None;
        self.quote_types.retain(|(_, r)| r.is_ok());
        if page == Page::Wallet {
            self.gas_read_async(None, false);
        }
        if page == Page::Cases {
            self.bg.last_draws.clear();
            self.bg.last_watch = None;
        }
    }

    pub(super) fn enter_reads(&mut self, page: Page) {
        crate::kept::forget();
        self.owed.take();
        if page == Page::Studio {
            self.venue_new = Default::default();
        }
        if let Some(cause) = crate::desk_reads::entered(page, self.seat) {
            self.reread_for(cause);
        }
        if page == Page::Studio && self.seat == SEATS[1] {
            self.read_templates();
        }
        if page == Page::Wallet {
            self.wallet_run_after();
            if !self.cases_read {
                crate::deskcore::cases::read_chain_then(self, None, false, Some(|s: &mut Shell, ctx, pressed| s.wallet_read_async(ctx, pressed)));
            } else if !self.wallet_landed || self.wallet_chain_at.stale(&self.read_at()) {
                self.wallet_read_async(None, false)
            }
        }
    }

    pub fn reread_for(&mut self, why: crate::desk_reads::Cause) {
        use crate::desk_reads::Reading;
        for r in crate::reads::Cause::stales(why) {
            match r {
                Reading::Ledger => self.read_ledger_behind(),
                Reading::Verifier if self.seat == SEATS[2] => self.read_verifier_behind(crate::verifier_books::ALL),
                Reading::Roster if self.seat == SEATS[1] => self.read_roster(),
                Reading::Studio => self.read_studio(),
                Reading::Papers => self.follow_papers(),
                _ => {}
            }
        }
    }

    fn read_case_draft(&mut self, key: &str) {
        let Some(pick) = crate::verdict::Pick::of_key(key) else { return };
        let Some(addr) = self.account() else { return };
        match crate::verdict::read_draft(&self.data, &addr, &pick.case_id, Some(pick.seat)) {
            Ok(md) => self.verdict_md = md,
            Err(why) => self.fail(crate::actions::Refusal::named(why)),
        }
    }

    pub fn push(&mut self, f: crate::desk_nav::Frame) {
        self.nav.push(self.page, f);
        self.apply_frame();
    }

    pub fn drop_top(&mut self, page: Page) {
        if let Some((_, line)) = self.nav.lines.iter_mut().find(|(p, _)| *p == page) {
            line.stack.pop();
        }
        if self.page == page {
            self.apply_frame();
        }
    }

    pub fn back(&mut self) -> bool {
        let moved = self.nav.back(self.page);
        self.apply_frame();
        moved
    }

    pub fn forward(&mut self) -> bool {
        let moved = self.nav.forward(self.page);
        self.apply_frame();
        moved
    }

    pub fn apply_frame(&mut self) {
        use crate::desk_nav::Frame;
        let top = self.nav.top(self.page).cloned();
        self.frame_gone = false;
        if top != self.frame_seen {
            self.case_confirm = None;
            self.case_label = None;
            self.frame_seen = top.clone();
        }
        match self.page {
            Page::Ledger => {}
            Page::Guild if self.seat == SEATS[0] => self.guild_at = match top { Some(Frame::Guild(p)) => Some(p), _ => None },
            Page::Review => {
                self.quality.open = match &top {
                    Some(Frame::Member(a)) => self.quality.profiles.iter().position(|p| p.listed.eq_ignore_ascii_case(a)),
                    _ => None,
                };
                self.frame_gone = matches!(top, Some(Frame::Member(_))) && self.quality.open.is_none();
            }
            Page::Verdicts => match top {
                Some(Frame::Submission(k)) => {
                    self.submission_at = self.submissions.iter().position(|c| crate::verdict::submission_key(c) == k);
                    self.frame_gone = self.submission_at.is_none();
                    self.verdict_at = VerdictAt::Submission;
                }
                Some(Frame::Verdict(key)) => {
                    self.verdict_at = VerdictAt::Verdict;
                    self.verdict_pick = crate::verdict::Pick::of_key(&key).unwrap_or_default();
                    self.frame_gone = crate::verdict::pick_seat(&self.seats, &self.seat_items, &self.verdict_pick).is_none();
                    if key != self.verdict_for {
                        let old = (std::mem::take(&mut self.verdict_md), std::mem::take(&mut self.verdict_rung));
                        if !self.verdict_for.is_empty() {
                            self.verdict_drafts.insert(self.verdict_for.clone(), old);
                        }
                        match self.verdict_drafts.remove(&key) {
                            Some((md, rung)) => (self.verdict_md, self.verdict_rung) = (md, rung),
                            None => self.read_case_draft(&key),
                        }
                        self.verdict_for = key;
                    }
                }
                _ => self.verdict_at = VerdictAt::Tables,
            },
            _ => {}
        }
    }

    pub fn land_after_unlock(&mut self) {
        if self.seat_ready(self.seat) {
            self.page = Page::Home;
            return;
        }
        self.page = Page::Wizard;
    }
}

#[cfg(test)]
#[path = "../../tests/window_desk/nav_saves_tests.rs"]
mod nav_saves_tests;

pub fn follow_disk<T: Clone>(hand: &mut Option<T>, kept: &mut Option<T>, disk: Option<T>, same: impl Fn(&T, &T) -> bool) -> bool {
    let alike = |a: &Option<T>, b: &Option<T>| match (a, b) {
        (Some(a), Some(b)) => same(a, b),
        (None, None) => true,
        _ => false,
    };
    if hand.is_none() || alike(hand, kept) {
        *hand = disk.clone();
        *kept = disk;
        return false;
    }
    !alike(&disk, kept)
}
