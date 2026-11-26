use super::*;

impl Win {

    pub(super) fn audit_unread(&self) -> Option<String> {
        if self.shell.audit.is_some() {
            return None;
        }
        self.shell.failed.get(&crate::task::Kind::Audit).map(|f| fill1(Key::SetReadFailedNow, f.human()))
    }

    pub(super) fn queue_page(&mut self, ui: &mut egui::Ui, now: f64) {
        self.ensure_rows(now);
        let items = self.shell.queue.items.clone();
        let rows_all: Vec<crate::ledgerx::Row> = self.shell.rows.as_ref().map(|(r, _)| r.clone()).unwrap_or_default();
        let mut query = self.ux.search.get("queue").cloned().unwrap_or_default();
        let mut open: Option<String> = None;
        let mut confirm: Option<U3Confirm> = None;
        let mut sync = false;
        stagger(ui, 0, |ui| {
            let w = ui.available_width();
            input::search(ui, &mut query, t(Key::SearchQueue), w);
        });
        let shown: Vec<(&crate::queue::Queued, Option<&crate::ledgerx::Row>)> = items
            .iter()
            .map(|q| (q, rows_all.iter().find(|x| x.id == q.id)))
            .filter(|(q, row)| {
                let face = row.map(|x| queued_face(x));
                let seq = row.map(|x| seq_label(x.seq)).unwrap_or_default();
                matches(&query, &[&seq, face.as_ref().map(|f| f.0).unwrap_or(""), face.as_ref().map(|f| f.1.as_str()).unwrap_or(""), &q.id])
            })
            .collect();
        stagger(ui, 1, |ui| {
            let cols = [table::SEQ, table::TYPE, table::col("", table::Col::Fr(1.0)), table::col("", table::Col::Px(96.0)), table::MARK, table::CHEV];
            let row_of = |i: usize| {
                let (q, row) = shown[i];
                let (tag, summary) = row.map(|x| {
                    let f = queued_face(x);
                    (f.0.to_string(), f.1)
                })
                .unwrap_or_else(|| (t(Key::None_).to_string(), t(Key::UnnamedRecord).to_string()));
                let lamp = row.map(|x| x.lamp).unwrap_or(crate::ledgerx::Lamp::Queued);
                table::Row {
                    cells: vec![
                        row.map(|x| table::Cell::Seq(x.seq)).unwrap_or(table::Cell::Empty),
                        table::Cell::Tag(tag),
                        table::Cell::Text(summary),
                        table::Cell::Mono(crate::when::day(q.at)),
                        table::Cell::Mark(lamp_mark(lamp)),
                        table::Cell::Chev,
                    ],
                    click: true,
                    gone: false,
                    on: false,
                }
            };
            let empty = t(if items.is_empty() { Key::U3QueueEmpty } else { Key::SearchNone });
            let generation = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                (self.shell.rows_gen, items.len(), shown.len(), &query).hash(&mut h);
                h.finish()
            };
            if let Some(i) = table::table_with(ui, "queue", table::Spec::new(&cols, generation).empty(empty), shown.len(), row_of).clicked {
                open = shown.get(i).map(|(q, _)| q.id.clone());
            }
        });
        if let Some(chain) = self.shell.resume_blocked {
            states::okline(ui, Mark::Warn, &fill1(Key::QueueResumeNoNode, &chain.to_string()));
        }
        let sent = self.shell.sent.clone();
        if !items.is_empty() || sent.is_some() {
            stagger(ui, 2, |ui| {
                card::card(ui, |ui| {
                    let can = crate::onchain::batch_count(&self.shell);
                    let est = match self.shell.gas {
                        Some((n, g)) if n == can && n > 0 => fill2(Key::U3BatchEstimate, &n.to_string(), &g.to_string()),
                        _ => fill1(Key::U3BatchNoEstimate, &can.to_string()),
                    };
                    kv::kv(ui, &[(t(Key::U3BatchLabel), Val::text(est))]);
                    hint(ui, t(Key::V2PendingNote));
                    ui.add_space(2.0);
                    keys_row(ui, |ui| {
                        if page::Guide::key(ui, t(Key::U3SendAll), can > 0).clicked() {
                            confirm = Some(U3Confirm::Send { count: can });
                        }
                        if key::key(ui, t(Key::NavRefresh), Role::Secondary, true).clicked() {
                            sync = true;
                        }
                    });
                    if let Some(Done::Anchored { tx, confirmed, sent, dropped, chain, .. }) = sent.clone() {
                        paint::rule(ui, tk::S2);
                        kv::kv(ui, &[(t(Key::U3LastSend), Val::Mark(if confirmed { Mark::Ok } else { Mark::Busy }, fill2(Key::U3SentSay, &sent.to_string(), &dropped.to_string())))]);
                        details(ui, "queue-sent", &[(t(Key::SendTx), Val::mono(format!("{chain} \u{b7} {tx}")))]);
                    }
                });
            });
        }
        self.ux.search.insert("queue", query);
        if sync {
            self.refresh_chain(now);
        }
        if let Some(cf) = confirm {
            self.u3_open_confirm(cf);
        }
        if let Some(id) = open {
            self.push(Route::Pending(id), now);
        }
    }

    pub(super) fn pending_detail(&mut self, ui: &mut egui::Ui, id: &str, now: f64) {
        self.ensure_rows(now);
        let items = self.shell.queue.items.clone();
        let Some(q) = items.iter().find(|q| q.id.eq_ignore_ascii_case(id)).cloned() else {
            self.entry_detail(ui, id, now);
            return;
        };
        let rows_all: Vec<crate::ledgerx::Row> = self.shell.rows.as_ref().map(|(r, _)| r.clone()).unwrap_or_default();
        let row = rows_all.iter().find(|x| x.id == q.id).cloned();
        let pos = items.iter().filter(|x| !x.step.in_flight()).position(|x| x.id == q.id);
        let (tag, summary) = row.as_ref().map(|x| {
            let f = queued_face(x);
            (f.0.to_string(), f.1)
        })
        .unwrap_or_else(|| (t(Key::None_).to_string(), t(Key::UnnamedRecord).to_string()));
        let lamp = row.as_ref().map(|x| x.lamp).unwrap_or(crate::ledgerx::Lamp::Queued);
        let at = self.shell.remembered.as_ref().map(|r| r.at);
        let mut confirm = None;
        stagger(ui, 0, |ui| {
            let title = row.as_ref().map(|x| format!("#{} \u{b7} {tag}", x.seq)).unwrap_or_else(|| tag.clone());
            card::hero(ui, &title, &summary, false, &[lamp_hero(lamp, at)]);
        });
        stagger(ui, 1, |ui| {
            kv_section(
                ui,
                t(Key::BasicInfo),
                &[
                    (t(Key::U3Entry), Val::text(summary.clone())),
                    (t(Key::U3QueuedAt), Val::mono(crate::when::when(q.at))),
                    (t(Key::U3SendsWith), Val::text(match pos {
                        Some(k) => fill1(Key::U3FirstN, &(k + 1).to_string()),
                        None => t(Key::U3Submitted).to_string(),
                    })),
                    (t(Key::U4RecordFirstAt), Val::mono(first_anchor_say(row.as_ref().and_then(|r| r.anchored_at)))),
                ],
            );
        });
        if let Some(k) = pos {
            stagger(ui, 2, |ui| {
                if page::Guide::key(ui, t(Key::U3SendNow), true).clicked() {
                    confirm = Some(U3Confirm::Send { count: k + 1 });
                }
            });
        }
        stagger(ui, 3, |ui| details_card(ui, "pending-details", &[(t(Key::DetailPick), Val::mono(q.id.clone()))]));
        if let Some(cf) = confirm {
            self.u3_open_confirm(cf);
        }
    }
}

fn queued_face(x: &crate::ledgerx::Row) -> (&'static str, String) {
    (t(user_kind_key(x.kind)), x.summary.clone())
}
