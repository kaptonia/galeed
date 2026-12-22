use super::*;

pub(crate) const LEAVING: [Key; 7] = [Key::CfBack, Key::ToastClose, Key::IdDoClose, Key::OldDataBack, Key::WizPrev, Key::WizLater, Key::WizExitGo];

pub(crate) fn leaves(label: &str) -> Option<usize> {
    LEAVING.iter().position(|k| t(*k) == label)
}

pub(super) fn details(ui: &mut egui::Ui, id_salt: &str, rows: &[(&str, Val)]) {
    fold::fold(ui, id_salt, t(Key::SetEvidence), |ui| kv::kv(ui, rows));
}

pub(super) fn kv_section(ui: &mut egui::Ui, title: &str, rows: &[(&str, Val)]) {
    card::section(ui, title, "", |ui| {
        card::card(ui, |ui| kv::kv(ui, rows));
    });
}


impl Win {
    pub(super) fn notify_rows(&mut self, ui: &mut egui::Ui, now: f64) {
        let saved = self.shell.settings.audit_every;
        let said = if saved == 0 { t(Key::SetEveryOff).to_string() } else { fill1(Key::SetEvery, &saved.to_string()) };
        let sheet_id = egui::Id::new("galeed-audit-sheet");
        let text_id = egui::Id::new("galeed-audit-every");
        let mut open = false;
        stagger(ui, 0, |ui| {
            card::form(ui, |ui, f| {
                open = f.act_value(ui, t(Key::PageAudit), "", &said, key::Key::new(t(Key::SetCadenceEdit), Role::Secondary)).clicked();
            });
        });
        if open {
            let typed = if saved == 0 { String::new() } else { saved.to_string() };
            ui.ctx().data_mut(|d| {
                d.insert_temp(sheet_id, true);
                d.insert_temp(text_id, typed);
            });
        }
        if !ui.ctx().data(|d| d.get_temp::<bool>(sheet_id)).unwrap_or(false) {
            return;
        }
        let read = |x: &str| if x.trim().is_empty() { Some(0) } else { x.trim().parse::<u64>().ok() };
        let mut cell: String = ui.ctx().data(|d| d.get_temp::<String>(text_id)).unwrap_or_default();
        let typed = read(&cell);
        let (mut save, mut close) = (false, false);
        let out = sheet::show(
            ui.ctx(),
            sheet::Spec::new("audit-every", tk::SHEET_W),
            &mut cell,
            |ui, cell| {
                sheet::title(ui, t(Key::PageAudit), "");
                fields::stack(ui, |ui, st| {
                    let bad = typed.is_none();
                    st.field(ui, t(Key::AuditEvery), None, bad.then_some((t(Key::U3EveryMustBeNumber), true)), |ui, w| fields::line(ui, cell, t(Key::SetEveryOff), w, fields::Look { mono: true, ..Default::default() }));
                });
            },
            |ui, _cell| {
                save = key::show(ui, key::Key::new(t(Key::DoSetAuditEvery), Role::Primary).enabled(typed.is_some_and(|n| n != saved))).clicked();
                close = foot_cancel(ui, true);
            },
        );
        ui.ctx().data_mut(|d| d.insert_temp(text_id, cell));
        if close || out.esc {
            ui.ctx().data_mut(|d| d.remove::<bool>(sheet_id));
        } else if let (true, Some(n)) = (save, typed) {
            ui.ctx().data_mut(|d| d.remove::<bool>(sheet_id));
            self.act(Action::SetAuditEvery { secs: n }, now);
        }
    }
}
