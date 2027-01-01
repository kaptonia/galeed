use super::*;
use crate::nav::{tab as T, View};

impl Win {
    pub(super) fn rail_count(&self, item: Place) -> usize {
        if matches!(item, Place::View(View::Alerts, _)) {
            let family = self.alerts_family();
            family.lines + crate::window::desk::alerts::shown(&self.shell.desk, &family) + crate::window::desk::chat::cached_count(&self.shell.desk)
        } else {
            0
        }
    }

    pub(super) fn detail_route(&self, route: &Route) -> bool {
        matches!(route, Route::Pending(_) | Route::Entry(_) | Route::Desk(_))
    }

    pub(super) fn bar_title(&self, route: &Route) -> bool {
        matches!(route, Route::Root(Place::Settings(_)) | Route::Section(_))
    }

    pub(super) fn body_before(&mut self, _ui: &mut egui::Ui, _now: f64) {}

    pub(super) fn follow_extra(&mut self, _now: f64) {}

    pub(super) fn page_entered(&mut self, now: f64) {
        let route = self.route();
        let page = route_page(&route, self.shell.settings.role);
        if let Some(p) = page {
            if self.shell.page != p {
                self.auto(Action::Show(p), now);
            }
            self.ux.page_seen = Some(p);
        }
        match &route {
            Route::Entry(id) | Route::Pending(id) => {
                if self.opened.as_ref().map(|d| !d.id.eq_ignore_ascii_case(id)).unwrap_or(true) {
                    self.auto(Action::OpenEntry { id: id.clone() }, now);
                }
            }
            _ => {}
        }
    }
}

impl Win {

    pub(super) fn arrive(&mut self, p: Page) {
        match p {
            Page::Audit => self.ux.u3.audit_open = true,
            Page::FirstRun => {
                let step = self.progress().first_open().unwrap_or(crate::nav::Step::Pin);
                self.wizard_open(step);
            }
            Page::Ledger
            | Page::Queue
            | Page::Watch
            | Page::Identity
            | Page::Archive
            | Page::Mirror
            | Page::Skeleton
            | Page::About => {}
            Page::Cases
            | Page::Verdicts
            | Page::Studio
            | Page::Guild
            | Page::Tools
            | Page::Wallet
            | Page::Review
            | Page::Stats
            | Page::Tasks
            | Page::Pass
            | Page::Report
            | Page::Subs
            | Page::Book => {}
        }
    }

    pub(super) fn page_body(&mut self, ui: &mut egui::Ui, route: &Route, now: f64) {
        crate::keybind::settle(&mut self.shell);
        self.shell.desk.page_scrolled = self.ux.nav.scroll_y;
        match route {
            Route::Root(Place::Home) | Route::Root(Place::Page(_)) => crate::window::desk_window::home(ui, &mut self.shell, now),
            Route::Root(Place::View(View::Log, tab)) => tab_body(ui, "log", u64::from(*tab), |ui| match *tab {
                T::LOG_PENDING => self.queue_page(ui, now),
                T::LOG_HEALTH | T::LOG_PRECEDENT => crate::window::desk_window::ledger_part(ui, &mut self.shell, *tab == T::LOG_HEALTH),
                _ => self.ledger_page(ui, now),
            }),
            Route::Root(Place::View(View::Alerts, _)) => self.alerts(ui, now),
            Route::Root(Place::View(v, _)) if self.book_here(*v) => self.book_view(ui, *v),
            Route::Root(Place::View(v, _)) => crate::window::desk_window::page(ui, &mut self.shell, v.page(), now),
            Route::Root(Place::SettingsHome) | Route::Root(Place::Settings(_)) => self.settings_home(ui, now),
            Route::Section(s) => self.settings_section(ui, *s, now),
            Route::Pending(id) => self.pending_detail(ui, id, now),
            Route::Entry(id) => {
                crate::window::desk::ledger::take_kit_on_open(ui.ctx(), &mut self.shell.desk, id);
                self.entry_detail(ui, id, now);
            }
            Route::Desk(_) => match self.ux.nav.place {
                Some(Place::View(v, _)) => crate::window::desk_window::page(ui, &mut self.shell, v.page(), now),
                _ => crate::window::desk_window::home(ui, &mut self.shell, now),
            },
        }
    }

    pub(super) fn title_of(&self, route: &Route) -> String {
        let rows: &[crate::ledgerx::Row] = self.shell.rows.as_ref().map(|(r, _)| r.as_slice()).unwrap_or(&[]);
        let entry_title = |id: &str| rows.iter().find(|r| r.id.eq_ignore_ascii_case(id)).map(|r| format!("#{} \u{b7} {}", r.seq, super::desk::ledger::kind_said(r)));
        match route {
            Route::Root(Place::Home) | Route::Root(Place::Page(_)) => t(Key::NavHome).to_string(),
            Route::Root(Place::SettingsHome) | Route::Root(Place::Settings(_)) => t(Key::NavSettings).to_string(),
            Route::Root(Place::View(v, _)) => t(match v {
                View::Log => Key::NavLogView,
                View::Alerts => Key::NavAlertsView,
                other => other.key(),
            })
            .to_string(),
            Route::Section(s) => t(s.title(self.shell.settings.role)).to_string(),
            Route::Pending(id) | Route::Entry(id) => entry_title(id).unwrap_or_default(),
            Route::Desk(_) => self.ux.nav.place.map(|p| self.title_of(&Route::Root(p))).unwrap_or_default(),
        }
    }

    pub(super) fn toolbar_acts(&mut self, ui: &mut egui::Ui, route: &Route, now: f64) {
        let Route::Root(place) = route else { return };
        if matches!(self.shell.unfetched, Some(crate::restorex::State::NewerElsewhere { .. })) {
            mark::pill(ui, t(Key::NoteReader), PillTone::Warn);
        }
        match place {
            Place::View(View::Log, tab) => {
                self.ledger_acts(ui, now);
                let tabs = log_tabs(self.shell.settings.role);
                let cells: Vec<seg::Cell> = tabs
                    .iter()
                    .map(|k| match *k {
                        T::LOG_PENDING => seg::Cell { text: t(Key::ItemUnanchored), count: Some(self.shell.queue.len()) },
                        T::LOG_HEALTH => seg::Cell::from(t(Key::PageAudit)),
                        T::LOG_PRECEDENT => seg::Cell::from(t(Key::LedgerTabPrecedent)),
                        _ => seg::Cell::from(t(Key::U3FilterAll)),
                    })
                    .collect();
                if let Some(i) = seg::seg(ui, "log-tabs", &cells, tabs.iter().position(|k| k == tab).unwrap_or(0)) {
                    self.seg_tab(Place::View(View::Log, tabs.get(i).copied().unwrap_or(T::LOG_ENTRIES)), now);
                }
            }
            Place::View(v, _) if self.book_here(*v) => self.addrbook_add_key(ui),
            Place::View(v, _) => crate::window::desk_window::acts(ui, &mut self.shell, v.page(), now),
            Place::Home | Place::Page(_) => crate::window::desk_window::acts(ui, &mut self.shell, Default::default(), now),
            _ => {}
        }
    }
}

pub(super) fn route_page(route: &Route, role: crate::roles::Role) -> Option<Page> {
    Some(match route {
        Route::Pending(_) => Page::Queue,
        Route::Entry(_) => Page::Ledger,
        Route::Desk(_) => return None,
        Route::Section(_) | Route::Root(Place::SettingsHome) | Route::Root(Place::Settings(_)) | Route::Root(Place::Home) | Route::Root(Place::Page(_)) => return None,
        Route::Root(Place::View(v, tab)) => view_page(*v, *tab, role),
    })
}

fn log_tabs(role: crate::roles::Role) -> &'static [u8] {
    crate::nav::tabs(View::Log, role)
}



pub(super) fn view_page(v: View, tab: u8, _role: crate::roles::Role) -> Page {
    match (v, tab) {
        (View::Log, T::LOG_PENDING) => Page::Queue,
        (v, _) => v.page(),
    }
}

pub(super) fn gap_target(g: crate::watchx::Gap) -> Place {
    use crate::watchx::Say;
    match g.say {
        Say::AuditUnavailable => Place::Settings(Section::Network),
        _ => Place::Page(g.go),
    }
}

pub(super) fn gap_place(g: crate::watchx::Gap, role: crate::roles::Role) -> Place {
    match gap_target(g) {
        Place::Page(p) => crate::nav::home_of(p, role),
        other => other,
    }
}

impl Win {
    fn alerts_family(&self) -> crate::window::desk::alerts::Family {
        let covers = self.shell.settings.role == crate::roles::Role::Judge && self.shell.rows.is_some();
        crate::window::desk::alerts::Family { lines: self.alert_count(), covers_unanchored: covers, missed: self.reads_missed() }
    }

    fn reads_missed(&self) -> Vec<crate::window::desk::alerts::Missed> {
        let said_below = self.shell.desk.audit.says.is_some();
        let failed = |k: crate::task::Kind| self.shell.failed.get(&k).filter(|f| k.syncs() && crate::watchx::is_network(f) && !(said_below && k == crate::task::Kind::Audit));
        [crate::task::Kind::Chain, crate::task::Kind::Audit].into_iter().filter_map(failed).map(|f| crate::window::desk::alerts::Missed { words: f.human().to_string(), next: f.next(), raw: f.shown() }).collect()
    }

    fn alerts(&mut self, ui: &mut egui::Ui, now: f64) {
        self.ensure_rows(now);
        let family = self.alerts_family();
        let mut reread = false;
        let mut inbox = false;
        crate::window::desk_shell::part(ui, &mut self.shell.desk, crate::state::Page::Alerts, |ui, s| {
            reread = crate::window::desk::alerts::top(ui, s);
            inbox = crate::window::desk::chat::alerts_group(ui, s);
        });
        if inbox {
            return;
        }
        if reread {
            self.shell.stale_rows();
            self.ensure_rows(now);
        }
        if family.lines > 0 {
            self.alerts_page(ui, now);
        }
        crate::window::desk::alerts::rest(ui, &mut self.shell.desk, &family, reread);
    }
}
