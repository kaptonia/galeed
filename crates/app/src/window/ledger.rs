use super::*;
use super::ledger_acts::{anchor_rows, detail_acts, DetailActs, DATE_W};

pub(super) use crate::shell::SendNow;

impl Win {
    pub(super) fn ensure_rows(&mut self, now: f64) {
        if self.rows_askable() {
            self.auto(Action::ReadLedger, now);
        }
    }

    pub(super) fn rows_askable(&self) -> bool {
        !self.shell.rows_current() && self.shell.home.is_some() && !self.shell.tasks.attempted(crate::task::Kind::Ledger)
    }

    pub(super) fn ledger_acts(&mut self, ui: &mut egui::Ui, now: f64) {
        self.ensure_rows(now);
        let items = [menu::Item::Row(menu::Row { label: t(Key::U3AnnotateGo), disabled: !crate::ledgerx::may_annotate(&self.shell), ..Default::default() })];
        if let Some(i) = menu::menu_key(ui, "ledger-more", t(Key::NavMore), false, 190.0, &items) {
            let _ = i;
            self.annotate_open(String::new());
        }
    }

    pub(super) fn ledger_page(&mut self, ui: &mut egui::Ui, now: f64) {
        let _chain_now = self.shell.chain_now();
        self.ensure_rows(now);
        let rows: Vec<crate::ledgerx::Row> = self.shell.rows.as_ref().map(|(r, _)| r.clone()).unwrap_or_default();
        stagger(ui, 0, |ui| self.audit_strip(ui, now));
        let read = self.shell.rows.is_some();
        let mut query = self.ux.search.get("ledger").cloned().unwrap_or_default();
        let mut range = self.ux.range.get("ledger").cloned().unwrap_or_default();
        let today = (self.shell.clock)();
        stagger(ui, 1, |ui| search_row(ui, "ledger", &mut query, t(Key::SearchLedger), &mut range, today));
        let hide = self.shell.settings.hide_local_deletions;
        let shown: Vec<&crate::ledgerx::Row> = rows
            .iter()
            .filter(|r| !(hide && r.lamp.local()))
            .filter(|r| match self.ux.u3.led_filter {
                1 => !r.lamp.confirmed(),
                _ => true,
            })
            .filter(|row| {
                let (tag, summary, _) = row_face(&rows, row);
                matches(&query, &[&seq_label(row.seq), tag, &summary, &row.id])
            })
            .filter(|row| crate::when::within(row.anchored_at, &range.0, &range.1))
            .collect();
        let mut open: Option<String> = None;
        let offer = if read { self.shell.set_up() } else { None };
        let set_up_here = offer.is_some();
        let marked: Option<String> = match offer {
            Some(crate::shell::SetUp::Fetch) => self.shell.unfetched.as_ref().map(super::watch::mark_title),
            Some(crate::shell::SetUp::Create) | None => None,
        };
        let (mut set_up, mut fetch) = (false, false);
        stagger(ui, 2, |ui| {
            let create = || key::Key::new(t(Key::WizGenesisTitle), Role::Primary);
            let fetch_key = || key::Key::new(t(Key::DoFetchLedger), Role::Primary);
            let empty = if !read {
                t(Key::WbNotRead)
            } else if rows.is_empty() {
                t(Key::WbRecentNone)
            } else if !query.trim().is_empty() || !range.0.is_empty() || !range.1.is_empty() {
                t(Key::SearchNone)
            } else {
                t(Key::U3NoneOfThisKind)
            };
            if set_up_here && shown.is_empty() {
                match &marked {
                    Some(title) => card::form(ui, |ui, f| fetch = f.act(ui, title, "", fetch_key()).clicked()),
                    None => card::form(ui, |ui, f| set_up = f.act(ui, empty, "", create()).clicked()),
                }
                return;
            }
            let cols = [table::SEQ, table::TYPE, table::col("", table::Col::Fr(1.0)), table::col("", table::Col::Px(DATE_W)), table::MARK];
            let trs: Vec<table::Row> = shown
                .iter()
                .map(|r| {
                    let (tag, summary, struck) = row_face(&rows, r);
                    table::Row {
                        cells: vec![table::Cell::Seq(r.seq), table::Cell::Tag(tag.to_string()), table::Cell::Text(summary), table::Cell::Mono(first_anchor_say(r.anchored_at)), table::Cell::Mark(lamp_mark(r.lamp))],
                        click: true,
                        gone: struck,
                        on: false,
                    }
                })
                .collect();
            if let Some(i) = table::table_known(ui, "ledger", table::Spec::new(&cols, motion::key_of(&(self.shell.rows_gen, trs.len(), self.ux.u3.led_filter, &query, &range.0, &range.1))).empty(empty), trs.len(), |i| trs[i].clone(), &|i| motion::key_of(&shown[i].id)).clicked {
                open = shown.get(i).map(|r| r.id.clone());
            }
            if set_up_here {
                ui.add_space(tk::CARD_GAP);
                match &marked {
                    Some(title) => card::form(ui, |ui, f| fetch = f.act(ui, title, "", fetch_key()).clicked()),
                    None => card::form(ui, |ui, f| set_up = f.act(ui, t(Key::AuRoot), "", create()).clicked()),
                }
            }
        });
        if set_up {
            self.wizard_open(crate::nav::Step::Genesis);
        }
        if fetch {
            self.go(Place::Settings(Section::Data), now);
        }
        self.ux.search.insert("ledger", query);
        self.ux.range.insert("ledger", range);
        if let Some(id) = open {
            self.push(Route::Entry(id), now);
        }
    }

    pub(super) fn own_audit_said(&self, label: &str) -> (String, bool) {
        match self.shell.ledger_verdict() {
            Some(crate::shell::Verdict::HandedOn(_)) => (t(Key::V2HandedOn).to_string(), true),
            _ if label == galeed::tokens::Label::Complete.as_str() && !crate::own::silent(&self.shell).is_empty() => (fill1(Key::NodesSilentOf, &crate::own::silent(&self.shell).join(t(Key::ListJoin))), false),
            _ => (label_human(label), false),
        }
    }

    fn audit_strip(&mut self, ui: &mut egui::Ui, now: f64) {
        let unread = self.audit_unread();
        use crate::shell::Verdict;
        let verdict = self.shell.ledger_verdict();
        let (m, state) = match verdict {
            Some(Verdict::HandedOn(_)) => (Mark::Ok, t(Key::V2HandedOn)),
            Some(Verdict::Normal) if !crate::own::silent(&self.shell).is_empty() => (Mark::Warn, t(Key::ReadShort)),
            Some(Verdict::Normal) => (Mark::Ok, t(Key::V2Normal)),
            Some(Verdict::Abnormal) => (Mark::Bad, t(Key::V2Abnormal)),
            None if unread.is_some() => (Mark::Bad, t(Key::SetNotRead)),
            None if self.shell.settings.chain_id().is_none() || self.shell.settings.registry().is_none() || self.shell.endpoints.is_empty() => (Mark::Warn, t(Key::U3AuditChipNoNetwork)),
            None => (Mark::Todo, t(Key::U3AuditChipNever)),
        };
        let total = match verdict {
            Some(Verdict::HandedOn(n)) => fill1(Key::V2HandedLater, &n.to_string()),
            Some(Verdict::Normal | Verdict::Abnormal) | None => self.shell.rows.as_ref().map(|(r, _)| fill1(Key::U3EntriesTotal, &r.len().to_string())).unwrap_or_default(),
        };
        let root_anchored = self.shell.rows.as_ref().and_then(|(r, _)| crate::ledgerx::root_anchored(r));
        let sendable = !self.unanchored_now().is_empty();
        let ready = self.send_all_ready();
        let stuck = self.shell.stuck.clone();
        let bump = stuck.as_ref().filter(|s| matches!(s.offer, crate::task::Offer::Resend { .. } | crate::task::Offer::Unheld { .. })).and_then(|s| s.txs.last().cloned());
        let spent = stuck.as_ref().is_some_and(|s| s.offer == crate::task::Offer::Spent);
        let unheld = stuck.as_ref().is_some_and(|s| matches!(s.offer, crate::task::Offer::Unheld { .. }));
        let unpriced = stuck.as_ref().and_then(|s| s.unpriced).map(unpriced_key);
        let audit = self.shell.audit.clone();
        let summary = audit.as_ref().map(|a| if m == Mark::Ok && a.label == galeed::tokens::Label::Complete.as_str() && matches!(verdict, Some(Verdict::Normal)) { crate::own::lone_in(a).beside(&label_human(&a.label)) } else { self.own_audit_said(&a.label).0 }).or_else(|| unread.clone()).unwrap_or_else(|| t(Key::U3AuditChipNever).to_string());
        let check = audit.as_ref().map(|a| (self.audit_body(a), self.audit_details(ui, a)));
        let (mut send_all, mut bump_open, mut copied) = (false, false, None);
        card::form(ui, |ui, f| {
            send_all = f.summary(ui, Glyph::Queue, card::Tint::Blue, t(Key::WbAudit), Some((m, state)), &total, |ui| sendable && key::key(ui, t(Key::U3SendAll), Role::Secondary, ready).clicked());
            if root_anchored == Some(false) {
                let _ = f.info(ui, t(Key::AuRoot), card::Show::Mark(Mark::Bad, t(Key::U3RootUnanchored)));
            }
            if bump.is_some() {
                let k = key::Key::new(t(if unheld { Key::U3ResendKey } else { Key::U3BumpKey }), Role::Secondary);
                bump_open = f.act(ui, t(Key::U3LastSend), if unheld { t(Key::U3Unheld) } else { "" }, k).clicked();
            } else if spent {
                let _ = f.info(ui, t(Key::U3LastSend), card::Show::Text(&fill1(Key::U3BumpSpent, &crate::queue::RESENDS_MAX.to_string())));
            } else if let Some(k) = unpriced {
                let _ = f.info(ui, t(Key::U3LastSend), card::Show::Text(t(k)));
            } else {
                copied = self.last_batch_rows(ui, f);
            }
            copied = copied.take().or(f
                .fold_held(ui, "ledger-check", t(Key::PageAudit), &summary, &mut self.ux.u3.audit_open, |ui, f| match &check {
                    Some((rows, (details, widest))) => {
                        f.free(ui, |ui| states::checks(ui, rows, true));
                        f.detail_rows(ui, "ledger-check-details", details, *widest)
                    }
                    None => {
                        f.note(ui, unread.as_deref().unwrap_or(t(Key::U3AuditNeverHint)));
                        None
                    }
                })
                .flatten());
        });
        tell_copied(ui.ctx(), copied);
        if let (true, Some(tx)) = (bump_open, bump) {
            self.u3_open_confirm(U3Confirm::Bump { tx });
        }
        if send_all {
            self.send_all_unanchored(now);
        }
    }

    pub(super) fn unanchored_now(&self) -> Vec<(String, bool)> {
        self.shell.rows.as_ref().map(|(r, _)| crate::ledgerx::unanchored(&r.iter().collect::<Vec<_>>()).1).unwrap_or_default()
    }

    pub(super) fn send_now(&self) -> SendNow {
        self.shell.send_now()
    }

    pub(super) fn send_all_ready(&self) -> bool {
        self.unanchored_now().iter().any(|(_, fresh)| *fresh) || matches!(self.send_now(), SendNow::Can(_))
    }

    pub(super) fn send_waits(&self) -> Option<&'static str> {
        match self.send_now() {
            SendNow::Reading => Some(t(Key::SendableReading)),
            SendNow::Out => Some(t(Key::SendWaitOut)),
            SendNow::Can(_) | SendNow::Nothing => None,
        }
    }

    pub(super) fn send_all_unanchored(&mut self, now: f64) {
        for (id, fresh) in self.unanchored_now() {
            if fresh {
                self.act(Action::QueueEntry { id }, now);
            }
        }
        let count = crate::onchain::batch_count_here(&self.shell);
        if count > 0 {
            self.u3_open_confirm(U3Confirm::Send { count });
        } else if let Some(w) = self.send_waits() {
            self.toasts.say(w.to_string(), Tone::Note, now);
        }
    }

    pub(super) fn send_this(&mut self, own: String, now: f64) {
        self.card_for(own);
        if self.ux.u3.confirm.is_none() {
            if let Some(w) = self.send_waits() {
                self.toasts.say(w.to_string(), Tone::Note, now);
            }
        }
    }

    fn audit_details(&self, ui: &egui::Ui, a: &crate::shell::AuditRead) -> (Vec<(&'static str, card::Detail)>, f32) {
        use galeed::tokens::Key as T;
        let items = crate::auditx::items(&a.report);
        let said = |tok: T| items.iter().find(|i| i.key == tok.as_str()).map(|i| i.said.clone()).filter(|x| !x.is_empty());
        let rows = self.shell.rows.as_ref().map(|(r, _)| r.as_slice()).unwrap_or(&[]);
        let mut out: Vec<(&'static str, card::Detail)> = vec![(t(Key::AuditLabel), card::Detail::Text(if a.label == galeed::tokens::Label::Complete.as_str() && !crate::own::silent_in(a).is_empty() { t(Key::ReadShort).to_string() } else { label_human(&a.label) }))];
        if let Some(head) = rows.first() {
            out.push((t(Key::AuHead), card::Detail::Mono(head.id.clone())));
        }
        if let Some(root) = said(T::Root).or_else(|| rows.last().map(|r| r.id.clone())) {
            out.push((t(Key::AuRootEntry), card::Detail::Mono(root)));
        }
        if let Some(basis) = said(T::Basis) {
            out.push((t(Key::AuBasis), card::Detail::Mono(basis)));
        }
        out.push((t(Key::LedgerEntries), card::Detail::Text(said(T::Entries).unwrap_or_else(|| a.entries.to_string()))));
        let ago = (self.ux.now - a.at).max(0.0) as u64;
        out.push((t(Key::AuLastRun), card::Detail::Text(crate::when::when((self.shell.clock)().saturating_sub(ago)))));
        let widest = out
            .iter()
            .flat_map(|(k, _)| [Some(*k), crate::lang::twin(k)])
            .flatten()
            .map(|k| paint::galley(ui, k, Type::Note, c(C::Ink)).size().x)
            .fold(0.0, f32::max);
        (out, widest)
    }

    fn audit_body(&self, a: &crate::shell::AuditRead) -> Vec<(Mark, String, Option<String>)> {
        use galeed::tokens::Key as T;
        let items = crate::auditx::items(&a.report);
        let lists: [(T, Key, bool); 8] = [
            (T::Anchored, Key::LampAnchored, true),
            (T::Missing, Key::U3AuMissing, false),
            (T::Findings, Key::U3AuFindings, false),
            (T::Excluded, Key::U3AuExcluded, false),
            (T::UnknownType, Key::U3AuUnknownType, false),
            (T::Malformed, Key::U3AuMalformed, false),
            (T::Unproven, Key::U3AuUnproven, false),
            (T::Void, Key::U3AuVoid, false),
        ];
        let rows: Vec<(Mark, String, Option<String>)> = lists
            .iter()
            .map(|(tok, k, good)| {
                let n = items.iter().find(|i| i.key == tok.as_str()).and_then(|i| i.count);
                let n = if matches!(tok, T::UnknownType) { n.map(|_| crate::audit::unknown_types(&a.report).1.iter().map(|(_, c)| *c).sum::<usize>()) } else { n };
                let m = match (n, good) {
                    (None, _) => Mark::Todo,
                    (Some(0), true) => Mark::Todo,
                    (Some(_), true) => Mark::Ok,
                    (Some(0), false) => Mark::Ok,
                    (Some(_), false) => {
                        if matches!(tok, T::Excluded) {
                            Mark::Warn
                        } else {
                            Mark::Bad
                        }
                    }
                };
                (m, t(*k).to_string(), Some(n.map(|x| x.to_string()).unwrap_or_else(|| t(Key::None_).to_string())))
            })
            .collect();
        let mut rows = rows;
        let (outside, retired) = crate::audit::discarded_split(&a.report);
        let count = |n: Option<usize>| Some(n.map(|x| x.to_string()).unwrap_or_else(|| t(Key::None_).to_string()));
        rows.push((match outside { Some(0) | None => Mark::Ok, Some(_) => Mark::Warn }, t(Key::U3AuDiscarded).to_string(), count(outside)));
        rows.push((Mark::Todo, t(Key::U3AuDiscardedRetired).to_string(), count(retired)));
        if items.iter().find(|i| i.key == T::Excluded.as_str()).and_then(|i| i.count).is_some_and(|n| n > 0) {
            rows.push((Mark::Todo, t(Key::U3AuExcludedHint).to_string(), None));
        }
        for node in crate::own::silent_in(a).into_iter().rev() {
            rows.insert(0, (Mark::Warn, t(Key::NodesSilent).to_string(), Some(node)));
        }
        rows
    }

    pub(super) fn entry_detail(&mut self, ui: &mut egui::Ui, id: &str, now: f64) {
        self.ensure_rows(now);
        let rows_all: Vec<crate::ledgerx::Row> = self.shell.rows.as_ref().map(|(r, _)| r.clone()).unwrap_or_default();
        let Some(row) = rows_all.iter().find(|r| r.id.eq_ignore_ascii_case(id)).cloned() else {
            states::empty(ui, Glyph::Ledger, t(if self.shell.rows.is_some() { Key::DetailGone } else { Key::WbNotRead }));
            return;
        };
        let (tag, summary, struck) = row_face(&rows_all, &row);
        let at = self.shell.remembered.as_ref().map(|r| r.at);
        let confirm: Option<U3Confirm> = None;
        let mut send_this = false;
        let mut queue_it = false;
        let mut annotate = false;
        stagger(ui, 0, |ui| {
            card::hero(ui, &summary, &format!("#{} \u{b7} {tag}", row.seq), struck, &[if struck { card::HeroPill { words: t(Key::V2Deleted).to_string(), tone: PillTone::Grey, live: false } } else { lamp_hero(row.lamp, at) }]);
        });
        stagger(ui, 1, |ui| {
            card::section(ui, t(Key::BasicInfo), "", |ui| {
                card::form(ui, |ui, f| {
                    anchor_rows(ui, f, row.lamp, row.anchored_at, at, (&row.id, &self.shell));
                    let _ = f.info(ui, t(Key::V2RecordNo), card::Show::Mono(&format!("#{}", row.seq)));
                });
            });
        });
        stagger(ui, 2, |ui| crate::window::desk::ledger::entry_text(ui, &self.shell.desk, &row.id, row.lamp.local()));
        let offer = !matches!(
            row.lamp,
            crate::ledgerx::Lamp::Anchored
                | crate::ledgerx::Lamp::Remembered
                | crate::ledgerx::Lamp::RememberedStale
                | crate::ledgerx::Lamp::Included
                | crate::ledgerx::Lamp::Submitted
                | crate::ledgerx::Lamp::Deleted
                | crate::ledgerx::Lamp::LocalDeletion
        );
        let pos = self.shell.queue.items.iter().filter(|q| !q.step.in_flight()).position(|q| q.id == row.id);
        let anchored = row.lamp == crate::ledgerx::Lamp::Anchored;
        let acts = DetailActs {
            chain: offer.then_some(pos.map(|i| i + 1)),
            annotate: !offer && anchored,
            writes: crate::ledgerx::may_annotate(&self.shell),
            verdict: anchored && row.kind.as_str() == galeed::body::JUDGMENT,
            refetch: anchored && row.tx.is_some(),
        };
        stagger(ui, 2, |ui| {
            let hit = detail_acts(ui, &acts);
            if hit.send.is_some() {
                send_this = true;
            }
            queue_it = hit.queue;
            annotate = hit.annotate;
            if hit.verdict {
                crate::window::desk::ledger::export_verdict(ui.ctx(), &mut self.shell.desk, row.id.clone());
            }
            if let (true, Some((_, tx))) = (hit.refetch, row.tx.clone()) {
                crate::window::desk::ledger::refetch_kit(ui.ctx(), &mut self.shell.desk, row.id.clone(), tx);
            }
        });
        stagger(ui, 3, |ui| {
            let mut kv = Vec::new();
            if let Some(w) = row.work.clone() {
                kv.push((t(Key::ContentHash), Val::mono(w)));
            }
            kv.extend([
                (t(Key::DetailPick), Val::mono(row.id.clone())),
                (t(Key::U3RawType), Val::figure(if row.facts.raw_type.is_empty() { row.kind.as_str().to_string() } else { row.facts.raw_type.clone() })),
                (t(Key::U3RawSeq), Val::figure(row.seq.to_string())),
                (t(Key::EntryAuthor), Val::mono(row.author.clone())),
                (t(Key::EntryPrev), row.prev.clone().map(Val::mono).unwrap_or_else(|| Val::text(t(Key::None_)))),
                (t(Key::CanonBytes), Val::figure(row.bytes.to_string())),
            ]);
            if let Some((chain, tx)) = row.tx.clone() {
                kv.push((t(Key::AnchorTx), Val::mono(format!("{chain} \u{b7} {tx}"))));
            }
            details_card(ui, "entry-details", &kv);
        });
        if queue_it {
            self.act(Action::QueueEntry { id: row.id.clone() }, now);
        }
        if annotate {
            self.annotate_open(row.id.clone());
        }
        if let Some(cf) = confirm {
            self.u3_open_confirm(cf);
        }
        if send_this {
            self.send_this(row.id.clone(), now);
        }
    }
}

pub(super) fn unpriced_key(u: crate::task::Unpriced) -> Key {
    match u {
        crate::task::Unpriced::NoNode => Key::U3UnpricedNoNode,
        crate::task::Unpriced::OtherChain => Key::U3UnpricedOtherChain,
        crate::task::Unpriced::Unread => Key::U3UnpricedUnread,
    }
}

#[cfg(test)]
mod unpriced {
    use crate::task::Unpriced;

    #[test]
    fn every_reason_a_batch_is_offered_no_price_is_said() {
        let mut said = Vec::new();
        for u in [Unpriced::NoNode, Unpriced::OtherChain, Unpriced::Unread] {
            let k = super::unpriced_key(u);
            let (_, zh, en) = crate::lang::TABLE.iter().find(|(key, _, _)| *key == k).copied().expect("a sentence");
            assert!(!zh.is_empty() && !en.is_empty(), "{u:?}");
            said.push(k);
        }
        said.dedup();
        assert_eq!(said.len(), 3, "each reason its own sentence");
    }
}
