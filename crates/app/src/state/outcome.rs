use crate::lang::Key;
use super::*;

impl Shell {
    pub fn after(&mut self, o: &crate::work::Outcome) {
        use crate::work::Outcome;
        self.carried = match o {
            Outcome::Signed { reread, .. } => reread.clone(),
            Outcome::Desk(d) => d.reread.clone(),
            Outcome::Read(_) => None,
        };
        self.after_landed(o);
        if !matches!(o, Outcome::Signed { .. }) {
            self.carried = None;
        }
        if crate::amanah::doc_kept_moved(&mut self.doc_kept_seen) {
            self.read_studio();
        }
    }

    fn after_landed(&mut self, o: &crate::work::Outcome) {
        use crate::work::Outcome;
        self.probe_now.set(true);
        self.landings += 1;
        crate::kept::forget();
        match o {
            Outcome::Signed { followed, .. } => {
                let owed: Vec<u64> = followed.iter().filter(|(_, c)| matches!(c, crate::moves::Carried::Owed(_))).map(|(c, _)| *c).collect();
                if !owed.is_empty() {
                    self.toast.say_alert(crate::lang::fill1(crate::lang::Key::CarryLegStopped, &self.chain_words(&owed)), "");
                }
                self.aligned = None;
            }
            Outcome::Read(r) => self.took(r),
            Outcome::Desk(d) => {
                if d.what == crate::work::DeskWhat::Migrate && d.ok {
                    let here = crate::moves::held_here(&d.says);
                    if here {
                        self.becomes_current(&d.says);
                    }
                    crate::desk_trace::mark(galeed::marks::Feature::H2);
                    let left = d.gate.as_ref().is_some_and(|g| self.left_undone(g));
                    if let Some(owed) = d.gate.as_ref().map(crate::moves::owed_in).filter(|o| !o.is_empty()) {
                        self.toast.say(crate::lang::fill1(crate::lang::Key::RotateOwedOn, &self.chain_words(&owed)));
                    } else if !left {
                        self.toast.say(crate::lang::t(Key::SettingsRotateDone));
                    }
                }
                if d.what == crate::work::DeskWhat::Service {
                    if let Some(owed) = d.gate.as_ref().map(crate::moves::owed_in).filter(|o| !o.is_empty()) {
                        self.toast.say(crate::lang::fill1(crate::lang::Key::CarryLegStopped, &self.chain_words(&owed)));
                    }
                }
                if d.what == crate::work::DeskWhat::Align {
                    let shown = d.gate.as_ref().and_then(crate::align::Shown::of_face);
                    self.aligned = shown.filter(|x| x.rows.iter().any(|r| r.thing != crate::align::Thing::Amanah));
                }
                if d.what == crate::work::DeskWhat::Carry {
                    if let Some(c) = self.carry.as_mut() {
                        c.running = false;
                        let legs = d.gate.as_ref().and_then(|g| g.get("steps")).map(crate::align::legs_of).unwrap_or_default();
                        if !legs.is_empty() {
                            c.legs = legs;
                        }
                        c.said = (!d.ok).then(|| d.says.clone());
                    }
                    self.aligned = None;
                    self.settings_moved = true;
                }
                self.desk.took(d);
                self.read_verifier(crate::verifier_books::after_desk(d.what));
            }
        }
        if crate::desk_landing::rereads(o.kind()) {
            self.refresh();
        }
    }

    pub(super) fn took(&mut self, r: &crate::work::Readout) {
        use crate::work::Readout;
        match r {
            Readout::Profiles { guild, profiles } => {
                if self.key() == Some(guild.as_str()) {
                    self.quality.profiles = crate::quality::landed(&self.quality.profiles, profiles.clone());
                    crate::desk_trace::mark(galeed::marks::Feature::G7);
                }
            }
            Readout::Door(b) => {
                if self.door.sent.as_ref() == Some(&b.0) {
                    self.door.checked = Some(b.1.clone());
                }
            }
        }
    }

    fn left_undone(&mut self, face: &galeed::json::Value) -> bool {
        let left = crate::moves::left_undone(face);
        let any = !left.is_empty();
        left.into_iter().for_each(|r| self.fail(r));
        any
    }

    pub fn signed(&mut self, what: crate::work::SignedKind, step: crate::publish::Step, anchors: Vec<galeed::json::Value>, doc: Vec<u8>, hash: String) {
        self.signed_landed(what, step, anchors, doc, hash);
        self.carried = None;
    }

    fn signed_landed(&mut self, what: crate::work::SignedKind, step: crate::publish::Step, anchors: Vec<galeed::json::Value>, doc: Vec<u8>, hash: String) {
        use crate::amanah::StepState;
        use crate::work::SignedKind;
        self.outcomes.clear();
        crate::venue_data::stale(self);
        if step.ok && matches!(what, SignedKind::ClearDelegation | SignedKind::RouterDeploy | SignedKind::AcceptSeat | SignedKind::RuleSeat | SignedKind::ResignSeat | SignedKind::AdvanceSeat | SignedKind::SetStatus | SignedKind::SetPayout | SignedKind::Withdraw | SignedKind::SplitRelease | SignedKind::Anchor(_)) {
            self.key_sent();
        }
        if matches!(what, SignedKind::RosterPublish | SignedKind::CovenantPublish | SignedKind::CardPublish | SignedKind::RosterStatus | SignedKind::Succeed | SignedKind::Engage | SignedKind::CompanyExecute) {
            self.engaged.again();
            let face = if step.ok { crate::roster::sent_of_line(&hash).map(|x| x.face) } else { galeed::json::read_open(hash.as_bytes()) };
            if face.as_ref().is_some_and(|f| crate::deskcore::company::landed(self, step.ok, f)) {
                return;
            }
        }
        if matches!(what, SignedKind::RotateKey | SignedKind::Accede) {
            crate::account::forget();
        }
        for r in rereads(what) {
            match r {
                Reread::Ledger => self.read_ledger(),
                r if step.ok => self.reread_after_receipt(*r),
                _ => {}
            }
        }
        let at = match what {
            SignedKind::CompanyExecute => {
                if step.ok {
                    self.toast.say(crate::lang::t(Key::CompanyExecuted));
                    crate::deskcore::company::refresh(None, self, false);
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::Annotate => {
                if step.ok {
                    self.note_md.clear();
                    self.recorded(Key::DoneAnnotated);
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::Resend => {
                self.stuck_offer = None;
                if step.ok {
                    self.toast.say(crate::lang::t(Key::StuckResent));
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                self.refresh();
                return;
            }
            SignedKind::RuleSeat => {
                if step.ok {
                    self.toast.say(crate::lang::t(Key::VerdictRuled));
                    self.drop_top(Page::Verdicts);
                } else {
                    let got = crate::verdict::classify(&hash, &step.says, false);
                    self.fail(crate::actions::Refusal::named(crate::verdict::unsent_said(&got)));
                    self.refused_rule = Some(got);
                }
                return;
            }
            SignedKind::SetStatus => {
                if step.ok {
                    self.toast.say(crate::lang::t(Key::StatusSent));
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::ResignSeat => {
                if step.ok {
                    self.toast.say(crate::lang::t(if self.resign_declines() { Key::ResignRefused } else { Key::ResignSent }));
                    let id = step.entry_id.clone();
                    if !id.is_empty() && !self.exited.contains(&id) {
                        self.exited.push(id);
                    }
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::AdvanceSeat => {
                if step.ok {
                    self.stamp_read = Some((self.stamp_before.clone(), hash.clone()));
                    self.toast.say(crate::lang::t(Key::WalletSent));
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::SignNote | SignedKind::DispatchEntry | SignedKind::Anchor(crate::work::AnchorFor::Dispatch) if self.dispatch_in_flight.take().is_some_and(|o| o != self.dispatch_at()) => {
                if step.ok {
                    self.toast.say(crate::lang::t(Key::DispatchLandedElsewhere));
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::SignNote | SignedKind::DispatchEntry => {
                let at = if what == SignedKind::SignNote { 0 } else { 1 };
                self.dispatch_steps.state[at] = if step.ok { crate::amanah::StepState::Done } else { crate::amanah::StepState::Failed };
                self.dispatch_steps.note[at] = if step.ok { step.entry_id.clone() } else { step.says.clone() };
                if step.ok {
                    if at == 0 {
                        self.note_hash = step.entry_id.clone();
                    } else {
                        self.dispatch_steps.entry_id = step.entry_id.clone();
                        self.toast.say(crate::lang::t(Key::DispatchUnanchored));
                        self.offline_line();
                    }
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::OpenSealed => {
                let rows: Vec<(String, Option<String>)> = match galeed::json::read_open(&doc) {
                    Some(galeed::json::Value::Arr(a)) => a.iter().map(|r| (r.get("name").and_then(galeed::json::Value::as_str).unwrap_or_default().to_string(), r.get("why").and_then(galeed::json::Value::as_str).map(str::to_string))).collect(),
                    _ => Vec::new(),
                };
                self.sealed_rows = Some((hash.clone(), rows));
                if let Some(addr) = self.account() {
                    for c in self.submissions.iter_mut().filter(|c| format!("{}{}{}", c.case_id, crate::verdict::PICK_JOIN, c.manifest) == hash) {
                        crate::verdict::backfill(&self.data, &addr, c);
                    }
                }
                if step.ok {
                    if self.pack_for == hash {
                        self.pack.ask();
                    }
                    self.toast.say(crate::lang::t(Key::SealedOpened));
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::WriteSuccession => {
                if step.ok {
                    self.toast.say(crate::lang::t(Key::DoneSuccessionWritten));
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::Sweep => {
                if step.ok {
                    self.toast.say(crate::moves::settled_said(&doc));
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                if let Some(chain) = galeed::json::read_open(&doc).and_then(|f| f.get(galeed_cli::names::RD_CHAIN_ID).and_then(galeed::json::Value::as_int)) {
                    self.sweep_to.retain(|((c, k), _)| *c != chain || !k.eq_ignore_ascii_case(&hash));
                    self.sweeps.retain(|d| d.chain != chain || !d.of.from.eq_ignore_ascii_case(&hash));
                }
                self.gas_read_async(None, true);
                return;
            }
            SignedKind::EthSend => {
                if step.ok {
                    self.toast.say(crate::lang::t(if crate::ethsend::earlier_in(&doc) { Key::EthSentBefore } else { Key::EthSent }));
                    self.eth_sheet = None;
                } else if let Some(sh) = self.eth_sheet.as_mut() {
                    sh.said = Some(step.says.clone());
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                self.gas_read_async(None, true);
                return;
            }
            SignedKind::Bridge | SignedKind::BridgeBack => {
                if step.ok {
                    self.toast.say(crate::lang::t(if what == SignedKind::Bridge { Key::BridgeArriving } else { Key::BridgeSent }));
                    self.bridge_sheet = None;
                } else if let Some(sh) = self.bridge_sheet.as_mut() {
                    sh.said = Some(step.says.clone());
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                self.bridge = None;
                return;
            }
            SignedKind::RouterDeploy => {
                if step.ok {
                    self.toast.say(crate::lang::with_detail(crate::lang::t(Key::RouterDeployed), &step.says));
                    if let Some(me) = self.account() {
                        if let Err(r) = crate::actions::set_router(&self.data, &me, &step.says) {
                            self.fail(r);
                        }
                    }
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::ClearDelegation => {
                if step.ok {
                    self.toast.say(if step.says == crate::publish::NOTHING_DELEGATED { crate::lang::t(Key::DelegationNone).to_string() } else { crate::lang::with_detail(crate::lang::t(Key::DelegationCleared), &step.says) });
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::BindKey => {
                if step.ok {
                    self.toast.say(crate::lang::t(Key::BindKeyDone));
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::ReferralDeclare | SignedKind::ReferralClient | SignedKind::ReferralPublish | SignedKind::ReferralClientPublish | SignedKind::DuesPublish => {
                if step.ok {
                    self.toast.say(crate::lang::t(Key::LampAnchored));
                } else {
                    crate::deskcore::referral::refused(self, crate::actions::Refusal::named(step.says.clone()));
                }
                crate::deskcore::referral::landed(self, &step.entry_id, step.ok);
                return;
            }
            SignedKind::JoinGuild(_) | SignedKind::LeaveGuild => {
                if step.ok {
                    match crate::publish::join_doc_owed(&doc) {
                        Some((chains, why)) if matches!(what, SignedKind::JoinGuild(_)) => {
                            let multi = self.account().and_then(|a| crate::endpoints::home_chains(&self.data, &a)).is_some_and(|c| c.len() > 1);
                            let next = crate::lang::t(if multi { Key::GuildDocOwedAlign } else { Key::GuildDocOwedRepublish });
                            self.toast.say_wait(crate::lang_own::fill_chain(if what == SignedKind::JoinGuild(true) { Key::GuildFollowedDocOwed } else { Key::GuildJoinedDocOwed }, &self.chain_words(&chains)), next, crate::deskcore::said(&why));
                        }
                        _ => self.toast.say(crate::lang::t(match what {
                            SignedKind::JoinGuild(true) => Key::GuildFollowed,
                            SignedKind::JoinGuild(false) => Key::GuildJoined,
                            _ => Key::GuildLeft,
                        })),
                    }
                    self.guild_leaving = None;
                    self.read_studio();
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::SplitRelease => {
                if step.ok {
                    let face = galeed::json::read_open(&doc).unwrap_or(galeed::json::Value::Null);
                    let _ = &hash;
                    let said = self.keep_settled(face);
                    self.toast.say(crate::lang::t(said));
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::SetPayout | SignedKind::Withdraw => {
                if what == SignedKind::SetPayout && self.land_register(&step) {
                    return;
                }
                if step.ok {
                    let before = what == SignedKind::Withdraw && crate::ethsend::earlier_in(&doc);
                    if self.wallet_run == crate::state::WalletRun::Running {
                        self.wallet_sent.push(crate::lang::with_detail(crate::lang::t(if before { Key::EthSentBefore } else { Key::WalletSent }), crate::deskcore::rail::short(&step.says)));
                    }
                    let said = if what == SignedKind::SetPayout { Key::WalletRegistered } else { self.land_settled(&doc) };
                    let said = if before { Key::EthSentBefore } else { said };
                    self.toast.say(crate::lang::t(said));
                } else {
                    if what == SignedKind::Withdraw && self.wallet_run == crate::state::WalletRun::Running {
                        self.wallet_sent.push(format!("{} · {}", crate::lang::t(Key::WalletFailed), crate::desk_fault::Fault::of(step.says.split_once(crate::lang::DETAIL_JOIN).map_or(step.says.as_str(), |(h, _)| h).to_string()).human()));
                    }
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::RotateKey | SignedKind::Accede => {
                let face = galeed::json::read_open(&doc).unwrap_or(galeed::json::Value::Null);
                if !step.ok {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                    if !crate::moves::landed(&face) {
                        return;
                    }
                }
                let to = face.get(galeed_cli::names::RD_TO).and_then(galeed::json::Value::as_str).unwrap_or(&hash).to_ascii_lowercase();
                if let Some(says) = crate::moves::landing_unread(&face) {
                    self.fail(crate::actions::Refusal::named(says));
                    return;
                }
                if !crate::moves::landed(&face) {
                    self.toast.say(crate::lang::fill1(Key::MovePending, &crate::deskcore::rail::short(&to)));
                    return;
                }
                let left = self.left_undone(&face);
                match crate::moves::owed_in(&face) {
                    owed if !owed.is_empty() => self.toast.say(crate::lang::fill1(Key::RotateOwedOn, &self.chain_words(&owed))),
                    _ if left || !step.ok => {}
                    _ if what == SignedKind::Accede && self.seat == crate::state::SEATS[2] && face.get(galeed_cli::names::K_HOLDER).and_then(galeed::json::Value::as_str).is_some_and(|h| !crate::moves::held_here(h)) => self.toast.say_alert(crate::lang::t(Key::SettingsRotateDone), crate::lang::t(Key::TasksStayBehind)),
                    _ => self.toast.say(crate::lang::t(Key::SettingsRotateDone)),
                }
                return;
            }
            SignedKind::Request => {
                if step.ok {
                    self.toast.say_landed(crate::lang::t(Key::MoveRequestWritten), &[std::path::PathBuf::from(&step.says)]);
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::DocRepublish => {
                if step.ok {
                    self.read_studio();
                    if let Some(me) = self.account() {
                        self.read_name_card(&me);
                    }
                    self.toast.say(crate::lang::t(Key::StudioDocRepublished));
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::ExitNote => {
                if step.ok {
                    self.exit_note.clear();
                    self.exited.clear();
                    self.toast.say(crate::lang::t(Key::ExitNoteSent));
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::RosterPublish => {
                match (step.ok, crate::roster::sent_of_line(&hash)) {
                    (true, Some(sent)) => {
                        if !step.says.is_empty() {
                            self.fail(crate::actions::Refusal::named(step.says.clone()));
                        }
                        if let Some(g) = self.account() {
                            match crate::roster::Book::read(&self.data, &g) {
                                Ok(book) => self.roster.book = book,
                                Err(e) => self.fail(crate::actions::Refusal::named(e)),
                            }
                        }
                        if let (None, Some(went), Some(a)) = (&sent.calls, self.roster.roster_sent.take(), self.account()) {
                            let _turn = crate::kept::changing();
                            let disk = crate::roster::Draft::read(&self.data, &a);
                            if let (true, Some(disk)) = (went.stands(&disk), disk) {
                                let mut d = crate::roster::Draft { terms_draft: disk.terms_draft, carried_quotes: disk.carried_quotes, covenant_carried: disk.covenant_carried, ..*went.draft };
                                match d.write(&self.data, &a) {
                                    Ok(()) => self.roster_kept = Some(d),
                                    Err(e) => self.fail(crate::actions::Refusal::named(e)),
                                }
                            }
                        }
                        self.toast.say(crate::lang::t(if sent.calls.is_some() { Key::RosterSentCalldata } else { Key::LampAnchored }));
                        self.roster.shown = None;
                        crate::panel::forget_pool(&mut self.panel);
                        self.receipt(what, sent);
                        crate::desk_trace::mark(galeed::marks::Feature::G2);
                    }
                    _ => {
                        self.roster.roster_sent = None;
                        self.fail(crate::actions::Refusal::named(step.says.clone()));
                    }
                }
                return;
            }
            SignedKind::Succeed | SignedKind::Engage | SignedKind::ComplaintAnchor | SignedKind::ReportSend => {
                match (step.ok, crate::roster::sent_of_line(&hash)) {
                    (true, Some(sent)) => {
                        let (word, fid) = match what {
                            SignedKind::Succeed => (Key::LampAnchored, galeed::marks::Feature::G5),
                            SignedKind::Engage => (Key::PanelEngaged, galeed::marks::Feature::G11),
                            SignedKind::ComplaintAnchor => (Key::ComplaintsAnchoredToast, galeed::marks::Feature::G10),
                            SignedKind::ReportSend => (Key::SeatreportSent, galeed::marks::Feature::G12),
                            _ => (Key::PanelEngaged, galeed::marks::Feature::G11),
                        };
                        let left = what == SignedKind::Succeed && self.left_undone(&sent.face);
                        let not_on = if what == SignedKind::Engage { crate::panel::not_engaged_on(&sent.face) } else { Vec::new() };
                        match crate::moves::owed_in(&sent.face) {
                            owed if what == SignedKind::Succeed && !owed.is_empty() => self.toast.say(crate::lang::fill1(Key::RotateOwedOn, &self.chain_words(&owed))),
                            _ if left => {}
                            _ if !not_on.is_empty() => self.toast.say_alert(crate::lang::fill1(Key::PanelNotEngagedOn, &self.chain_words(&not_on)), ""),
                            _ => self.toast.say(crate::lang::t(if sent.calls.is_some() { Key::RosterSentCalldata } else { word })),
                        }
                        if what == SignedKind::Succeed {
                            self.tenure.form = crate::tenure::SucceedForm::default();
                        }
                        if what == SignedKind::Engage {
                            crate::panel::forget_pool(&mut self.panel);
                        }
                        self.receipt(what, sent);
                        crate::desk_trace::mark(fid);
                    }
                    _ => self.fail(crate::actions::Refusal::named(step.says.clone())),
                }
                return;
            }
            SignedKind::CovenantPublish => {
                match (step.ok, crate::roster::sent_of_line(&hash)) {
                    (true, Some(sent)) => {
                        if let (None, Some(went), Some(a)) = (&sent.calls, self.roster.covenant_sent.take(), self.account()) {
                            let _turn = crate::kept::changing();
                            self.roster.version_typed = None;
                            if went.stands(&crate::roster::Draft::read(&self.data, &a)) {
                                let mut d = went.draft;
                                match d.write(&self.data, &a) {
                                    Ok(()) => {
                                        if let Some(hand) = self.roster.draft.as_mut() {
                                            hand.terms_draft.version = d.terms_draft.version;
                                        }
                                        self.roster_kept = Some(*d)
                                    }
                                    Err(e) => self.fail(crate::actions::Refusal::named(e)),
                                }
                            }
                        }
                        self.toast.say(crate::lang::t(if sent.calls.is_some() { Key::RosterSentCalldata } else { Key::GstudioCovenantSent }));
                        self.receipt(what, sent);
                        crate::desk_trace::mark(galeed::marks::Feature::G2);
                    }
                    _ => {
                        self.roster.covenant_sent = None;
                        self.fail(crate::actions::Refusal::named(step.says.clone()));
                    }
                }
                return;
            }
            SignedKind::CardPublish => {
                match (step.ok, crate::roster::sent_of_line(&hash)) {
                    (true, Some(sent)) => {
                        self.toast.say(crate::lang::t(if sent.calls.is_some() { Key::RosterSentCalldata } else { Key::GuildCardSent }));
                        self.receipt(what, sent);
                        crate::desk_trace::mark(galeed::marks::Feature::G2);
                    }
                    _ => self.fail(crate::actions::Refusal::named(step.says.clone())),
                }
                return;
            }
            SignedKind::RosterStatus => {
                match (step.ok, crate::roster::sent_of_line(&hash)) {
                    (true, Some(sent)) => {
                        self.toast.say(crate::lang::t(if sent.calls.is_some() { Key::RosterSentCalldata } else { Key::LampAnchored }));
                        self.receipt(what, sent);
                        crate::desk_trace::mark(galeed::marks::Feature::G4);
                    }
                    _ => self.fail(crate::actions::Refusal::named(step.says.clone())),
                }
                return;
            }
            SignedKind::AcceptSeat => {
                if step.ok {
                    self.toast.say(crate::lang::t(Key::DoneAccepted));
                    if let Some((case, seat)) = self.accepting.clone().filter(|(c, n)| !self.seats.iter().any(|x| x.case_id == *c && x.seat == *n && x.accepted > 0)) {
                        self.accept_sent.push((case, seat, step.says.clone()));
                    }
                } else if let Some((crate::publish::R_COVENANT_BEHIND, pointer)) = step.says.split_once(crate::lang::DETAIL_JOIN).filter(|_| !self.accept_auto) {
                    self.copy_behind = Some(pointer.to_string());
                } else {
                    let why = crate::actions::Refusal::named(step.says.clone());
                    match self.accepting.clone() {
                        Some((case, seat)) => self.accept_failed(case, seat, why),
                        None => self.fail(why),
                    }
                }
                self.accepting = None;
                return;
            }
            SignedKind::MintAmanah => 0,
            SignedKind::Anchor(crate::work::AnchorFor::Dispatch) => {
                self.dispatch_steps.state[2] = if step.ok { StepState::Done } else { StepState::Failed };
                self.dispatch_steps.note[2] = if step.ok { step.entry_id.clone() } else { step.says.clone() };
                if step.ok {
                    self.anchors = anchors;
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::Anchor(crate::work::AnchorFor::Studio) => 1,
            SignedKind::Doc => 2,
            SignedKind::Register => 3,
        };
        self.pipeline.state[at] = if step.ok { StepState::Done } else { StepState::Failed };
        self.pipeline.note[at] = if step.ok { step.entry_id.clone() } else { step.says.clone() };
        if step.ok {
            match what {
            SignedKind::RuleSeat => {
                if step.ok {
                    self.toast.say(crate::lang::t(Key::VerdictRuled));
                    self.drop_top(Page::Verdicts);
                } else {
                    let got = crate::verdict::classify(&hash, &step.says, false);
                    self.fail(crate::actions::Refusal::named(crate::verdict::unsent_said(&got)));
                    self.refused_rule = Some(got);
                }
                return;
            }
            SignedKind::SetStatus => {
                if step.ok {
                    self.read_status();
                    self.toast.say(crate::lang::t(Key::StatusSent));
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::ResignSeat => {
                if step.ok {
                    self.toast.say(crate::lang::t(if self.resign_declines() { Key::ResignRefused } else { Key::ResignSent }));
                    let id = step.entry_id.clone();
                    if !id.is_empty() && !self.exited.contains(&id) {
                        self.exited.push(id);
                    }
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::AdvanceSeat => {
                if step.ok {
                    self.stamp_read = Some((self.stamp_before.clone(), hash.clone()));
                    self.toast.say(crate::lang::t(Key::WalletSent));
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::ExitNote => {
                if step.ok {
                    self.exit_note.clear();
                    self.exited.clear();
                    self.toast.say(crate::lang::t(Key::ExitNoteSent));
                } else {
                    self.fail(crate::actions::Refusal::named(step.says.clone()));
                }
                return;
            }
            SignedKind::AcceptSeat => {}
                SignedKind::RotateKey | SignedKind::Accede | SignedKind::Request | SignedKind::DocRepublish | SignedKind::SetPayout | SignedKind::Withdraw | SignedKind::SplitRelease | SignedKind::JoinGuild(_) | SignedKind::LeaveGuild | SignedKind::ReferralDeclare | SignedKind::ReferralClient | SignedKind::ReferralPublish | SignedKind::ReferralClientPublish | SignedKind::DuesPublish | SignedKind::SignNote | SignedKind::DispatchEntry | SignedKind::RosterPublish | SignedKind::CovenantPublish | SignedKind::CardPublish | SignedKind::BindKey | SignedKind::OpenSealed | SignedKind::ClearDelegation | SignedKind::RouterDeploy | SignedKind::Sweep | SignedKind::WriteSuccession | SignedKind::RosterStatus | SignedKind::Succeed | SignedKind::Engage | SignedKind::ComplaintAnchor | SignedKind::ReportSend | SignedKind::CompanyExecute | SignedKind::Resend | SignedKind::Bridge | SignedKind::BridgeBack | SignedKind::EthSend => {}
                SignedKind::MintAmanah => {
                    self.pipeline.entry_id = step.entry_id.clone();
                    self.offline_line();
                }
                SignedKind::Anchor(_) => self.anchors = anchors,
                SignedKind::Doc => {
                    self.doc_bytes = doc;
                    self.pipeline.amanah_hash = hash;
                }
                SignedKind::Register => {
                    self.pipeline.amanah_hash = hash;
                    if let (Some(went), Some(a)) = (self.pipeline.minted_from.clone(), self.account()) {
                        let _turn = crate::kept::changing();
                        if went.stands(&crate::amanah::Draft::read(&self.data, &a)) {
                            if let Err(e) = went.draft.write(&self.data, &a) {
                                self.fail(crate::actions::Refusal::named(e));
                            }
                        }
                    }
                    self.drop_draft();
                    self.read_studio();
                    self.toast.say(crate::lang::t(Key::DonePublishedAmanah));
                }
                SignedKind::Annotate => {}
            }
        } else {
            self.fail(crate::actions::Refusal::named(step.says));
        }
    }
}

impl Shell {
    pub fn publish_step(&mut self, i: usize, draft: &crate::amanah::Draft) -> crate::work::Signing {
        use crate::work::Signing;
        match i {
            0 => {
                self.pipeline.minted = Some(Box::new(draft.clone()));
                let disk = self.account().and_then(|a| crate::amanah::Draft::read(&self.data, &a));
                self.pipeline.minted_from = Some(crate::kept::Sent { draft: Box::new(draft.clone()), disk });
                Signing::MintAmanah { wire: self.line_first(), draft: Box::new(draft.clone()) }
            }
            1 => Signing::Anchor { wire: self.line_first(), entry_id: self.pipeline.entry_id.clone(), from: crate::work::AnchorFor::Studio },
            2 => Signing::Doc {
                wire: self.line_first(),
                draft: self.pipeline.minted.clone().unwrap_or_else(|| Box::new(draft.clone())),
                card: self.card.clone(),
                entry_id: self.pipeline.entry_id.clone(),
                anchors: self.anchors.clone(),
            },
            _ => Signing::Register { wire: self.line_first(), doc: self.doc_bytes.clone() },
        }
    }

    pub fn publish_all(&mut self, signer: &crate::account::Signer, draft: &crate::amanah::Draft) -> (Vec<(usize, bool, String)>, Vec<(u64, crate::moves::Carried)>) {
        use crate::work::{Done, Job, Outcome};
        let _press = crate::exit::press();
        let mut out = Vec::new();
        let mut carried: Vec<(u64, crate::moves::Carried)> = Vec::new();
        while let Some(i) = self.pipeline.next() {
            let what = self.publish_step(i, draft);
            self.pipeline.state[i] = crate::amanah::StepState::Running;
            match crate::work::run(Job::Signed { data: self.data.clone(), signer: signer.clone(), what }) {
                Done::Ok(o) => {
                    self.after(&o);
                    let Outcome::Signed { what, step, anchors, doc, hash, followed, .. } = o else { break };
                    let (went, says) = (step.ok, step.says.clone());
                    crate::moves::join_carried(&mut carried, followed);
                    self.signed(what, step, anchors, doc, hash);
                    out.push((i, went, says));
                    if !went {
                        break;
                    }
                }
                Done::Refused(r) => {
                    self.pipeline.state[i] = crate::amanah::StepState::Failed;
                    out.push((i, false, r.name()));
                    break;
                }
                Done::Broke(why) => {
                    self.pipeline.state[i] = crate::amanah::StepState::Failed;
                    out.push((i, false, why));
                    break;
                }
            }
        }
        (out, carried)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reread {
    Ledger,
    Roster,
    Card,
    Status,
    Seats,
    Office,
}

pub fn rereads(what: crate::work::SignedKind) -> &'static [Reread] {
    use crate::work::{AnchorFor, SignedKind as K};
    match what {
        K::Succeed => &[Reread::Roster, Reread::Office],
        K::RosterPublish | K::CovenantPublish | K::RosterStatus | K::ReferralPublish | K::ReferralClientPublish | K::DuesPublish => &[Reread::Roster],
        K::CardPublish => &[Reread::Card, Reread::Roster],
        K::SetStatus => &[Reread::Status],
        K::SetPayout | K::Withdraw | K::SplitRelease | K::AcceptSeat | K::AdvanceSeat => &[Reread::Seats],
        K::RotateKey | K::Accede => &[Reread::Ledger, Reread::Office],
        K::RuleSeat | K::ResignSeat => &[Reread::Ledger, Reread::Seats],
        K::Annotate
        | K::ExitNote
        | K::BindKey
        | K::WriteSuccession
        | K::JoinGuild(_)
        | K::LeaveGuild
        | K::ReferralDeclare
        | K::ReferralClient
        | K::DispatchEntry
        | K::MintAmanah
        | K::Anchor(AnchorFor::Dispatch | AnchorFor::Studio)
        | K::ComplaintAnchor
        | K::Resend => &[Reread::Ledger],
        K::SignNote | K::Request | K::OpenSealed | K::ClearDelegation | K::RouterDeploy | K::Sweep | K::EthSend | K::Engage | K::ReportSend | K::CompanyExecute | K::Doc | K::Register | K::DocRepublish | K::Bridge | K::BridgeBack => &[],
    }
}

impl Reread {
    pub fn first_read(self) -> crate::desk_task::Read {
        match self {
            Reread::Ledger => crate::desk_task::Read::Ledger,
            Reread::Roster => crate::state::READ_ROSTER,
            Reread::Card => crate::desk_task::Read::GuildCard,
            Reread::Status => crate::desk_task::Read::SeatStatus,
            Reread::Seats => crate::deskcore::cases::READ_CHAIN,
            Reread::Office => crate::desk_task::Read::MovedOn,
        }
    }
}

impl Shell {
    pub(crate) fn read_again(&mut self, r: Reread) {
        match r {
            Reread::Ledger => self.read_ledger(),
            Reread::Roster => self.read_roster_history(false),
            Reread::Card => self.read_guild_card(),
            Reread::Status => self.read_status(),
            Reread::Seats => self.wallet_refresh(None, false),
            Reread::Office => self.read_office(None),
        }
    }
}

#[cfg(test)]
mod landed_save_tests {
    use super::*;

    fn land(s: &mut Shell) {
        let line = galeed::json::canonical_text(&galeed::json::Value::Obj(vec![(galeed_cli::names::K_OK.to_string(), galeed::json::Value::Obj(vec![]))]));
        s.signed(crate::work::SignedKind::CovenantPublish, crate::publish::Step { ok: true, says: String::new(), entry_id: String::new() }, Vec::new(), Vec::new(), line);
    }

    #[test]
    fn a_landed_covenant_keeps_the_draft_that_went_out_only_where_nothing_was_saved_since() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[7u8; 16], "guild");
        let mut s = Shell::new(d.clone());
        s.seat = SEATS[1];
        s.seat_key = Some(me);
        let g = s.account().expect("the guild's account");
        let draft = |p: &str| crate::roster::Draft { protocols: p.to_string(), ..crate::roster::Draft::default() };
        let read = || crate::roster::Draft::read(&d, &g).map(|x| x.protocols);
        let mut kept = draft("before");
        kept.write(&d, &g).expect("written");
        s.roster.covenant_sent = Some(crate::kept::Sent { draft: Box::new(draft("went out")), disk: crate::roster::Draft::read(&d, &g) });
        land(&mut s);
        assert_eq!(read(), Some("went out".to_string()), "其间没存:发出的那份即存档");

        s.roster.covenant_sent = Some(crate::kept::Sent { draft: Box::new(draft("second out")), disk: crate::roster::Draft::read(&d, &g) });
        let mut later = draft("saved while waiting");
        later.write(&d, &g).expect("written");
        land(&mut s);
        assert_eq!(read(), Some("saved while waiting".to_string()), "等回执时另存的不被发出时的快照盖掉");
    }
}

#[cfg(test)]
mod carry_landing_tests {
    #[test]
    fn a_carry_landing_stopped_or_done_asks_the_window_to_read_the_settings_again() {
        let _turn = crate::desk_port::bench::turn();
        for ok in [true, false] {
            let mut s = crate::state::Shell::new(std::path::PathBuf::from("/nonexistent/galeed-carry-landing"));
            assert!(!s.settings_moved);
            let d = crate::work::DeskDone { what: crate::work::DeskWhat::Carry, ok, says: String::new(), gate: None, files: Vec::new(), note: None, reread: None };
            s.after(&crate::work::Outcome::Desk(d));
            assert!(s.settings_moved, "ok {ok}");
        }
    }
}
