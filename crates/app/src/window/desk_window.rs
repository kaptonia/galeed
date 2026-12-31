use galeed_ui::egui;

pub fn seats(ui: &mut egui::Ui, current: usize, shell: &crate::shell::Shell) -> Option<usize> {
    ui.add_space(10.0 - ui.spacing().item_spacing.y.min(10.0));
    let cells: Vec<galeed_ui::seg::Cell> = crate::roles::Role::ALL.iter().map(|r| galeed_ui::seg::Cell::from(r.label())).collect();
    let (left, top, w) = (ui.cursor().left(), ui.cursor().top(), ui.available_width());
    let hit = galeed_ui::seg::seg_fill(ui, "rail-seat", &cells, current, SEAT_H);
    let each = (w - 4.0) / cells.len().max(1) as f32;
    for (i, r) in crate::roles::Role::ALL.iter().enumerate() {
        if i == current || !opens_first(&shell.desk, *r) {
            continue;
        }
        let rect = egui::Rect::from_min_size(egui::pos2(left + 2.0 + each * i as f32, top + 2.0), egui::vec2(each, SEAT_H - 4.0));
        let resp = ui.interact(rect, egui::Id::new(("rail-seat-tip", i)), egui::Sense::hover());
        let _ = galeed_ui::layer::tip(resp, crate::lang::t(crate::lang::Key::RailSeatNotReadyTip));
    }
    ui.add_space((6.0 - ui.spacing().item_spacing.y).max(0.0));
    hit
}

const SEAT_H: f32 = 32.0;

pub fn came_from<T>(from: T) -> Option<T> {
    Some(from)
}


pub fn opens_first(desk: &crate::state::Shell, to: crate::roles::Role) -> bool {
    let i = crate::roles::Role::ALL.iter().position(|r| *r == to).unwrap_or(0);
    desk.seated.is_none_or(|held| held[i]) && !desk.seat_ready(to.as_str())
}


pub use crate::deskcore::deskwin::follow;

pub fn follow_frame(ctx: &egui::Context, shell: &mut crate::shell::Shell) {
    take_over_asked(shell);
    take_up_landed(ctx, shell);
    watch_turn(ctx, shell);
    if let Some(w) = shell.desk.watch_landed.take() {
        land_watch(shell, *w);
    }
    follow_held(shell);
    let lang = crate::lang::lang();
    if shell.desk.rows_said.replace(lang) != Some(lang) {
        if let Some((rows, _)) = shell.rows.as_mut() {
            crate::entry_words::again(rows);
        }
    }
}

pub(crate) use crate::deskcore::deskwin::follow_held;







#[cfg(test)]
mod one_history_tests {
    use crate::desk_nav::Frame;
    use crate::nav::Route;
    use crate::state::{Go, Page};

    #[test]
    fn a_detail_frame_and_the_windows_history_are_one_line() {
        let _turn = crate::desk_port::bench::turn();
        let d = std::env::temp_dir().join(format!("gl-one-history-{}", std::process::id()));
        let mut desk = crate::state::Shell::new(d.clone());
        desk.page = Page::Cases;
        let place = super::place_of(Go::Page(Page::Cases));
        let mut nav = super::super::skeleton::Frame::default();
        nav.place = Some(place);
        nav.land((crate::nav::stack_of(place), galeed_ui::nav::History::at(Route::Root(place))));
        super::sync_nav(&mut desk, &mut nav);
        desk.nav.push(Page::Cases, Frame::Case("k".into()));
        super::sync_nav(&mut desk, &mut nav);
        let h = nav.hist.get(&nav.stack).expect("the view's history").clone();
        assert_eq!(h.cur, Route::Desk(Frame::Case("k".into()).name()), "the frame is the window's current page");
        assert_eq!(h.back, vec![Route::Root(place)], "the list behind it");
        nav.hist.get_mut(&nav.stack).unwrap().back();
        super::sync_nav(&mut desk, &mut nav);
        assert_eq!(desk.nav.top(Page::Cases), None, "the window's back is this desk's back");
        nav.hist.get_mut(&nav.stack).unwrap().fwd();
        super::sync_nav(&mut desk, &mut nav);
        assert_eq!(desk.nav.top(Page::Cases), Some(&Frame::Case("k".into())), "and forward again");
    }

    #[test]
    fn a_ledger_hit_opens_the_windows_own_entry_page() {
        let _turn = crate::desk_port::bench::turn();
        let d = std::env::temp_dir().join(format!("gl-one-entry-{}", std::process::id()));
        let mut desk = crate::state::Shell::new(d.clone());
        desk.page = Page::Ledger;
        let place = super::place_of(Go::Page(Page::Ledger));
        let mut nav = super::super::skeleton::Frame::default();
        nav.place = Some(place);
        nav.land((crate::nav::stack_of(place), galeed_ui::nav::History::at(Route::Root(place))));
        super::sync_nav(&mut desk, &mut nav);
        desk.nav.push(Page::Ledger, Frame::LedgerRow("0xe1".into()));
        super::sync_nav(&mut desk, &mut nav);
        let h = nav.hist.get(&nav.stack).expect("the view's history").clone();
        assert_eq!((h.cur, h.back), (Route::Entry("0xe1".into()), vec![Route::Root(place)]), "the window's own entry page over the list");
        nav.hist.get_mut(&nav.stack).unwrap().back();
        super::sync_nav(&mut desk, &mut nav);
        assert_eq!(desk.nav.top(Page::Ledger), None, "the window's back is this desk's back");
    }
}

#[cfg(test)]
mod mark_tests {
    #[test]
    fn a_lock_taken_under_another_machines_mark_is_let_go_when_the_mark_is_ours() {
        use crate::lock::Mode;
        assert!(super::mark_retakes(Some("me"), Some("me"), Some(Mode::OtherMachine)));
        assert!(!super::mark_retakes(Some("them"), Some("me"), Some(Mode::OtherMachine)));
        assert!(!super::mark_retakes(None, Some("me"), Some(Mode::OtherMachine)), "a mark that does not read keeps it");
        assert!(!super::mark_retakes(Some("me"), Some("me"), Some(Mode::Writer)));
        assert!(!super::mark_retakes(Some("me"), None, Some(Mode::OtherMachine)), "this machine not known: kept");
    }
}

pub(crate) use crate::deskcore::deskwin::take_over_asked;

pub(crate) use crate::deskcore::deskwin::watch_asked;

pub const REGISTER_EVERY: std::time::Duration = std::time::Duration::from_secs(1);

fn watch_turn(ctx: &egui::Context, shell: &mut crate::shell::Shell) {
    if shell.desk.reader.running(crate::desk_task::Read::Watch) {
        return;
    }
    let wrote = crate::reads::last_write(crate::reads::Copies::Register);
    let register_due = wrote != shell.desk.register_wrote_seen || shell.desk.register_looked.is_none_or(|at| at.elapsed() >= REGISTER_EVERY);
    let asked = watch_asked(shell);
    if !asked.lock && !register_due {
        return;
    }
    shell.desk.register_looked = Some(std::time::Instant::now());
    shell.desk.register_wrote_seen = wrote;
    #[cfg(test)]
    PROBES.with(|n| n.set(n.get() + usize::from(asked.lock)));
    let wake = Some(crate::work::Window::handle(ctx));
    crate::desk_action::read(&mut shell.desk, crate::work::of(&wake), false, crate::desk_task::Read::Watch, move || {
        let found = crate::desk_watch::look(asked);
        Box::new(move |s: &mut crate::state::Shell| s.watch_landed = Some(Box::new(found)))
    });
}

pub(crate) use crate::deskcore::deskwin::land_watch;


pub use crate::deskcore::deskwin::PROBE_READER;
pub use crate::deskcore::deskwin::PROBE_WRITER;

#[cfg(test)]
pub use crate::deskcore::deskwin::PROBES;


pub fn chores(ctx: &egui::Context, shell: &mut crate::shell::Shell) {
    if ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::PointerButton { .. } | egui::Event::Key { pressed: true, .. } | egui::Event::Text(_) | egui::Event::Paste(_)))) {
        crate::kept::forget();
    }
    quit_waits(ctx, &mut shell.desk);
    settle_restore(shell);
    if std::mem::take(&mut shell.desk.swapped) {
        shell.lock = None;
        shell.desk.probe_now.set(true);
    }
    follow_frame(ctx, shell);
    if shell.home.is_some() {
        ctx.request_repaint_after(if shell.desk.pen_mode == crate::lock::Mode::Writer { PROBE_WRITER } else { PROBE_READER });
    }
    crate::window::desk::common::set_path_gen(ctx, shell.desk.path_gen);
    crate::window::desk::reader::terms_landed(ctx, &mut shell.desk);
    crate::window::desk_shell::chores(ctx, &mut shell.desk);
    settings_again(shell);
    shell.desk.reading_old = false;
}

pub fn settings_again(shell: &mut crate::shell::Shell) {
    if std::mem::take(&mut shell.desk.settings_moved) {
        settings_from_disk(shell);
    }
}

pub fn settings_from_disk(shell: &mut crate::shell::Shell) {
    let Some(root) = shell.home.as_ref().map(|h| h.root().to_path_buf()) else { return };
    let at = crate::reads::ticket(crate::reads::Copies::Settings);
    match crate::settings::Settings::read(&crate::home::Home::bare(root)) {
        Ok(s) => {
            shell.copies.raise(crate::reads::Copies::Settings, at);
            let nodes_moved = crate::chainx::nodes_of(&shell.settings) != crate::chainx::nodes_of(&s);
            shell.settings = s;
            if nodes_moved {
                shell.endpoints = crate::chainx::nodes_of(&shell.settings);
                crate::chainx::forget_serving();
            }
        }
        Err(f) => shell.faults.push(f),
    }
}


fn settle_restore(shell: &mut crate::shell::Shell) {
    if shell.tasks.in_flight(crate::task::Kind::Vault) || !crate::pen::restore_flies(false) {
        return;
    }
    shell.lock = None;
    shell.desk.probe_now.set(true);
}

pub fn overlays(ctx: &egui::Context, shell: &mut crate::shell::Shell) {
    crate::window::desk_shell::overlays(ctx, &mut shell.desk);
}

fn quit_waits(ctx: &egui::Context, d: &mut crate::state::Shell) {
    if d.close_now {
        d.close_now = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        return;
    }
    if ctx.input(|i| i.viewport().close_requested()) {
        if d.covenant_unsaved() || d.roster_unsaved() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            d.leave_ask = Some(crate::state::Leave::Close);
            return;
        }
        let writing = d.writing_now();
        if !writing.is_empty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if !d.close_waiting {
                d.close_waiting = true;
                d.fail(crate::actions::Refusal::named(crate::lang::with_detail(QUIT_WAITS, writing.join(" "))));
            }
            return;
        }
    }
    if d.close_waiting {
        if d.writing_now().is_empty() {
            d.close_waiting = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

pub use crate::deskcore::deskwin::QUIT_WAITS;


pub use crate::deskcore::deskwin::ENTER_REFUSED;

fn page_of(p: crate::shell::Page) -> Option<crate::state::Page> {
    use crate::shell::Page as F;
    use crate::state::Page as D;
    Some(match p {
        F::Cases => D::Cases,
        F::Verdicts => D::Verdicts,
        F::Studio => D::Studio,
        F::Guild => D::Guild,
        F::Tools => D::Tools,
        F::Wallet => D::Wallet,
        F::Review => D::Review,
        F::Stats => D::Stats,
        F::Tasks => D::Tasks,
        F::Pass => D::Pass,
        F::Report => D::Report,
        F::Subs => D::Subs,
        F::Watch => D::Alerts,
        _ => return None,
    })
}

pub(super) fn synced(win: &mut super::Win, now: f64) {
    if let Some(how) = sync_nav(&mut win.shell.desk, &mut win.ux.nav) {
        galeed_ui::nav::entered(win, how, now);
    }
}

pub(super) fn sync_nav(desk: &mut crate::state::Shell, nav: &mut super::skeleton::Frame) -> Option<galeed_ui::motion::Entry> {
    use crate::desk_nav::{Frame, Line};
    use crate::nav::Route;
    let place = nav.place?;
    if page_at(place) != Some(desk.page) {
        return None;
    }
    let page = desk.page;
    let h = nav.hist.get_mut(&nav.stack)?;
    let mut how = None;
    let frame_of = |r: &Route| match r {
        Route::Desk(name) => Frame::parse(name),
        Route::Entry(id) if page == crate::state::Page::Ledger => Some(Frame::LedgerRow(id.clone())),
        _ => None,
    };
    let route_of = |f: &Frame| match f {
        Frame::LedgerRow(id) => Route::Entry(id.clone()),
        f => Route::Desk(f.name()),
    };
    let held = Line { stack: h.back.iter().chain(std::iter::once(&h.cur)).filter_map(frame_of).collect(), ahead: h.fwd.iter().rev().filter_map(frame_of).collect() };
    let mine = desk.nav.line(page).cloned().unwrap_or_default();
    let (desk_moved, window_moved) = match &desk.nav.synced {
        Some((serial, line)) => (*serial != desk.nav.serial, *line != held),
        None => (true, false),
    };
    if desk_moved && mine != held {
        let mut all: Vec<Route> = h.back.iter().chain(std::iter::once(&h.cur)).filter(|r| frame_of(r).is_none()).cloned().collect();
        all.extend(mine.stack.iter().map(route_of));
        if let Some(cur) = all.pop() {
            if h.cur != cur {
                how = Some(if all.len() < h.back.len() { galeed_ui::motion::Entry::Pop } else { galeed_ui::motion::Entry::Push });
            }
            h.cur = cur;
            h.back = all;
            h.fwd = mine.ahead.iter().rev().map(route_of).collect();
        }
        desk.nav.synced = Some((desk.nav.serial, mine));
    } else if window_moved && mine != held {
        desk.nav.set_line(page, held.clone());
        desk.apply_frame();
        desk.nav.synced = Some((desk.nav.serial, held));
    } else {
        desk.nav.synced = Some((desk.nav.serial, held));
    }
    how
}

pub use crate::deskcore::deskwin::page_at;

pub(super) fn set_up_step() -> crate::nav::Step {
    crate::nav::Step::Genesis
}

pub(super) fn place_of(go: crate::state::Go) -> crate::nav::Place {
    match go {
        crate::state::Go::SetUp => crate::nav::Place::Home,
        crate::state::Go::Page(crate::state::Page::Settings) => crate::nav::Place::SettingsHome,
        crate::state::Go::Page(page) => page_place(page),
        crate::state::Go::Settings(at) => crate::nav::Place::Settings(at),
        crate::state::Go::Place(place) => place,
    }
}

pub(crate) use crate::deskcore::deskwin::page_place;

pub fn home(ui: &mut egui::Ui, shell: &mut crate::shell::Shell, now: f64) {
    let _ = now;
    crate::window::desk_shell::body(ui, &mut shell.desk, crate::state::Page::Home);
}

pub fn ledger_part(ui: &mut egui::Ui, shell: &mut crate::shell::Shell, health: bool) {
    crate::window::desk_shell::part(ui, &mut shell.desk, crate::state::Page::Ledger, |ui, s| crate::window::desk::ledger::part(ui, s, health));
}

pub fn continued_ledger(shell: &crate::shell::Shell) -> Option<String> {
    let key = shell.anchor?.hex();
    let data = &shell.desk.data;
    let household = crate::account::root_of(data, &key);
    if household.eq_ignore_ascii_case(&key) {
        return None;
    }
    let home = galeed_store::local::seat_dir(data, &household).flatten()?;
    let ledger = galeed_store::places::ledger_dir(data, &household)?;
    galeed_store::local::pile(&ledger).ok().filter(|p| !p.items.is_empty())?;
    Some(home.display().to_string())
}

pub const STANDING_AGAIN: std::time::Duration = std::time::Duration::from_secs(60);

pub(crate) fn standing_key(who: &str, line: &crate::publish::Wire) -> String {
    format!("{who}|{}|{}|{}", line.chain_id, line.registry.to_ascii_lowercase(), line.endpoint)
}

pub fn standing_now(shell: &mut crate::shell::Shell) -> Option<Result<crate::moves::Standing, String>> {
    let who = shell.anchor?.hex().to_ascii_lowercase();
    let d = &mut shell.desk;
    let line = d.line_first();
    let key = standing_key(&who, &line);
    let land = |got: Result<crate::moves::Standing, String>| Some((key.clone(), got, std::time::Instant::now()));
    match d.declaring.take() {
        Some((k, job)) if k == key && !job.is_finished() => d.declaring = Some((k, job)),
        Some((k, job)) if k == key => d.declared = land(job.join().unwrap_or_else(|p| Err(crate::desk_task::panic_said(p.as_ref())))),
        _ => {}
    }
    let known = d.declared.as_ref().filter(|(k, _, _)| *k == key).map(|(_, got, at)| (got.clone(), at.elapsed() >= STANDING_AGAIN));
    if d.declaring.is_none() && known.as_ref().is_none_or(|(got, old)| *old && !matches!(got, Ok(crate::moves::Standing::Current { .. }))) {
        let (wire, asked) = (line, who);
        match crate::desk_task::start_named("standing", move || crate::moves::stands_in(&wire, &asked)) {
            Ok(job) => d.declaring = Some((key, job)),
            Err(e) => {
                let got = Err(e.to_string());
                d.declared = land(got.clone());
                return Some(got);
            }
        }
    }
    known.map(|(got, _)| got)
}

pub(super) fn take_up_landed(ctx: &egui::Context, shell: &mut crate::shell::Shell) {
    let judge = crate::window::desk::signs_entries(shell.settings.role);
    if !shell.unlocked() || shell.desk.key().is_none() || !shell.desk.seat_unopened(judge) || shell.desk.worker.busy() || shell.tasks.in_flight(crate::task::Kind::Seat) || shell.tasks.in_flight(crate::task::Kind::Vault) {
        return;
    }
    if let Some((id, name, seat)) = shell.desk.elsewhere() {
        let key = shell.desk.key().map(str::to_string);
        if shell.desk.taken_up != key {
            shell.desk.taken_up = key;
            shell.desk.go_to_record(&id, &name, seat);
        }
        return;
    }
    let got = standing_now(shell);
    ctx.request_repaint_after(if got.is_none() { std::time::Duration::from_millis(200) } else { STANDING_AGAIN });
    let Some(Ok(crate::moves::Standing::Current { keys })) = got else { return };
    if shell.desk.taken_up == keys.last().cloned() {
        return;
    }
    shell.desk.taken_up = keys.last().cloned();
    match crate::moves::take_seat(&shell.desk.data, &keys) {
        Ok(()) => {
            shell.desk.follow_register();
            shell.desk.read_opened();
            shell.desk.toast.say(crate::lang::t(crate::lang::Key::SettingsRotateDone));
        }
        Err(e) => shell.desk.fail(crate::actions::Refusal::named(e)),
    }
}

pub fn page(ui: &mut egui::Ui, shell: &mut crate::shell::Shell, page: crate::shell::Page, now: f64) {
    let _ = now;
    match page_of(page) {
        Some(p) => crate::window::desk_shell::body(ui, &mut shell.desk, p),
        None => crate::window::desk::absent(ui, page.title()),
    }
}

pub fn acts(ui: &mut egui::Ui, shell: &mut crate::shell::Shell, page: crate::shell::Page, now: f64) {
    let _ = (page, now);
    let s = &mut shell.desk;
    let acts = s.slot_shown.clone();
    let busy = s.worker.busy();
    let mut hit = None;
    for act in acts.iter().rev() {
        match act {
            crate::window::desk::Act::Key { label, code, kind, on } => {
                if crate::window::desk::head_key(ui, label, *kind, *on && !busy).clicked() {
                    hit = Some((*code, 0));
                }
            }
            crate::window::desk::Act::Segment { labels, counts, at, code } => {
                let names: Vec<&str> = labels.iter().map(String::as_str).collect();
                let mut i = *at;
                if let Some(k) = crate::window::desk::common::segmented(ui, "toolbar.segment", &names, counts, &[], &mut i) {
                    hit = Some((*code, k));
                }
            }
            crate::window::desk::Act::Menu { label, items, code } => {
                let rows: Vec<(String, String)> = items.iter().map(|i| (i.clone(), String::new())).collect();
                if let Some(k) = crate::window::desk::dropdown(ui, &format!("toolbar.menu.{code}"), label, &rows) {
                    hit = Some((*code, k));
                }
            }
        }
    }
    if hit.is_some() {
        s.slot_hit = hit;
    }
}

pub fn working_now(desk: &crate::state::Shell) -> Vec<crate::lang::Key> {
    let mut said = desk.worker.told();
    said.extend(desk.reader.told());
    said
}

pub fn takes_whole_drops(shell: &crate::shell::Shell) -> bool {
    let _ = shell;
    true
}

pub fn drop_words(shell: &crate::shell::Shell) -> (String, String) {
    let kinds: Vec<&str> = crate::desk_action::drop_kinds(shell.settings.role).iter().map(|k| crate::lang::t(k.key())).collect();
    (crate::lang::t(crate::lang::Key::DropRelease).to_string(), kinds.join(" · "))
}

pub fn page_dropped(ctx: &egui::Context, s: &mut crate::state::Shell, kind: Option<crate::desk_action::DropKind>) -> Option<std::path::PathBuf> {
    let one = ctx.input(|i| match i.raw.dropped_files.as_slice() {
        [f] => f.path.clone(),
        _ => None,
    })?;
    if let Some(kind) = kind {
        let seat = crate::roles::Role::ALL.into_iter().find(|r| r.as_str() == s.seat)?;
        if crate::desk_action::drop_kind_now(&one, seat) != Some(Some(kind)) {
            return None;
        }
    }
    let _ = galeed_ui::drop::take_dropped(ctx);
    Some(one)
}

fn open_read_drop(s: &mut crate::state::Shell, kind: crate::desk_action::DropKind, path: &str) -> bool {
    use crate::desk_action::DropKind;
    match kind {
        DropKind::Pass => {
            let _ = crate::window::desk::doorcheck::open(s);
            crate::window::desk::doorcheck::take_path(s, path);
            true
        }
        DropKind::Report => {
            s.desk.body = path.to_string();
            s.write_report();
            true
        }
        _ => false,
    }
}

fn drop_refused(seat: crate::roles::Role) -> (String, String) {
    use crate::lang::{fill1, t, Key};
    let takes: Vec<&str> = crate::desk_action::drop_kinds(seat).iter().map(|k| t(k.key())).collect();
    (t(Key::DropUnknown).to_string(), fill1(Key::DropTakes, &takes.join("、")))
}

pub(super) fn dropped(win: &mut super::Win, path: &str, now: f64) {
    use crate::desk_action::DropKind;
    use crate::lang::{t, Key};
    let seat = win.shell.settings.role;
    let at = std::path::PathBuf::from(path);
    let told = match crate::desk_action::drop_kind_now(&at, seat) {
        Some(told) => told,
        None => {
            let p = path.to_string();
            crate::desk_action::read(&mut win.shell.desk, None, true, crate::desk_task::Read::DropKind, move || {
                let kind = crate::desk_action::drop_kind(&at, seat);
                Box::new(move |s: &mut crate::state::Shell| {
                    if !kind.is_some_and(|k| open_read_drop(s, k, &p)) {
                        let (said, takes) = drop_refused(seat);
                        s.toast.say_bad(said, takes, "");
                    }
                })
            });
            return;
        }
    };
    let Some(kind) = told else {
        let (said, takes) = drop_refused(seat);
        win.toasts.say_full(said, &takes, "", galeed_ui::toast::Tone::Bad, now);
        return;
    };
    let s = &mut win.shell.desk;
    match kind {
        DropKind::Backup => {
            win.bk_open(super::Bk::Restore(super::RestoreFrom::Settings));
            win.ux.bk_path = path.to_string();
        }
        DropKind::Pass | DropKind::Report => {
            let _ = open_read_drop(s, kind, path);
        }
        DropKind::Pack => {
            s.pack.pick(path.to_string());
            s.go(crate::state::Page::Verdicts);
            match crate::verdict::pack_submission(&at, &s.submissions).map(crate::verdict::submission_key) {
                Some(k) => s.push(crate::desk_nav::Frame::Submission(k)),
                None => s.toast.say(t(Key::DropPackChosen)),
            }
        }
        DropKind::Dispatch => {
            s.desk.import_note = path.to_string();
            s.desk.tasks_tab = 0;
            s.go_into(crate::state::Page::Tasks, Vec::new());
            let Some(me) = s.account() else {
                s.fail(crate::actions::Refusal::named(galeed_cli::names::R_NO_KEY.to_string()));
                return;
            };
            match crate::window::desk::desk::picked_import(&s.desk.import_note, &s.desk.import_audit) {
                Ok((bytes, audit)) => crate::window::desk::desk::take_in(None, s, me, bytes, move || Ok(audit)),
                Err(r) => s.fail(r),
            }
        }
        DropKind::Invitation => {
            s.go(crate::state::Page::Subs);
            let Some(me) = s.account() else {
                s.fail(crate::actions::Refusal::named(galeed_cli::names::R_NO_KEY.to_string()));
                return;
            };
            match crate::desk_action::read_picked(path).map_err(|r| r.name()).and_then(|bytes| crate::desk_action::receive_request(s, me, bytes)) {
                Ok(_) => {
                    s.refusal = None;
                    s.toast.say(t(Key::DeskSubsReceived));
                }
                Err(e) => s.fail(crate::actions::Refusal::named(e)),
            }
        }
    }
}

pub fn old_data_open(shell: &crate::shell::Shell, place: Option<crate::nav::Place>) -> Option<String> {
    if place != Some(crate::nav::Place::Settings(crate::nav::Section::OldData)) {
        return None;
    }
    let id = shell.desk.settings_aside.as_deref()?;
    crate::exit::asides(&shell.desk.data).into_iter().find(|a| a.id == id).map(|a| shell.desk.time_text(a.at))
}

pub fn leave_old_data(shell: &mut crate::shell::Shell) {
    crate::window::desk::settings::go(&mut shell.desk, crate::nav::Section::Data);
}

pub fn seat_section(ui: &mut egui::Ui, shell: &mut crate::shell::Shell, at: crate::nav::Section, now: f64) {
    let _ = now;
    crate::window::desk_shell::settings_page(ui, &mut shell.desk, at);
}

pub fn seat_rows(ui: &mut egui::Ui, shell: &mut crate::shell::Shell, at: crate::nav::Section, now: f64) {
    let _ = now;
    crate::window::desk::settings::rows(ui, &mut shell.desk, at);
}


pub fn gate_keys(ui: &mut egui::Ui, shell: &mut crate::shell::Shell) {
    if ui.vertical_centered(|ui| galeed_ui::button::key(ui, crate::lang::t(crate::lang::Key::DoorEntry), galeed_ui::button::Role::Plain, true).clicked()).inner {
        let _ = crate::window::desk::doorcheck::open(&mut shell.desk);
    }
}

pub fn backup_rows(ui: &mut egui::Ui, f: &mut galeed_ui::card::Form, shell: &mut crate::shell::Shell) {
    crate::window::desk::settings::backup_rows(ui, f, &mut shell.desk);
}

pub fn backup_after(ui: &mut egui::Ui, shell: &mut crate::shell::Shell) {
    crate::window::desk::settings::backup_after(ui, &mut shell.desk);
}

pub fn home_row(ui: &mut egui::Ui, f: &mut galeed_ui::card::Form, at: crate::nav::Section) -> Option<egui::Response> {
    if at != crate::nav::Section::Zikaron {
        return None;
    }
    let ink = galeed_ui::palette::c(galeed_ui::palette::C::Ink);
    let (resp, _) = f.line(ui, None, "", "", false, true, ink, |_| ());
    galeed_ui::probe::row(ui.ctx(), resp.rect);
    let hot = resp.hovered();
    let x = resp.rect.left() + galeed_ui::tokens::FORM_PAD_X;
    let cy = resp.rect.center().y;
    let p = ui.painter();
    let mark_ink = galeed_ui::palette::mix(galeed_ui::palette::c(galeed_ui::palette::C::Ink2), ink, if hot { 1.0 } else { 0.0 });
    zikaron_mark(p, egui::pos2(x + 14.0, cy), 18.0, mark_ink);
    p.text(egui::pos2(x + 28.0 + 16.0, cy), egui::Align2::LEFT_CENTER, crate::lang::t(at.key()), galeed_ui::own::type_::body_medium(), ink);
    Some(resp)
}

pub fn zikaron_mark(p: &egui::Painter, center: egui::Pos2, side: f32, ink: egui::Color32) {
    let k = side / 24.0;
    let at = |x: f32, y: f32| egui::pos2(center.x + (x - 12.0) * k, center.y + (y - 12.0) * k);
    let pen = galeed_ui::icons::pen(side, ink);
    for (cy, rx, ry) in ZIKARON_RINGS {
        p.add(egui::Shape::ellipse_stroke(at(12.0, cy), egui::vec2(rx * k, ry * k), pen));
    }
}

const ZIKARON_RINGS: [(f32, f32, f32); 3] = [(5.0, 3.2, 1.7), (11.3, 5.3, 2.1), (18.3, 7.6, 2.4)];

#[cfg(test)]
mod held_tests {
    use galeed::json::Value;

    fn landed(sh: &mut crate::shell::Shell, counted: &[&str]) {
        let row = |id: &&str| Value::Obj(vec![("anchors".into(), Value::Arr(vec![Value::Obj(vec![("chainId".into(), Value::Int(11_155_111)), ("tx".into(), Value::Str(format!("0x{}", "01".repeat(32))))])])), ("entry_id".into(), Value::Str(id.to_string()))]);
        let report = Value::Obj(vec![("anchored".into(), Value::Arr(counted.iter().map(row).collect()))]);
        sh.audit = Some(crate::shell::AuditRead { label: galeed::tokens::Label::Complete.as_str().to_string(), complete: true, broken: false, entries: counted.len(), report, unanswered: Vec::new(), unproven: Vec::new(), asked: 2, single_source: false, fragment: Value::Null, at: 0.0, mark: sh.book_mark, seen: None, rows_gen: sh.rows_gen, nodes: sh.endpoints.clone() });
        sh.audit_asked = Some(sh.book_mark);
    }

    #[test]
    fn an_entry_written_while_this_desks_send_is_out_waits_for_a_reading_after_it() {
        let (_turn, d, me) = crate::desk_port::bench::vault(&[0u8; 16], "judge");
        let mut sh = crate::shell::Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
        crate::action::start(&mut sh);
        super::follow(&mut sh);
        sh.settings.put_write(11_155_111, crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address"), 0, Vec::new());
        sh.endpoints = vec![crate::chainx::Endpoint::at(11_155_111, "http://127.0.0.1:9/")];
        sh.rooted = true;
        let signer = sh.desk.signer().expect("the desk signs as the open seat");
        let key = || crate::publish::signing_key(&d, &signer).expect("the seat's key");
        let out = |sh: &mut crate::shell::Shell| sh.desk.worker.hold_for_test(crate::desk_task::Kind::Signed);
        let over = |sh: &mut crate::shell::Shell| sh.desk.worker = crate::work::Worker::for_home(sh.desk.worker.home.clone());
        let (root, dir) = crate::publish::ledger_at(&d, &me).expect("the seat's ledger");
        out(&mut sh);
        let body = Value::Obj(vec![(galeed_cli::names::B_STATEMENT_MD.to_string(), Value::Str("the start".into()))]);
        let minted = galeed_cli::v1::mint(galeed_cli::v1::Mint { key: key(), root, dir, entry_type: galeed::body::GENESIS, body });
        let first = minted.get(galeed_cli::names::K_ENTRY_ID).and_then(Value::as_str).expect("minted").to_string();
        super::hand_over(&mut sh);
        assert!(!sh.queue.has(&first) && crate::onchain::held(&sh, &first), "held while the send is out, not queued");
        over(&mut sh);
        super::hand_over(&mut sh);
        super::hand_over(&mut sh);
        assert!(!sh.queue.has(&first), "no reading after the send yet: still not queued");
        landed(&mut sh, &[&first]);
        super::hand_over(&mut sh);
        assert!(!sh.queue.has(&first) && sh.desk.held.is_empty(), "counted by the reading after the send (the venue anchored it): never queued");
        out(&mut sh);
        let owed = crate::publish::annotate(&d, &me, key(), "a send that anchored nothing", None);
        assert!(owed.ok, "{}", owed.says);
        super::hand_over(&mut sh);
        assert!(!sh.queue.has(&owed.entry_id));
        over(&mut sh);
        super::hand_over(&mut sh);
        landed(&mut sh, &[&first]);
        super::hand_over(&mut sh);
        assert!(sh.queue.has(&owed.entry_id), "owed by the reading after the send: queued");
        out(&mut sh);
        let unread = crate::publish::annotate(&d, &me, key(), "no reading after", None);
        assert!(unread.ok, "{}", unread.says);
        super::hand_over(&mut sh);
        over(&mut sh);
        sh.endpoints.clear();
        super::hand_over(&mut sh);
        super::hand_over(&mut sh);
        assert!(sh.queue.has(&unread.entry_id), "no whole reading to be had: queued, as ever");
    }
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_window_settled_tests.rs"]
mod settled_tests;

#[cfg(test)]
#[path = "../../tests/window_desk/desk_window_takeup_tests.rs"]
mod takeup_tests;

#[cfg(test)]
#[path = "../../tests/window_desk/desk_window_genesis_tests.rs"]
pub(crate) mod genesis_tests;

pub fn page_shown(ctx: &egui::Context, place: Option<crate::nav::Place>, page: crate::state::Page) {
    let at = egui::Id::new("win.page-shown");
    if ctx.data(|d| d.get_temp::<(Option<crate::nav::Place>, crate::state::Page)>(at)) != Some((place, page)) {
        galeed_ui::own::more::leave(ctx);
        ctx.data_mut(|d| d.insert_temp(at, (place, page)));
    }
}

#[cfg(test)]
mod settings_again_tests {
    #[test]
    fn a_chain_written_to_disk_by_the_carry_is_read_back_into_the_shell_when_the_carry_lands() {
        let (_turn, _d, _me) = crate::desk_port::bench::vault(&[0u8; 16], "judge");
        let mut sh = crate::shell::Shell::boot(galeed_ui::skin::Dressed { found: galeed_ui::fonts::Found::none(), missing: Vec::new() });
        crate::action::start(&mut sh);
        let registry = crate::key::Address::parse("0x5da2894fc5260832330305f50f948401b3c904d8").expect("an address");
        sh.commit_settings(|s| s.put_write(1, registry, 0, vec!["http://127.0.0.1:9/".to_string()])).expect("the first chain");
        let home = crate::home::Home::bare(sh.home.as_ref().expect("a home").root().to_path_buf());
        crate::settings::Settings::amend(&home, |s| s.put_chain(galeed_seal::ground::Chain::new(10, galeed_seal::ground::Standing::Earlier, registry.0, 0))).expect("the carry's own write");
        assert!(sh.settings.chain(10).is_none(), "the worker thread wrote the disk, not the shell");
        super::settings_again(&mut sh);
        assert!(sh.settings.chain(10).is_none(), "no carry landed, no reread");
        sh.desk.settings_moved = true;
        super::settings_again(&mut sh);
        assert!(!sh.desk.settings_moved, "the landing is taken once");
        assert_eq!(sh.settings.chain(10).map(|c| c.standing), Some(galeed_seal::ground::Standing::Earlier), "read back");
        sh.commit_settings(|_| {}).expect("a save after the reread keeps every chain and is taken");
    }
}

#[cfg(test)]
pub(crate) use crate::deskcore::deskwin::{hand_over, mark_retakes};
