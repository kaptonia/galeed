use super::*;

impl Win {
    pub(super) fn any_sheet(&self) -> bool {
        let u3 = &self.ux.u3;
        u3.confirm.is_some()
            || u3.form.is_some()
            || self.ux.id_modal.is_some()
            || self.ux.bk.is_some()
            || self.ux.wiz_exit_ask
            || self.ux.cli_sheet
            || self.ux.pass_open
            || self.ux.confirm_genesis
            || self.net_sheet_open()
            || self.ux.dir_sheet.is_some()
            || self.ux.pick_which.is_some()
    }

    pub(super) fn sheets_clear(&mut self) {
        self.ux.pass_open = false;
        self.ux.u3.confirm = None;
        self.ux.u3.send_after_estimate = None;
        self.ux.pick_which = None;
        self.ux.u3.sending = None;
        self.ux.u3.bump_press = None;
        self.ux.u3.form = None;
        self.ux.u3.succeed_confirm = false;
        if self.ux.id_modal.is_some() {
            self.ux.id_close();
        }
        self.ux.confirm_genesis = false;
        self.ux.sheet_shake = None;
        self.ux.bk_clear();
        self.cli_close();
        self.net_sheets_clear();
        self.ux.dir_sheet = None;
        self.ux.dir_waiting = false;
    }

    pub(super) fn layers_clear(&mut self) {
        self.sheets_clear();
        self.ux.wizard = None;
    }

    pub(super) fn id_layer_open(&mut self, m: IdModal) {
        self.sheets_clear();
        if let IdModal::Delete(id) = &m {
            let row = self.shell.identities.clone().unwrap_or_default().find(id).cloned();
            let (seats, troubles) = row.as_ref().map(crate::action::seats_with_entries).unwrap_or_default();
            self.ux.id_delete_ledgers = seats;
            self.shell.faults.extend(troubles);
            self.ux.id_delete_backup = row.as_ref().map(crate::identity::backup_seen);
        }
        self.ux.id_open(m);
    }

    pub(super) fn wizard_open(&mut self, step: crate::nav::Step) {
        self.layers_clear();
        if self.ux.wizard.is_none() {
            self.ux.wiz_from = crate::window::desk_window::came_from((self.shell.settings.role, self.ux.nav.stack, self.ux.nav.place, self.ux.nav.hist.get(&self.ux.nav.stack).cloned()));
            self.ux.wiz_open_seat = false;
        }
        self.ux.wizard = Some(step);
        self.own_wiz_enter(step);
    }

    pub(super) fn wizard_open_seat(&mut self) {
        self.wizard_open(crate::nav::Step::Genesis);
        self.ux.wiz_open_seat = true;
    }

    pub(super) fn wizard_exit_shown(&self) -> bool {
        let identity = self.shell.identities.as_ref().map(|r| !r.rows.is_empty()).unwrap_or(false);
        !self.shell.vault.absent() && identity
    }

    pub(super) fn wizard_exit(&mut self, now: f64) {
        if self.shell.new_words.is_some() {
            self.act(Action::DropFresh, now);
        }
        self.ux.wiz_exit_ask = false;
        self.ux.wizard = None;
        self.ux.confirm_genesis = false;
        if let Some((role, stack, place, hist)) = self.ux.wiz_from.take() {
            if self.shell.settings.role != role && !self.shell.seat_unseated() {
                self.act(Action::SwitchRole { to: role }, now);
            }
            self.ux.nav.stack = stack;
            if let Some(p) = place {
                self.go(p, now);
            }
            if let Some(h) = hist {
                self.ux.nav.hist.insert(stack, h);
            }
        }
    }

    pub(super) fn u3_form_open(&mut self, f: U3Form) {
        self.sheets_clear();
        self.ux.u3.form = Some(f);
    }

    pub(super) fn annotate_open(&mut self, subject: String) {
        self.typed.annotate_subject = subject;
        self.u3_form_open(U3Form::Annotate);
    }

    pub(super) fn u3_open_confirm(&mut self, cf: U3Confirm) {
        self.sheets_clear();
        if let U3Confirm::Send { count } = cf {
            self.ux.u3.send_after_estimate = Some(count);
            self.ux.u3.estimate_from = self.ux.now;
        }
        self.ux.u3.confirm = Some(cf);
    }


    pub(super) fn sheets(&mut self, ctx: &egui::Context, now: f64) {
        self.bk_sheets(ctx, now);
        if self.shell.vault.gate_up() {
            return;
        }
        self.cli_sheet(ctx, now);
        self.pass_sheet(ctx, now);
        self.chain_add_sheet(ctx, now);
        self.dir_sheet(ctx, now);
        self.estimate_due(ctx);
        match self.ux.u3.confirm.clone() {
            Some(U3Confirm::Send { count }) => self.send_sheet(ctx, count, None, now),
            Some(U3Confirm::Bump { tx }) => self.bump_sheet(ctx, &tx, now),
            Some(U3Confirm::NoEstimate { count, why, next, raw }) => self.send_sheet(ctx, count, Some((Key::U3NoEstimateTitle, why, next, raw)), now),
            Some(U3Confirm::NotSent { count, why, next, raw }) => self.send_sheet(ctx, count, Some((Key::LampRefused, why, next, raw)), now),
            None => {}
        }
        match self.ux.u3.form {
            Some(U3Form::Annotate) => self.annotate_sheet(ctx, now),
            None => {}
        }
        self.id_sheets(ctx, now);
        self.genesis_sheet(ctx, now);
        self.pick_which_sheet(ctx);
    }

    fn pick_which_sheet(&mut self, ctx: &egui::Context) {
        let Some(site) = self.ux.pick_which else { return };
        let (mut kind, mut close) = (None, false);
        let out = sheet::show(
            ctx,
            sheet::Spec::new("pick-which", tk::SHEET_W),
            self,
            |ui, _me| sheet::title(ui, t(Key::PickWhich), ""),
            |ui, _me| {
                if page::Page::new().primary(ui, t(Key::PickFile)).1.clicked() {
                    kind = Some(crate::platform::Pick::File);
                }
                if key::key(ui, t(Key::PickFolder), Role::Secondary, true).clicked() {
                    kind = Some(crate::platform::Pick::Folder);
                }
                close = key::key(ui, t(Key::CfBack), Role::Secondary, true).clicked();
            },
        );
        if close || out.esc {
            self.ux.pick_which = None;
        } else if let Some(k) = kind {
            self.ux.pick_which = None;
            ctx.data_mut(|d| d.get_temp_mut_or_default::<PathMail>(path_mail()).asked = Some((site, k)));
        }
    }

    fn estimate_due(&mut self, ctx: &egui::Context) {
        let Some(count) = self.ux.u3.send_after_estimate else { return };
        if !matches!(self.ux.u3.confirm, Some(U3Confirm::Send { .. })) {
            self.ux.u3.send_after_estimate = None;
            return;
        }
        let wait = (tk::MID as f64 + 0.05) - (self.ux.now - self.ux.u3.estimate_from);
        if wait > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
            return;
        }
        match self.ux.u3.follow_audit {
            None if self.shell.queue.submitted().is_empty() && self.shell.queue_uncovered_now() => {
                if self.shell.audit_in_step() {
                    self.shell.catch_up_from_report();
                    self.ux.u3.follow_audit = Some(2);
                } else if matches!(self.note(Action::Audit), Applied::Started(_) | Applied::Refused(_)) {
                    self.ux.u3.follow_audit = Some(0);
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                    return;
                }
            }
            Some(stage @ (0 | 1)) => {
                if self.shell.tasks.in_flight(crate::task::Kind::Audit) {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                    return;
                }
                if self.shell.catch_up_from_report() {
                    self.ux.u3.follow_audit = Some(2);
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                    return;
                }
                if stage == 0 && !self.shell.failed.contains_key(&crate::task::Kind::Audit) && !self.shell.audit_in_step() && matches!(self.note(Action::Audit), Applied::Started(_)) {
                    self.ux.u3.follow_audit = Some(1);
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                    return;
                }
            }
            Some(2) if self.shell.catching_up() => {
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
                return;
            }
            _ => {}
        }
        let followed = self.ux.u3.follow_audit.take().is_some();
        let count = if followed {
            let n = self.shell.sendable_now().max(count);
            if let Some(U3Confirm::Send { count: shown }) = self.ux.u3.confirm.as_mut() {
                *shown = n;
            }
            n
        } else {
            count
        };
        self.ux.u3.send_after_estimate = None;
        let before = self.shell.faults.len();
        match self.note(Action::EstimateGas { count }) {
            Applied::Started(_) | Applied::Refused(_) => self.ux.u3.estimating = Some(count),
            Applied::Trouble(f) => {
                if self.faults_told >= before {
                    self.faults_told = self.shell.faults.len();
                }
                self.ux.u3.confirm = Some(U3Confirm::NoEstimate { count, why: f.human().to_string(), next: f.next().to_string(), raw: f.shown() });
            }
            _ => {}
        }
    }

    pub(super) fn gas_back(&mut self, a: Applied) {
        let asked = self.ux.u3.estimating.take();
        let Applied::Trouble(f) = a else { return };
        let on_sheet = matches!((&self.ux.u3.confirm, asked), (Some(U3Confirm::Send { count }), Some(n)) if *count == n);
        if !on_sheet {
            return;
        }
        let n = self.shell.faults.len();
        if self.faults_told + 1 >= n {
            self.faults_told = n;
        }
        let count = asked.unwrap_or_default();
        self.ux.u3.confirm = Some(U3Confirm::NoEstimate { count, why: f.human().to_string(), next: f.next().to_string(), raw: f.shown() });
    }

    pub(super) fn said_back(&mut self, k: crate::task::Kind, a: Applied, now: f64) {
        use crate::task::Kind;
        match k {
            Kind::Gas => self.gas_back(a),
            _ => {
                self.told(a, None, now);
            }
        }
    }

    fn send_sheet(&mut self, ctx: &egui::Context, count: usize, failed: Option<(Key, String, String, String)>, now: f64) {
        if let Some(stamp) = self.ux.u3.sending {
            let gone = self.shell.gas.map(|(n, _)| n != count).unwrap_or(true);
            let landed = self.shell.tasks.answered_since(crate::task::Kind::Anchor, stamp);
            if gone || landed {
                self.ux.u3.sending = None;
                self.ux.u3.confirm = self.shell.failed.get(&crate::task::Kind::Anchor).filter(|_| landed).map(|f| not_sent(count, f));
                if self.ux.u3.confirm.is_some() {
                    self.ux.u3.follow = None;
                    self.ux.u3.card_step = None;
                }
                return;
            }
        }
        let sending = self.ux.u3.sending.is_some();
        let out = self.shell.tasks.in_flight(crate::task::Kind::Gas);
        let held = self.shell.gas.map(|(n, _)| n == count).unwrap_or(false);
        if !sending && !out && !held && failed.is_none() && self.ux.u3.send_after_estimate.is_none() {
            self.ux.u3.estimating = None;
            self.ux.u3.send_after_estimate = Some(count);
            self.ux.u3.estimate_from = self.ux.now;
        }
        let asking = self.ux.u3.send_after_estimate == Some(count);
        let gas = self.shell.gas.filter(|(n, _)| *n == count && !asking).map(|(_, g)| g);
        let cap_say = self.fee_words(self.shell.gas_lane.as_ref().map(|(c, _)| *c).or(self.shell.settings.chain_id()), self.shell.fees.unwrap_or_else(galeed_chain::send::Fees::fallback).cap_wei());
        let fees_now = self.shell.fees;
        let fees_left = self.shell.fees_left.clone();
        let phase = if sending {
            self.phase_of(crate::task::Kind::Anchor)
        } else if out || asking {
            Phase::Busy { frac: None }
        } else {
            Phase::Idle
        };
        let first = fill1(Key::U3FirstN, &count.to_string());
        let title = match self.card_step() {
            Some((k, n)) => format!("{} {k}/{n}", t(Key::U3SendTitle)),
            None => t(Key::U3SendTitle).to_string(),
        };
        let (mut go, mut close, mut retry) = (false, false, false);
        let step = u64::from(failed.is_some());
        let slide = if failed.is_some() { sheet::Slide::Forward } else { sheet::Slide::Back };
        let out = sheet::show(
            ctx,
            sheet::Spec::new("send", tk::SHEET_W).step(step, slide),
            self,
            |ui, _me| match &failed {
                None => {
                    sheet::title(ui, &title, "");
                    let gas_say = gas.map(|g| g.to_string()).unwrap_or_default();
                    card::form(ui, |ui, f| {
                        let _ = f.info(ui, t(Key::LedgerEntries), card::Show::Text(&first));
                        let _ = f.info(ui, t(Key::U3GasEstimate), if gas.is_some() { card::Show::Mono(&gas_say) } else { card::Show::Empty(t(Key::U3Estimating)) });
                        let _ = f.info(ui, t(Key::U3FeeCap), if gas.is_some() { card::Show::Mono(&cap_say) } else { card::Show::Empty(t(Key::U3Estimating)) });
                    });
                    if let (Some(_), Some(k)) = (gas, crate::chainx::fee_source_line(fees_now.as_ref())) {
                        galeed_ui::callout::callout(ui, t(k));
                    }
                    if gas.is_some() && !fees_left.is_empty() {
                        galeed_ui::callout::callout(ui, &fill1(Key::U3FeeLeftNodes, &fees_left.join(" · ")));
                    }
                }
                Some((title, why, next, raw)) => {
                    sheet::title(ui, t(*title), "");
                    err_call(ui, "no-estimate", why, next, "", "");
                    card::form(ui, |ui, f| {
                        let _ = f.info(ui, t(Key::LedgerEntries), card::Show::Text(&first));
                        if !raw.is_empty() {
                            details_row(ui, f, "no-estimate-details", &[(t(Key::U3NoEstimateWhy), Val::mono(raw.clone()))]);
                        }
                    });
                }
            },
            |ui, me| {
                if failed.is_none() {
                    let busy = t(if sending { Key::U3Sending } else { Key::U3Estimating });
                    go = page::Pen::new().press_long_saying(ui, t(Key::U3SendGo), busy, gas.is_some() && !sending, phase).clicked();
                    close = key::key(ui, t(Key::CfBack), Role::Secondary, !sending).clicked();
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| me.stage_line(ui, crate::task::Kind::Anchor));
                } else {
                    retry = page::Page::new().primary(ui, t(Key::U3Retry)).1.clicked();
                    close = key::key(ui, t(Key::CfBack), Role::Secondary, true).clicked();
                }
            },
        );
        if close || (out.esc && !sending) {
            self.ux.u3.confirm = None;
            self.ux.u3.send_after_estimate = None;
            self.ux.u3.follow = None;
            self.ux.u3.card_step = None;
            return;
        }
        if retry {
            self.ux.u3.confirm = Some(U3Confirm::Send { count });
            self.ux.u3.send_after_estimate = Some(count);
            self.ux.u3.estimate_from = self.ux.now;
        }
        if go {
            self.send_go(count, now);
        }
    }

    pub(super) fn send_go(&mut self, count: usize, now: f64) {
        match self.act(Action::SendBatch { count }, now) {
            Applied::Started(_) => self.ux.u3.sending = Some(self.shell.tasks.landings(crate::task::Kind::Anchor)),
            Applied::Trouble(f) => self.ux.u3.confirm = Some(not_sent(count, &f)),
            _ => self.ux.u3.confirm = None,
        }
    }

    fn bump_sheet(&mut self, ctx: &egui::Context, tx: &str, now: f64) {
        let offer = self.shell.stuck.clone().filter(|s| s.txs.last().map(String::as_str) == Some(tx));
        let Some(stuck) = offer else {
            self.ux.u3.confirm = None;
            self.ux.u3.bump_press = None;
            return;
        };
        let (fees, base_now, unheld) = match stuck.offer {
            crate::task::Offer::Resend { fees, base_now } => (fees, base_now, false),
            crate::task::Offer::Unheld { fees, base_now } => (fees, base_now, true),
            _ => {
                self.ux.u3.confirm = None;
                self.ux.u3.bump_press = None;
                return;
            }
        };
        let entries = self.shell.queue.items.iter().filter(|q| q.step.awaited().is_some_and(|(t, _)| t == stuck.txs)).count();
        let waiting = self.ux.u3.bump_press.is_some();
        let (mut go, mut close) = (false, false);
        let out = sheet::show(
            ctx,
            sheet::Spec::new("bump", tk::SHEET_W),
            self,
            |ui, me| {
                sheet::title(ui, t(if unheld { Key::U3ResendKey } else { Key::U3BumpTitle }), "");
                let at_gas = |per_gas: u64| me.fee_words(Some(stuck.chain), galeed_chain::send::Fees { max_fee: per_gas, ..fees }.at_gas(stuck.sent.gas_limit));
                card::form(ui, |ui, f| {
                    let _ = f.info(ui, t(Key::LedgerEntries), card::Show::Text(&entries.to_string()));
                    if !unheld {
                        let _ = f.info(ui, t(Key::U3BumpOldCap), card::Show::Mono(&at_gas(stuck.sent.max_fee)));
                    }
                    let _ = f.info(ui, t(Key::U3BumpPriceNow), card::Show::Mono(&at_gas(base_now)));
                    let _ = f.info(ui, t(Key::U3BumpNewCap), card::Show::Mono(&me.fee_words(Some(stuck.chain), fees.cap_wei())));
                    details_row(ui, f, "bump-details", &[(t(Key::U3GasEstimate), Val::mono(stuck.sent.gas_limit.to_string())), (t(Key::SendTx), Val::mono(stuck.txs.join("\n")))]);
                });
                if !stuck.left.is_empty() {
                    galeed_ui::callout::callout(ui, &fill1(Key::U3FeeLeftNodes, &stuck.left.iter().map(crate::chainx::said_of).collect::<Vec<_>>().join(" · ")));
                }
            },
            |ui, _me| {
                let phase = if waiting { Phase::Busy { frac: None } } else { Phase::Idle };
                go = page::Pen::new().press_long_saying(ui, t(if unheld { Key::U3ResendKey } else { Key::U3BumpKey }), t(Key::U3BumpWaiting), !waiting, phase).clicked();
                close = key::key(ui, t(Key::CfBack), Role::Secondary, true).clicked();
            },
        );
        if close || out.esc {
            self.ux.u3.confirm = None;
            self.ux.u3.bump_press = None;
            return;
        }
        if go {
            if self.shell.tasks.in_flight(crate::task::Kind::Anchor) {
                self.ux.u3.bump_press = Some((tx.to_string(), fees.max_fee));
            } else {
                self.bump_go(tx.to_string(), fees.max_fee, now);
            }
        }
    }

    pub(super) fn bump_go(&mut self, tx: String, cap: u64, now: f64) {
        let _ = self.act(Action::BumpFee { tx, cap }, now);
        self.ux.u3.confirm = None;
    }

    fn annotate_sheet(&mut self, ctx: &egui::Context, now: f64) {
        let _chain_now = self.shell.chain_now();
        self.ensure_rows(now);
        let rows: Vec<crate::ledgerx::Row> = self.shell.rows.as_ref().map(|(r, _)| r.clone()).unwrap_or_default();
        let read = self.shell.rows.is_some();
        let (mut go, mut close) = (false, false);
        let out = sheet::show(
            ctx,
            sheet::Spec::new("annotate", tk::SHEET_W).shake(self.ux.sheet_shake),
            self,
            |ui, me| {
                sheet::title(ui, t(Key::U3AnnotateTitle), "");
                fields::stack(ui, |ui, st| {
                    st.field(ui, t(Key::AnnotateText), None, None, |ui, _| input::area_words(ui, &mut me.typed.annotate_note, 3, ""));
                    st.field(ui, t(Key::U3AnnotateWhich), None, None, |ui, w| {
                        let faces: Vec<(String, String, String)> = std::iter::once((String::new(), t(Key::LedgerAnnotateNone).to_string(), String::new()))
                            .chain(rows.iter().map(|row| {
                                let (tag, summary, _) = row_face(&rows, row);
                                let at = row.anchored_at.map(crate::when::when).unwrap_or_else(|| t(Key::V2StateLanded).to_string());
                                (seq_label(row.seq), format!("{tag} \u{b7} {summary}"), at)
                            }))
                            .collect();
                        let items: Vec<menu::Item> = faces.iter().map(|(seq, label, at)| menu::Item::Row(menu::Row { lead: seq, label, trail: at, ..Default::default() })).collect();
                        let words = date_words();
                        let spec = pick::Spec {
                            hint: t(Key::SearchLedger),
                            empty: t(Key::SearchNone),
                            w: PICK_WIDE_W,
                            dates: Some(pick::Dates { words: &words, today: today_of((me.shell.clock)()), from_hint: t(Key::DateFrom), to_hint: t(Key::DateTo) }),
                        };
                        let keep = |i: usize, q: &str, from: &str, to: &str| match i.checked_sub(1) {
                            None => matches(q, &[&faces[0].1]),
                            Some(r) => matches(q, &[&faces[i].0, &faces[i].1, &rows[r].id]) && crate::when::within(rows[r].anchored_at, from, to),
                        };
                        let current = rows.iter().position(|r| me.typed.annotate_subject.trim().eq_ignore_ascii_case(&r.id)).map(|r| r + 1);
                        let mut shown = current.map(|i| format!("{} {}", faces[i].0, faces[i].1)).unwrap_or_else(|| if read && me.typed.annotate_subject.trim().is_empty() { faces[0].1.clone() } else { String::new() });
                        let hint = if read { t(Key::U3AnnotatePickHint) } else { t(Key::U3AnnotateNoRows) };
                        let look = fields::Look { icon: Some(Glyph::File), read_only: true, ..Default::default() };
                        let (_, picked) = fields::joined(ui, &mut shown, hint, w, look, Some(|ui: &mut egui::Ui| galeed_ui::formparts::inner_pick(ui, "annotate-pick", t(Key::KitPickOpen), false, true, read, &spec, &items, &keep)));
                        if let Some(i) = picked.flatten() {
                            me.typed.annotate_subject = i.checked_sub(1).map(|r| rows[r].id.clone()).unwrap_or_default();
                        }
                    });
                    galeed_ui::fields::rows(ui, |ui, f| {
                        f.fold(ui, "annotate-more", t(Key::U3MoreOptions), "", |ui, f| {
                            f.panel(ui, |ui| {
                                fields::stack(ui, |ui, st| {
                                    st.field(ui, t(Key::U3AnnotateTyped), None, None, |ui, w| fields::line(ui, &mut me.typed.annotate_subject, t(Key::DetailPickHint), w, fields::Look { mono: true, ..Default::default() }));
                                });
                            });
                        });
                    });
                });
            },
            |ui, me| {
                go = page::Pen::new().press(ui, t(Key::U3AnnotateGo), crate::ledgerx::may_annotate(&me.shell)).clicked();
                close = key::key(ui, t(Key::CfBack), Role::Secondary, true).clicked();
            },
        );
        if close || out.esc {
            self.ux.u3.form = None;
            self.ux.sheet_shake = None;
        } else if go {
            let a = Action::Annotate { subject: self.typed.annotate_subject.clone(), note_md: self.typed.annotate_note.clone() };
            match self.act(a, now) {
                Applied::Annotated(_) => {
                    self.ux.u3.form = None;
                    self.ux.sheet_shake = None;
                    self.typed.annotate_note.clear();
                    self.typed.annotate_subject.clear();
                }
                _ => self.ux.sheet_shake = Some(now),
            }
        }
    }

}

fn not_sent(count: usize, f: &crate::fault::Fault) -> U3Confirm {
    U3Confirm::NotSent { count, why: f.human().to_string(), next: f.next(), raw: f.shown() }
}

fn err_call(ui: &mut egui::Ui, id_salt: &str, what: &str, next: &str, raw_title: &str, raw: &str) {
    const MARK: f32 = 16.0;
    const LINE: f32 = 19.0;
    egui::Frame::new().fill(c(C::BadWash)).corner_radius(tk::Radius::Tag.egui()).inner_margin(egui::Margin::symmetric(12, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (spot, _) = ui.allocate_exact_size(egui::vec2(MARK, LINE), egui::Sense::hover());
            mark::paint_mark(ui.ctx(), ui.painter(), spot.center(), Mark::Bad, MARK);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let room = ui.available_width();
                ui.label(egui::RichText::new(what).font(Type::Strong.font()).color(c(C::BadInk)));
                if !next.is_empty() {
                    let g = paint::wrapped(ui, next, Type::Small.font(), c(C::Ink2), LINE, room);
                    let (r, _) = ui.allocate_exact_size(g.size(), egui::Sense::hover());
                    ui.painter().galley(r.min, g, c(C::Ink2));
                }
                if !raw.is_empty() {
                    ui.add_space(4.0);
                    fold::fold(ui, id_salt, raw_title, |ui| paint::text(ui, raw, Type::MonoSmall, c(C::Ink3)));
                }
            });
        });
    });
}
