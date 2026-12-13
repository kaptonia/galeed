use galeed_ui::palette::{c, C};
use crate::lang::{t, fill1, with_detail, Key};
use crate::desk_nav::Frame;
use crate::state::{Page, Shell};
use crate::work::{DeskDone, DeskJob};
use galeed::json::Value;
use galeed_ui::own::table::{Cell, Col};
use galeed_ui::palette::Tone;
use crate::ledger::Lamp;

#[derive(Clone, Debug, Default)]
pub struct Desk {
    pub tasks_tab: usize,
    pub report_tab: usize,
    pub import_note: String,
    pub import_audit: String,
    pub refusal_file: String,
    pub refusal_check: Option<crate::dispatching::PaperCheck>,
    pub report_file: String,
    pub report_check: Option<crate::dispatching::PaperCheck>,
    pub referral: crate::window::desk::referral::Page,
    pub reason: String,
    pub abandon_open: bool,
    pub refusal_pass: String,
    pub refusal_photos: String,
    pub refusal_place: String,
    pub refusal_order: String,
    pub refusal_at: String,
    pub pass_note: Option<String>,
    pub pass_until: String,
    pub pass_order: String,
    pub pass_two: bool,
    pub pass_order2: String,
    pub pass_dir: String,
    pub report_note: Option<String>,
    pub body: String,
    pub note_md: String,
    pub kit_pick: KitPick,
    pub kit_dir: String,
    pub kits_shown: Option<crate::zikaron::Shown>,
    pub items: Vec<(String, String)>,
    pub recipient: String,
    pub report_dir: String,
    pub editing: Option<String>,
    pub proto_name: String,
    pub proto_scene: String,
    pub proto_text: String,
    pub proto_items: String,
    pub request_file: String,
    pub request_to: String,
    pub last: Option<DeskDone>,
    pub task_q: String,
    pub blocked_note: Option<String>,
    pub blocked_confirm: bool,
    pub pass_q: String,
    pub mirror_q: String,
    pub pass_confirm: bool,
    pub pass_done: bool,
    pub sign_confirm: bool,
    pub flow_q: String,
    pub subs_remove: Option<String>,
    pub scanned: std::collections::BTreeSet<String>,
    pub scan_failed: std::collections::BTreeSet<String>,
    pub reading_only: bool,
}

impl Desk {
    pub fn took(&mut self, d: &DeskDone) {
        if d.what == crate::work::DeskWhat::Abandon && d.ok {
            self.abandon_open = false;
            self.reason.clear();
        }
        if d.what == crate::work::DeskWhat::Pass && d.ok {
            self.pass_confirm = false;
            self.pass_done = true;
        }
        if d.what == crate::work::DeskWhat::Refusal && d.ok {
            self.blocked_confirm = false;
            self.refusal_place.clear();
            self.refusal_order.clear();
            self.refusal_photos.clear();
            self.refusal_at.clear();
        }
        self.last = Some(d.clone());
    }
}

pub const DISPATCH_UNPICKED: &str = "dispatch-unpicked";
const SLOT_SIGN: u8 = 3;
pub const REPORT_INCOMPLETE: &str = "desk-report-incomplete";

fn me(s: &Shell) -> Option<String> {
    s.account()
}

pub fn scan_due(s: &Shell, note: &crate::inbox::Note) -> bool {
    note.audit.is_none() && !note.abandoned && !s.desk.scanned.contains(&note.hash) && !s.reading_now(crate::desk_task::Read::InboxScan)
}

pub fn scan_task(ctx: Option<&dyn crate::work::Window>, s: &mut Shell, me: &str, hash: &str) -> bool {
    let (data, me, hash, wire) = (s.data.clone(), me.to_string(), hash.to_string(), s.line_first());
    crate::desk_action::apply(s, ctx, crate::desk_action::Action::Read { key: crate::desk_task::Read::InboxScan, pressed: false, run: Box::new(move || scan_landing_of(hash.clone(), crate::work::scanned_first(&data, &me, &hash, Some(&wire)))) }).started()
}

pub fn scan_landing(got: Result<(), galeed::json::Value>) -> crate::work::Apply {
    scan_landing_of(String::new(), got)
}

pub fn scan_landing_of(hash: String, got: Result<(), galeed::json::Value>) -> crate::work::Apply {
    Box::new(move |s: &mut Shell| match got {
        Ok(()) => s.refresh(),
        Err(face) => {
            if !hash.is_empty() {
                s.desk.scan_failed.insert(hash);
            }
            s.fail(crate::actions::Refusal::named(crate::roster::reason_of(&face)))
        }
    })
}

pub fn leave_failed_scans(s: &mut Shell, on: Option<&str>) {
    let gone: Vec<String> = s.desk.scan_failed.iter().filter(|h| on != Some(h.as_str())).cloned().collect();
    for h in gone {
        s.desk.scan_failed.remove(&h);
        s.desk.scanned.remove(&h);
    }
}

fn start(ctx: &egui::Context, s: &mut Shell, what: DeskJob) {
    crate::desk_action::apply(s, Some(ctx), crate::desk_action::Action::Desk { what });
}

fn short(a: &str) -> String {
    super::elide(a, 14, 8, 4)
}

pub fn short_id(a: &str) -> String {
    short(a)
}

fn file_name(path: &std::path::Path) -> String {
    galeed_ui::width::file_name(&path.display().to_string())
}

fn case_name(case: &Value) -> String {
    let id = case.get("id").or_else(|| case.get("sha256")).and_then(Value::as_str).unwrap_or_default();
    match case.get("contract").and_then(Value::as_str) {
        Some(c) => with_detail(t(Key::ColCase), format!("{} · {}", short(c), short(id))),
        None => with_detail(t(Key::ColCase), short(id)),
    }
}

fn verdict_tone(v: &str) -> (galeed_ui::palette::Tone, Key) {
    match v {
        "GREEN" => (galeed_ui::palette::Tone::Ok, Key::AuditPass),
        "PARTIAL" => (galeed_ui::palette::Tone::Warn, Key::DeskVerdictPartial),
        _ => (galeed_ui::palette::Tone::Bad, Key::U3CheckFail),
    }
}

fn due(note: &crate::inbox::Note, now: u64, zone: crate::clock::Zone) -> String {
    let at = crate::clock::time_text(note.deadline, zone);
    if crate::inbox::till_deadline(note, now) < 0 {
        format!("{at} · {}", t(Key::DeskOverdue))
    } else {
        at
    }
}

pub fn home(ui: &mut egui::Ui, s: &mut Shell) {
    let Some(me) = me(s) else {
        crate::window::desk::home::show(ui, s);
        return;
    };
    let now = super::now();
    let queue = s.inbox_queue(now);
    let (signed, signed_says) = split((*s.reports_signed()).clone());
    let (passes, passes_says) = split((*s.passes_all()).clone());
    for why in signed_says.iter().chain(passes_says.iter()) {
        super::fault(ui, &super::refusal_sentence(&crate::actions::Refusal::named(why.clone())), "", why);
    }
    let served = (*s.served_listed()).clone();
    let dropped = crate::window::desk_window::page_dropped(ui.ctx(), s, Some(crate::desk_action::DropKind::Report));
    let notes: Vec<String> = signed.iter().map(|(note, _, _)| note.clone()).collect();
    let waiting = crate::duty::to_submit(&notes, s.duty_extra.committed.as_deref()).len();
    let reported_notes = reported(s, &me);
    let open_tasks = queue.iter().filter(|r| task_state(&reported_notes, &r.note, now).1 == STATE_TODO).count();
    let state = if waiting == 0 { galeed_ui::own::statecard::CardState::Done } else { galeed_ui::own::statecard::CardState::Pending };
    let sub = if waiting == 0 { t(Key::DeskHomePendingNone) } else { "" };
    let (mut to_report, mut dropped_at) = (false, None);
    galeed_ui::card::grid2(ui, "desk.166", 2, |ui, i| match i {
        0 => {
        if crate::window::desk::common::drop_zone(ui, "desk.home.drop", t(Key::DeskHomeDrop), None, crate::window::desk::dims::STATE_CARD) || dropped.is_some() {
            to_report = true;
            dropped_at = dropped.clone();
        }
        }
        _ => {
        if galeed_ui::own::statecard::statecard(ui, "desk.home.pending", state, t(Key::DeskHomePending), &fill1(Key::DeskHomePendingBig, &(waiting).to_string()), sub) {
            to_report = true;
        }
        }
    });
    if to_report {
        if let Some(path) = dropped_at {
            s.desk.body = path.display().to_string();
        }
        s.desk.report_tab = 0;
        s.go(Page::Report);
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let mut go: Option<Page> = None;
    galeed_ui::card::grid3(ui, "desk.189", 3, |ui, i| match i {
        0 => {
        if galeed_ui::card::tile(ui, &galeed_ui::card::Tile { title: t(Key::DeskHomeTasks), figure: &open_tasks.to_string(), mark: None, figure_colour: None, sub: t(Key::DeskHomeTasksGo), mono_figure: false, clickable: true }).clicked() {
            go = Some(Page::Tasks);
        }
        }
        1 => {
        if galeed_ui::card::tile(ui, &galeed_ui::card::Tile { title: t(Key::RailPass), figure: &passes.len().to_string(), mark: None, figure_colour: None, sub: t(Key::DeskHomePassesGo), mono_figure: false, clickable: true }).clicked() {
            go = Some(Page::Pass);
        }
        }
        _ => {
        let n = served.as_ref().map_or(0, |l| l.said.serves().len());
        if galeed_ui::card::tile(ui, &galeed_ui::card::Tile { title: t(Key::DeskHomeServed), figure: &n.to_string(), mark: None, figure_colour: None, sub: t(Key::DeskHomeServedGo), mono_figure: false, clickable: true }).clicked() {
            go = Some(Page::Subs);
        }
        }
    });
    if let Some(g) = go {
        s.go(g);
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    task_table(ui, s, &me, &queue, None);
}

fn reported(s: &Shell, me: &str) -> Vec<String> {
    let _ = me;
    s.reports_signed().as_ref().as_ref().map(|v| v.iter().map(|(h, _, _)| h.clone()).collect()).unwrap_or_default()
}

pub(crate) const STATE_TODO: Key = Key::DeskStateTodo;

fn task_state(done: &[String], note: &crate::inbox::Note, now: u64) -> (galeed_ui::palette::Tone, Key) {
    if note.abandoned {
        (galeed_ui::palette::Tone::Grey, Key::DeskTaskAbandoned)
    } else if done.iter().any(|h| h.eq_ignore_ascii_case(&note.hash)) {
        (galeed_ui::palette::Tone::Ok, Key::DeskDoneReportCommit)
    } else if crate::inbox::till_deadline(note, now) < 0 {
        (galeed_ui::palette::Tone::Grey, Key::GduesTileOverdue)
    } else {
        (galeed_ui::palette::Tone::Warn, STATE_TODO)
    }
}

fn pass_name(s: &Shell, terms: Option<&(u64, u64, String)>) -> String {
    terms.map_or_else(String::new, |(from, to, order)| if order.is_empty() { format!("{} – {}", crate::clock::time_text(*from, s.zone()), crate::clock::time_text(*to, s.zone())) } else { order.clone() })
}

fn procedure_name(s: &Shell, me: &str, note: &crate::inbox::Note) -> String {
    let _ = me;
    s.protocol(&note.protocol).map(|p| p.name).unwrap_or_else(|_| t(Key::DeskProcedureMissing).to_string())
}

fn first_line(md: &str) -> String {
    md.lines().find(|l| !l.trim().is_empty()).unwrap_or_default().trim().to_string()
}

fn relation_word(r: &crate::inbox::Relation, labels: &[(String, String)]) -> (Tone, String, String) {
    use crate::inbox::Relation;
    match r {
        Relation::Served(pairs) => (Tone::Ok, t(Key::DeskRelationServed).to_string(), pairs.iter().map(|x| pair_words(&x.element, &x.address, labels)).collect::<Vec<_>>().join(", ")),
        Relation::Outside => (Tone::Warn, t(Key::DeskRelationOutside).to_string(), t(Key::DeskRelationOutsideSays).to_string()),
        Relation::TrackUnchecked(why) => (Tone::Warn, t(Key::DeskRelationTrack).to_string(), why.as_deref().map_or_else(|| t(Key::DeskRelationTrackSays).to_string(), |w| with_detail(t(Key::DeskRelationTrackSays), w))),
        Relation::ListUnread => (Tone::Grey, t(Key::DeskRelationUnread).to_string(), t(Key::DeskRelationUnreadSays).to_string()),
    }
}

fn check_tracks(ctx: &egui::Context, s: &mut Shell, me: &str) {
    let (data, me, now) = (s.data.clone(), me.to_string(), super::now());
    crate::desk_action::read(s, Some(ctx), true, crate::desk_task::Read::DeskTracksCheck, move || {
        let got = crate::served::wire_of(&data, &me).and_then(|w| crate::inbox::check_tracks(&data, &me, &crate::publish::Line::Wire(&w), w.chain_id, &w.registry, now));
        Box::new(move |s: &mut Shell| match got {
            Ok(_) => s.refusal = None,
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        })
    });
}

fn task_table(ui: &mut egui::Ui, s: &mut Shell, me: &str, queue: &[crate::inbox::InRow], days: Option<&(String, String)>) {
    let now = super::now();
    let done = reported(s, me);
    let zone = s.zone();
    let (from, to) = days.map_or(("", ""), |d| (d.0.as_str(), d.1.as_str()));
    let shown: Vec<&crate::inbox::InRow> = queue.iter().filter(|r| crate::sift::keep(zone, &[&r.note.judge, &case_name(&r.note.case), &r.note.scope_md], held_at(s, &r.note).secs(), &s.desk.task_q, from, to)).collect();
    let mut cols = vec![
        Col::new(t(Key::IdSeatAuthor)),
        Col::new(t(Key::ColCase)),
        Col::new(t(Key::DispatchDeadlineAt)),
        Col::new(t(Key::DeskColRelation)),
        Col::new(t(Key::ColState)),
    ];
    if days.is_some() {
        cols.insert(2, Col::new(t(Key::ColOnChain)));
    }
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let row_of = |r: &crate::inbox::InRow| {
        let (tone, key) = task_state(&done, &r.note, now);
        let (rtone, rword, _) = relation_word(&s.note_relation(&r.note.hash), &[]);
        let mut row = vec![
            crate::window::desk::cases::party_cell(&labels, &r.note.judge),
            Cell::Two(case_name(&r.note.case), first_line(&r.note.scope_md)),
            Cell::Mono(due(&r.note, now, zone)),
            Cell::Pill(rtone, rword),
            Cell::Pill(tone, t(key).to_string()),
            Cell::Empty,
        ];
        if days.is_some() {
            row.insert(2, Cell::Mono(super::chain_at(zone, held_at(s, &r.note))));
        }
        row
    };
    let list = galeed_ui::own::table::List { cols: &cols, head: true, clickable: true, empty: t(Key::DeskTasksNone), wide: false, generation: s.rows_gen() ^ now.wrapping_div(60) };
    let open = galeed_ui::own::table::list(ui, "desk.tasks.table", list, shown.len(), |i| row_of(&shown[i])).row.and_then(|i| shown.get(i).map(|r| r.note.hash.clone()));
    if let Some(h) = open {
        s.go(Page::Tasks);
        s.push(Frame::Task(h));
    }
}

pub fn tasks(ui: &mut egui::Ui, s: &mut Shell) {
    let Some(me) = me(s) else { return };
    let top = s.nav.top(Page::Tasks).cloned();
    leave_failed_scans(s, match &top {
        Some(Frame::Task(h)) => Some(h.as_str()),
        _ => None,
    });
    match top {
        Some(Frame::Task(h)) => return task_detail(ui, s, &me, &h),
        Some(Frame::Blocked(k)) => return blocked_detail(ui, s, &me, &k),
        _ => {}
    }
    let mut importing = false;
    let labels = [t(Key::DeskTasksInbox), t(Key::DeskBlockedOne)];
    crate::window::desk::common::tabs(ui, "desk.tasks", &labels, &[], &mut s.desk.tasks_tab);
    if s.desk.tasks_tab == 1 {
        return blocked_tab(ui, s, &me);
    }
    if let Some(f) = crate::window::desk_window::page_dropped(ui.ctx(), s, Some(crate::desk_action::DropKind::Dispatch)) {
        s.desk.import_note = f.display().to_string();
    }
    let zone = s.zone();
    let days = super::search_row(ui, zone, "desk.tasks.q", &mut s.desk.task_q, t(Key::DeskTasksSearch));
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let queue = s.inbox_queue(super::now());
    task_table(ui, s, &me, &queue, Some(&days));
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, t(Key::DeskImport), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            fm.row_with(ui, None, t(Key::DeskImportNote), "", galeed_ui::card::Value::None, |ui| {
                super::pick_inline(ui, &mut s.desk.import_note, crate::platform::Pick::File, t(Key::PickNone));
            });
            fm.field(ui, t(Key::DeskImportAudit), Some(t(Key::CommonOptional)), None, |ui, _| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| super::pick_inline(ui, &mut s.desk.import_audit, crate::platform::Pick::FileOrFolder, t(Key::PickNone)));
            });
        });
    });
    crate::window::desk::common::keys_row(ui, |ui| {
        if crate::window::desk::keys::write_key(ui, t(Key::DeskImport), galeed_ui::button::Role::Secondary, true).clicked() {
            importing = true;
        }
    });
    if importing {
        match crate::audit::archive_of(std::path::Path::new(s.desk.import_audit.trim())) {
            Ok(Some(archive)) if !s.desk.import_audit.trim().is_empty() => return import_archive(ui.ctx(), s, me.to_string(), archive),
            Err(e) if !s.desk.import_audit.trim().is_empty() => return s.fail(crate::actions::Refusal::named(e)),
            _ => {}
        }
        let (bytes, audit) = match picked_import(&s.desk.import_note, &s.desk.import_audit) {
            Ok(x) => x,
            Err(r) => {
                s.fail(r);
                return;
            }
        };
        match crate::desk_action::import_dispatch(s, me.to_string(), bytes, audit) {
            Ok(row) => {
                s.refusal = None;
                s.toast.say(t(Key::DeskImported));
                s.desk.import_note.clear();
                s.desk.import_audit.clear();
                s.push(Frame::Task(row.note.hash));
            }
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        }
    }
}

fn import_archive(ctx: &egui::Context, s: &mut Shell, me: String, archive: crate::audit::Archive) {
    let bytes = match picked_import(&s.desk.import_note, "") {
        Ok((b, _)) => b,
        Err(r) => return s.fail(r),
    };
    let wire = s.line_first();
    crate::desk_action::read(s, Some(ctx), true, crate::desk_task::Read::ArchiveAudit, move || {
        let got = crate::audit::archive_input(&archive, &wire);
        Box::new(move |s: &mut Shell| match got.and_then(|input| crate::desk_action::import_dispatch(s, me, bytes, Some(input))) {
            Ok(row) => {
                s.refusal = None;
                s.toast.say(t(Key::DeskImported));
                s.desk.import_note.clear();
                s.desk.import_audit.clear();
                s.push(Frame::Task(row.note.hash));
            }
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        })
    });
}

pub fn paper_token_words(tok: &str) -> Key {
    const FORM: [&str; 8] = ["E_UTF8", "E_JSON", "E_NUMBER", "E_DEPTH", "E_DUP_KEY", "E_KEY_CHARSET", "E_VALUE_CHARSET", "E_NOT_CANONICAL"];
    const KIND: [&str; 4] = ["E_DOC", "E_DOC_MISSING", "E_DOC_CLOSED", "E_KIND"];
    let head = tok.split(crate::lang::DETAIL_JOIN).next().unwrap_or(tok);
    if head.starts_with("E_SIG") {
        Key::CheckPaperSig
    } else if FORM.contains(&head) {
        Key::CheckPaperForm
    } else if KIND.contains(&head) {
        Key::CheckPaperKind
    } else {
        Key::CheckPaperMember
    }
}

pub fn paper_rows(c: &crate::dispatching::PaperCheck) -> Vec<(String, String)> {
    let found = |h: &Option<String>, none: Key| h.as_deref().map_or_else(|| t(none).to_string(), short);
    let mut rows = vec![(
        t(Key::CheckRowPaper).to_string(),
        match &c.paper {
            Ok(id) => format!("{} · {}", t(Key::AuditPass), short(id)),
            Err(tok) => with_detail(t(Key::CheckPaperRejected), t(paper_token_words(tok))),
        },
    )];
    rows.push((t(Key::VerdictNote).to_string(), found(&c.note, Key::PairNoteNotHere)));
    if let Some(p) = &c.pass {
        rows.push((t(Key::DoorPass).to_string(), found(p, Key::PairPassNotHere)));
    }
    rows.push((t(Key::CheckRowPair).to_string(), Key::of_pair(&c.pair).map_or_else(|| c.pair.clone(), |k| t(k).to_string())));
    rows
}

fn refusal_check_card(ui: &mut egui::Ui, s: &mut Shell, me: &str) {
    let mut go = false;
    let rows = s.desk.refusal_check.as_ref().map(paper_rows).unwrap_or_default();
    crate::window::desk::common::section(ui, t(Key::RefusalCheckTitle), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            fm.row_with(ui, None, t(Key::DeskBlockedOne), "", galeed_ui::card::Value::None, |ui| {
                super::pick_inline(ui, &mut s.desk.refusal_file, crate::platform::Pick::File, t(Key::PickNone));
            });
            for (k, v) in &rows {
                fm.row(ui, k, "", galeed_ui::card::Value::Text(v));
            }
        });
    });
    crate::window::desk::common::keys_row(ui, |ui| {
        if crate::window::desk::keys::key(ui, t(Key::DoorCheck), galeed_ui::button::Role::Secondary, !s.desk.refusal_file.trim().is_empty()).clicked() {
            go = true;
        }
    });
    if go {
        match crate::desk_action::read_picked(&s.desk.refusal_file) {
            Ok(raw) => {
                let current = match crate::moves::own_current_here(&s.data, me) {
                    galeed_papers::current::Current::Unresolved => galeed_papers::current::Current::Key(s.seat_key.clone().unwrap_or_default()),
                    known => known,
                };
                s.desk.refusal_check = Some(crate::dispatching::refusal_check(&s.data, me, &raw, &current));
            }
            Err(r) => s.fail(r),
        }
    }
}

pub fn picked_import(note: &str, audit: &str) -> Result<(Vec<u8>, Option<Value>), crate::actions::Refusal> {
    if note.trim().is_empty() {
        return Err(crate::actions::Refusal::named(DISPATCH_UNPICKED.into()));
    }
    let bytes = crate::desk_action::read_picked(note)?;
    if audit.trim().is_empty() {
        return Ok((bytes, None));
    }
    let b = crate::desk_action::read_picked(audit)?;
    let audit = galeed::json::read_open(b.as_slice()).ok_or_else(|| crate::actions::Refusal::named(super::R_UNREADABLE.into()))?;
    Ok((bytes, Some(audit)))
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_desk_import_tests.rs"]
mod import_tests;

#[cfg(test)]
#[path = "../../tests/window_desk/desk_desk_exports_tests.rs"]
mod desk_desk_exports_tests;

#[cfg(test)]
#[path = "../../tests/window_desk/pages_measured.rs"]
mod pages_measured;

#[cfg(test)]
#[path = "../../tests/window_desk/desk_desk_cards_tests.rs"]
mod cards_tests;

fn report_pick_id() -> egui::Id {
    egui::Id::new(Key::DeskReportPick as usize)
}

fn blocked_pick_id() -> egui::Id {
    egui::Id::new(Key::DeskBlockedPick as usize)
}

pub(super) fn cite_at(c: &crate::served::Cited) -> super::OnChain {
    super::OnChain::proved(c.at, super::OnChain::NoAudit)
}

fn at_of(moment: Option<u64>, note: &crate::inbox::Note) -> super::OnChain {
    super::OnChain::proved(moment, if note.audit.is_some() { super::OnChain::Unread } else { super::OnChain::NoAudit })
}

#[cfg(test)]
pub(super) fn note_at(note: &crate::inbox::Note) -> super::OnChain {
    at_of(note.moment(), note)
}

fn held_at(s: &Shell, note: &crate::inbox::Note) -> super::OnChain {
    at_of(s.note_moment(&note.hash), note)
}

#[allow(clippy::too_many_arguments)]
fn note_picker(ctx: &egui::Context, bounds: egui::Rect, s: &Shell, me: &str, id: egui::Id, anchor: egui::Rect, queue: &[&crate::inbox::InRow], here: &str, hint: &str, empty: &str) -> Option<usize> {
    if !galeed_ui::menu::is_open(ctx, id) {
        return None;
    }
    let zone = s.zone();
    let shown: Vec<(String, String, String, Option<u64>)> = queue
        .iter()
        .map(|r| {
            let at = held_at(s, &r.note);
            (format!("{} · {}", short(&r.note.judge), case_name(&r.note.case)), format!("{} · {}", procedure_name(s, me, &r.note), first_line(&r.note.scope_md)), super::chain_at(zone, at), at.secs())
        })
        .collect();
    let items: Vec<galeed_ui::menu::Item> = shown
        .iter()
        .zip(queue)
        .map(|((label, sub, trail, _), r)| galeed_ui::menu::Item::Row(galeed_ui::menu::Row { label, sub, trail, tick_right: r.note.hash == here, ..Default::default() }))
        .collect();
    let keep = |i: usize, q: &str, from: &str, to: &str| shown.get(i).zip(queue.get(i)).is_some_and(|(row, r)| crate::sift::keep(zone, &[row.0.as_str(), row.1.as_str(), r.note.judge.as_str()], row.3, q, from, to));
    super::with_dates(zone, |dates| {
        let spec = galeed_ui::pick::Spec { hint, empty, w: crate::window::desk::dims::PICK_WIDE_W, dates: Some(dates) };
        galeed_ui::pick::show_from(ctx, None, id, anchor, bounds, crate::window::desk::common::opens_left(ctx, anchor), &spec, &items, &keep)
    })
}

fn blocked_tab(ui: &mut egui::Ui, s: &mut Shell, me: &str) {
    let now = super::now();
    let queue = s.inbox_queue(now);
    let chosen = s.desk.blocked_note.clone().and_then(|h| queue.iter().find(|r| r.note.hash == h).map(|r| r.note.clone()));
    let (all_passes, pass_facts) = (s.passes_all(), s.pass_facts());
    let (mine, passes_say): (Vec<&crate::verifier_books::PassFacts>, Option<String>) = match (chosen.as_ref(), all_passes.as_ref()) {
        (None, _) => (Vec::new(), None),
        (Some(n), Ok(all)) => (all.iter().zip(pass_facts.iter()).filter(|((h, _, _), _)| h.eq_ignore_ascii_case(&n.hash)).map(|(_, f)| f).collect(), None),
        (Some(_), Err(e)) => (Vec::new(), Some(e.clone())),
    };
    let pass_ids: Vec<String> = mine.iter().map(|f| f.id.clone()).collect();
    if pass_ids.len() == 1 {
        s.desk.refusal_pass = pass_ids[0].clone();
    } else if !pass_ids.contains(&s.desk.refusal_pass) {
        s.desk.refusal_pass.clear();
    }
    let mut pick_anchor: Option<egui::Rect> = None;
    let mut sign = false;
    crate::window::desk::common::section(ui, t(Key::DeskBlockedNew), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let which = match &chosen {
                Some(n) => format!("{} · {} · {} · {}", short(&n.judge), case_name(&n.case), procedure_name(s, me, n), crate::clock::time_text(n.deadline, s.zone())),
                None => t(Key::PickNone).to_string(),
            };
            fm.with(ui, t(Key::DeskBlockedWhich), &which, |ui| {
                let key = crate::window::desk::keys::key(ui, t(Key::DeskBlockedPick), galeed_ui::button::Role::Secondary, !queue.is_empty());
                if key.clicked() {
                    galeed_ui::menu::toggle(ui.ctx(), blocked_pick_id());
                }
                pick_anchor = Some(key.rect);
            });
            if chosen.is_some() {
                if let Some(why) = &passes_say {
                    fm.free(ui, |ui| super::fault(ui, &super::refusal_sentence(&crate::actions::Refusal::named(why.clone())), "", why));
                } else if pass_ids.is_empty() {
                    fm.note(ui, t(Key::DeskBlockedNoPass));
                }
                if pass_ids.len() > 1 {
                    for f in &mine {
                        let (h, name) = (&f.id, pass_name(s, f.terms.as_ref()));
                        if crate::window::desk::common::choice(ui, fm, &name, t(Key::RailPass), s.desk.refusal_pass == *h, true) {
                            s.desk.refusal_pass = h.clone();
                        }
                    }
                }
            }
            fm.field_tall(ui, t(Key::DeskBlockedPlace), None, |ui, _| galeed_ui::input::area_hint(ui, &mut s.desk.refusal_place, 3, ""));
            let order_ok = crate::seat_desk::skeleton_cell(&s.desk.refusal_order);
            fm.field(ui, t(Key::DeskBlockedOrder), Some(t(Key::CommonOptional)), (!order_ok).then(|| (t(Key::SkeletonCellCharset), true)), |ui, _| super::field(ui, &mut s.desk.refusal_order, ""));
            fm.field(ui, t(Key::DeskBlockedPhotos), Some(t(Key::CommonOptional)), None, |ui, _| super::field(ui, &mut s.desk.refusal_photos, ""));
            let zone = s.zone();
            fm.field(ui, t(Key::DeskBlockedAt), Some(t(Key::CommonOptional)), None, |ui, _| crate::window::desk::common::moment(ui, zone, "desk.blocked.at", &mut s.desk.refusal_at));
            let at_ok = refusal_moment(&s.desk.refusal_at, now).is_some();
            let ready = !s.desk.refusal_pass.is_empty() && !s.desk.refusal_place.trim().is_empty() && order_ok && at_ok && !s.worker.busy();
            fm.keys(ui, |ui| {
                if crate::window::desk::keys::write_key(ui, t(Key::DeskBlockedSign), galeed_ui::button::Role::Guide, ready).clicked() {
                    sign = true;
                }
            });
        });
    });
    if let Some(anchor) = pick_anchor {
        let here = s.desk.blocked_note.clone().unwrap_or_default();
        if let Some(i) = note_picker(ui.ctx(), ui.clip_rect(), s, me, blocked_pick_id(), anchor, &queue.iter().collect::<Vec<_>>(), &here, t(Key::DeskBlockedPickSearch), t(Key::DeskBlockedPickEmpty)) {
            s.desk.blocked_note = queue.get(i).map(|r| r.note.hash.clone());
        }
        crate::window::desk::common::stay(ui, blocked_pick_id(), anchor);
    }
    if sign {
        s.desk.blocked_confirm = true;
    }
    if let (true, Some(n)) = (s.desk.blocked_confirm, chosen.as_ref()) {
        let rows = vec![
            (t(Key::DeskBlockedWhich).to_string(), format!("{} · {}", short(&n.judge), case_name(&n.case))),
            (t(Key::DeskBlockedPlace).to_string(), s.desk.refusal_place.trim().to_string()),
            (t(Key::DeskBlockedAt).to_string(), refusal_moment(&s.desk.refusal_at, now).map(|at| crate::clock::time_text(at, s.zone())).unwrap_or_default()),
        ];
        let raw = vec![(t(Key::RailPass).to_string(), s.desk.refusal_pass.clone())];
        let c = crate::window::desk::sheets::Confirm {
            id: "desk.blocked.confirm",
            title: t(Key::DeskBlockedConfirmTitle),
            rows: &rows,
            raw: &raw,
            details: t(Key::ToastDetail),
            note: None,
            cancel: t(Key::CfBack),
            go: t(Key::DeskBlockedConfirmGo),
            enabled: !s.worker.busy(),
            ..Default::default()
        };
        match crate::window::desk::sheets::confirm(ui.ctx(), &c) {
            Some(true) => {
                let photos = s.desk.refusal_photos.split_whitespace().map(str::to_string).collect();
                let at = refusal_moment(&s.desk.refusal_at, now).unwrap_or(now);
                let what = DeskJob::Refusal { note: n.hash.clone(), pass: s.desk.refusal_pass.clone(), at, place: s.desk.refusal_place.clone(), order: s.desk.refusal_order.clone(), photos, out: None };
                start(ui.ctx(), s, what);
            }
            Some(false) => s.desk.blocked_confirm = false,
            None => {}
        }
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let inbox = s.inbox();
    let held = inbox.as_ref().as_ref().ok();
    let list: &[crate::inbox::Kept] = held.map(|i| i.refusals.as_slice()).unwrap_or(&[]);
    let facts = s.refusal_facts();
    let cols = [Col::new(t(Key::DeskColAt)), Col::new(t(Key::ColCase)), Col::new(t(Key::DeskColPlace))];
    let row_of = |i: usize| {
        let (k, f) = (&list[i], &facts[i]);
        let case = held.and_then(|i| i.find(&k.note_hash)).map(|n| case_name(&n.case)).unwrap_or_else(|| short(&k.note_hash));
        vec![Cell::Mono(f.at.map(|a| crate::clock::time_text(a, s.zone())).unwrap_or_default()), Cell::Text(case), Cell::Note(first_line(&f.place)), Cell::Empty]
    };
    let generation = crate::window::desk::common::gen_of(s, list.len().min(facts.len()));
    let open = crate::window::desk::common::section(ui, t(Key::DeskBlockedIssued), "", |ui| crate::window::desk::common::rows(ui, "desk.blocked", &cols, true, true, t(Key::DeskBlockedNone), generation, list.len().min(facts.len()), row_of).row)
        .and_then(|i| facts.get(i).map(|f| f.id.clone()));
    if let Some(k) = open {
        s.push(Frame::Blocked(k));
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    refusal_check_card(ui, s, me);
}

pub fn refusal_moment(picked: &str, now: u64) -> Option<u64> {
    match picked.trim() {
        "" => Some(now),
        p => p.parse().ok(),
    }
}

fn task_detail(ui: &mut egui::Ui, s: &mut Shell, me: &str, hash: &str) {
    let Some(note) = s.inbox().as_ref().as_ref().ok().and_then(|i| i.find(hash)).cloned() else {
        s.back();
        return;
    };
    let now = super::now();
    let result = s.inbox_checks(&note.hash, now).unwrap_or(Value::Null);
    if scan_due(s, &note) && scan_task(Some(ui.ctx()), s, me, &note.hash) {
        s.desk.scanned.insert(note.hash.clone());
    }
    let proto = procedure_name(s, me, &note);
    let (tone, key) = task_state(&reported(s, me), &note, now);
    galeed_ui::card::hero(ui, &case_name(&note.case), &format!("{} · {proto}", with_detail(t(Key::IdSeatAuthor), crate::window::addrbook_own::book_name(s, &note.judge))), false, &[galeed_ui::card::HeroPill { words: t(key).to_string(), tone, live: false }]);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, t(Key::BasicInfo), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let _ = fm.info(ui, t(Key::DeskTaskScope), galeed_ui::card::Show::Text(&note.scope_md));
            let _ = fm.info(ui, t(Key::DeskTaskProcedure), galeed_ui::card::Show::Text(&proto));
            crate::window::addrbook_own::party_line(ui, fm, s, t(Key::IdSeatAuthor), &note.judge);
            let _ = fm.info(ui, t(Key::DispatchDeadlineAt), galeed_ui::card::Show::Mono(&due(&note, now, s.zone())));
        });
    });
    let relation = s.note_relation(&note.hash);
    let (rtone, rword, rline) = relation_word(&relation, &crate::window::desk::cases::party_labels(s).unwrap_or_default());
    let mut recheck = false;
    crate::window::desk::common::section(ui, t(Key::DeskColRelation), "", |ui| {
        galeed_ui::card::card(ui, |ui| {
            galeed_ui::width::then(ui, |ui| {
                    if matches!(relation, crate::inbox::Relation::TrackUnchecked(_)) && crate::window::desk::keys::key(ui, t(Key::DeskRelationTrackCheck), galeed_ui::button::Role::Secondary, true).clicked() {
                        recheck = true;
                    }
                }, |ui, _| (|ui: &mut egui::Ui| {
                    galeed_ui::mark::pill(ui, &rword, rtone);
                    ui.add_space(galeed_ui::tokens::S3);
                    ui.add(egui::Label::new(egui::RichText::new(&rline).font(galeed_ui::tokens::Type::Body.font()).color(c(C::Ink2))).truncate());
                })(ui)).1;
        });
    });
    if recheck {
        check_tracks(ui.ctx(), s, me);
    }
    let mut go: Option<Page> = None;
    if !note.abandoned {
        crate::window::desk::common::keys_row(ui, |ui| {
            if crate::window::desk::keys::primary(galeed_ui::page::Page::new(), ui, t(Key::DeskTaskIssue), true).clicked() {
                s.desk.pass_note = Some(note.hash.clone());
                go = Some(Page::Pass);
            }
            if crate::window::desk::keys::key(ui, t(Key::DeskReportWrite), galeed_ui::button::Role::Secondary, true).clicked() {
                s.desk.report_note = Some(note.hash.clone());
                s.desk.report_tab = 0;
                go = Some(Page::Report);
            }
        });
    }
    if let Some(g) = go {
        s.go(g);
        if g == Page::Pass {
            s.push(Frame::PassNew(note.hash.clone()));
        }
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let rows: Vec<(String, String, galeed_ui::mark::Mark)> = ["note", "pass", "clock", "ledger", "anchor", "bench"]
        .iter()
        .map(|name| {
            let c = result.get("checks").and_then(|x| x.get(name));
            let state = c.and_then(|x| x.get("state")).and_then(Value::as_str).unwrap_or_default();
            let token = c.and_then(|x| x.get("token")).and_then(Value::as_str).unwrap_or_default();
            let m = match state {
                "PASS" => galeed_ui::mark::Mark::Ok,
                "FAIL" => galeed_ui::mark::Mark::Bad,
                "UNKNOWN" => galeed_ui::mark::Mark::Warn,
                _ => galeed_ui::mark::Mark::Todo,
            };
            (crate::window::desk::member(crate::lang::Key::of_desk_check(&(name))).to_string(), if token.is_empty() { String::new() } else { super::check_token_words(token) }, m)
        })
        .collect();
    let (vt, vk) = verdict_tone(&crate::inbox::verdict_of(&result));
    crate::window::desk::common::section(ui, &format!("{} · {}", t(Key::DeskTaskSix), t(vk)), "", |ui| crate::window::desk::common::results(ui, &rows));
    let _ = vt;
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    galeed_ui::card::card(ui, |ui| {
        galeed_ui::fold::fold(ui, "desk.task.details", t(Key::ToastDetail), |ui| {
            galeed_ui::kv::kv(ui, &[(t(Key::IdSeatAuthor), galeed_ui::kv::Val::mono(&note.judge))]);
            galeed_ui::kv::kv(ui, &[(t(Key::DeskTaskHash), galeed_ui::kv::Val::mono(&note.hash))]);
            galeed_ui::kv::kv(ui, &[(t(Key::ColCase), galeed_ui::kv::Val::mono(&galeed::json::canonical_text(&note.case)))]);
            galeed_ui::kv::kv(ui, &[(t(Key::DeskTaskProtocolHash), galeed_ui::kv::Val::mono(&note.protocol))]);
            for name in ["note", "pass", "clock", "ledger", "anchor", "bench"] {
                let c = result.get("checks").and_then(|x| x.get(name));
                let state = c.and_then(|x| x.get("state")).and_then(Value::as_str).unwrap_or_default();
                let token = c.and_then(|x| x.get("token")).and_then(Value::as_str).unwrap_or_default();
                galeed_ui::kv::kv(ui, &[(crate::window::desk::member(crate::lang::Key::of_desk_check(&(name))), galeed_ui::kv::Val::mono(&format!("{state} {token}")))]);
            }
        });
    });
    if note.abandoned {
        if crate::window::desk::common::keys_row(ui, |ui| crate::window::desk::keys::key(ui, t(Key::DeskAbandonExport), galeed_ui::button::Role::Secondary, true).clicked()) {
            match crate::inbox::export_withdrawal(&s.data, me, &note.hash, None) {
                Ok(at) => s.toast.say_landed(t(Key::DeskAbandonExported), &[at]),
                Err(e) => s.fail(crate::actions::Refusal::named(e)),
            }
        }
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP * 2.0);
    galeed_ui::input::area_hint(ui, &mut s.desk.reason, 2, t(Key::DeskAbandonReason));
    crate::window::desk::common::keys_row(ui, |ui| {
        if crate::window::desk::keys::write_key(ui, t(Key::DeskAbandon), galeed_ui::button::Role::Guide, true).clicked() {
            s.desk.abandon_open = true;
        }
    });
    if s.desk.abandon_open {
        let body = vec![t(Key::DeskAbandonBody).to_string()];
        let rows = vec![(t(Key::ColCase).to_string(), case_name(&note.case)), (t(Key::IdSeatAuthor).to_string(), short(&note.judge))];
        let c = crate::window::desk::sheets::Confirm {
            id: "desk.abandon",
            title: t(Key::DeskAbandon),
            body: &body,
            rows: &rows,
            note: None,
            cancel: t(Key::CfBack),
            go: t(Key::DeskAbandon),
            enabled: !s.desk.reason.trim().is_empty() && !s.worker.busy(),
            ..Default::default()
        };
        match crate::window::desk::sheets::confirm(ui.ctx(), &c) {
            Some(true) => {
                let what = DeskJob::Abandon { note: note.hash.clone(), reason: s.desk.reason.clone(), now: super::now() };
                start(ui.ctx(), s, what);
            }
            Some(false) => s.desk.abandon_open = false,
            None => {}
        }
    }
}

fn blocked_detail(ui: &mut egui::Ui, s: &mut Shell, me: &str, key: &str) {
    let facts = s.refusal_facts();
    let Some((kept, f)) = s.inbox().as_ref().as_ref().ok().and_then(|i| i.refusals.iter().zip(facts.iter()).find(|(_, f)| f.id.eq_ignore_ascii_case(key)).map(|(k, f)| (k.clone(), f.clone()))) else {
        return super::gone(ui);
    };
    let (note, bytes) = (kept.note_hash.clone(), kept.bytes.clone());
    let place = f.place.clone();
    let inbox = s.inbox();
    let held = inbox.as_ref().as_ref().ok();
    let case = held.and_then(|i| i.find(&note)).map(|n| case_name(&n.case)).unwrap_or_else(|| short(&note));
    galeed_ui::card::hero(ui, &first_line(&place), &format!("{} · {case}", t(Key::DeskBlockedOne)), false, &[galeed_ui::card::HeroPill { words: t(Key::DeskBlockedSigned).to_string(), tone: galeed_ui::palette::Tone::Ok, live: false }]);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, t(Key::BasicInfo), "", |ui| {
        galeed_ui::card::card(ui, |ui| {
            let at = f.at.map(|x| crate::clock::time_text(x, s.zone())).unwrap_or_else(|| t(Key::DeskBlockedUnpaired).to_string());
            galeed_ui::kv::kv(ui, &[(t(Key::DeskColAt), galeed_ui::kv::Val::mono(&at))]);
            galeed_ui::kv::kv(ui, &[(t(Key::ColCase), galeed_ui::kv::Val::text(&case))]);
            galeed_ui::kv::kv(ui, &[(t(Key::DeskBlockedPlace), galeed_ui::kv::Val::text(&place))]);
            galeed_ui::kv::kv(ui, &[(t(Key::DeskBlockedPhotosN), galeed_ui::kv::Val::text(&f.photos.to_string()))]);
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    galeed_ui::card::card(ui, |ui| {
        galeed_ui::fold::fold(ui, "desk.blocked.details", t(Key::ToastDetail), |ui| {
            galeed_ui::kv::kv(ui, &[(t(Key::DeskTaskHash), galeed_ui::kv::Val::mono(&note))]);
            galeed_ui::kv::kv(ui, &[(t(Key::DeskBlockedBytes), galeed_ui::kv::Val::mono(String::from_utf8_lossy(&bytes).into_owned()))]);
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let mut export = false;
    let mut resign = false;
    let former = f.signer.as_deref().is_some_and(|k| !s.key().is_some_and(|c| c.eq_ignore_ascii_case(k)));
    crate::window::desk::common::keys_row(ui, |ui| {
        if crate::window::desk::keys::key(ui, t(Key::DeskBlockedExport), galeed_ui::button::Role::Secondary, kept.pass.is_some()).clicked() {
            export = true;
        }
        if former && crate::window::desk::keys::write_key(ui, t(Key::DeskBlockedResign), galeed_ui::button::Role::Secondary, kept.pass.is_some() && !s.worker.busy()).clicked() {
            resign = true;
        }
    });
    if resign {
        let v = galeed::json::read_open(&bytes).unwrap_or(Value::Null);
        let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let at = match v.get(galeed_cli::names::D_AT) {
            Some(Value::Int(x)) => *x,
            _ => 0,
        };
        let photos = match v.get(galeed_cli::names::D_PHOTOS) {
            Some(Value::Arr(a)) => a.iter().filter_map(Value::as_str).map(str::to_string).collect(),
            _ => Vec::new(),
        };
        let pass = kept.pass.as_ref().map(|p| crate::passes::Issued { pass: p.clone(), card: Vec::new() }.hash()).unwrap_or_default();
        let what = DeskJob::Refusal { note: note.clone(), pass, at, place: text(galeed_cli::names::D_PLACE_MD), order: text(galeed_cli::names::D_ORDER_REF), photos, out: None };
        start(ui.ctx(), s, what);
    }
    if export {
        match crate::inbox::export_refusal(&s.data, me, &kept) {
            Ok(at) => s.toast.say_landed(t(Key::DeskBlockedExported), &[at]),
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        }
    }
}

pub fn passes(ui: &mut egui::Ui, s: &mut Shell) {
    let Some(me) = me(s) else { return };
    if let Some(Frame::PassNew(h)) = s.nav.top(Page::Pass).cloned() {
        return pass_new(ui, s, &me, &h);
    }
    let now = super::now();
    let done = reported(s, &me);
    let tasks = s.inbox_queue(now);
    let queue: Vec<&crate::inbox::InRow> = tasks.iter().filter(|r| task_state(&done, &r.note, now).1 == STATE_TODO).collect();
    let zone = s.zone();
    let (from, to) = super::search_row(ui, zone, "desk.pass.q", &mut s.desk.pass_q, t(Key::DeskBlockedPickSearch));
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let shown: Vec<&crate::inbox::InRow> = queue.iter().copied().filter(|r| crate::sift::keep(zone, &[&r.note.judge, &case_name(&r.note.case), &procedure_name(s, &me, &r.note)], held_at(s, &r.note).secs(), &s.desk.pass_q, &from, &to)).collect();
    let cols = [Col::new(t(Key::IdSeatAuthor)), Col::new(t(Key::ColCase)), Col::new(t(Key::DeskTaskProcedure)), Col::new(t(Key::ColOnChain)), Col::new(t(Key::DispatchDeadlineAt))];
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let row_of = |i: usize| {
        let r = shown[i];
        vec![crate::window::desk::cases::party_cell(&labels, &r.note.judge), Cell::Text(case_name(&r.note.case)), Cell::Note(procedure_name(s, &me, &r.note)), Cell::Mono(super::chain_at(zone, held_at(s, &r.note))), Cell::Mono(due(&r.note, now, zone)), Cell::Empty]
    };
    let generation = crate::window::desk::common::gen_of(s, (&s.desk.pass_q, &from, &to, shown.len(), now / 60));
    if let Some(h) = crate::window::desk::common::rows(ui, "desk.pass.todo", &cols, true, true, t(Key::DeskPassNone), generation, shown.len(), row_of).row.and_then(|i| shown.get(i).map(|r| r.note.hash.clone())) {
        s.desk.pass_note = Some(h.clone());
        s.push(Frame::PassNew(h));
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let (all, all_says) = split((*s.passes_all()).clone());
    let inbox = s.inbox();
    let held = inbox.as_ref().as_ref().ok();
    if let Some(why) = &all_says {
        super::fault(ui, &super::refusal_sentence(&crate::actions::Refusal::named(why.clone())), "", why);
    }
    let cols = [Col::new(t(Key::DeskPassOrder)), Col::new(t(Key::ColCase)), Col::new(t(Key::RosterExpires)), Col::new(t(Key::DeskPassColN)), Col::new(t(Key::ColState))];
    let mut seen_pairs: Vec<&str> = Vec::new();
    let now = super::now();
    let current = s.key().unwrap_or_default().to_ascii_lowercase();
    let pass_facts = s.pass_facts();
    let rows: Vec<(String, Option<(u64, u64, String)>, bool, String)> = all
        .iter()
        .zip(pass_facts.iter())
        .rev()
        .filter(|((_, _, pair), _)| {
            let first = pair.is_empty() || !seen_pairs.contains(&pair.as_str());
            seen_pairs.push(pair.as_str());
            first
        })
        .map(|((note, _, pair), f)| {
            let shut = f.terms.as_ref().is_some_and(|(_, to, _)| *to >= now) && f.signer.as_ref().is_some_and(|k| *k != current);
            (note.clone(), f.terms.clone(), shut, pair.clone())
        })
        .collect();
    let row_of = |i: usize| {
        let (note, terms, shut, pair) = &rows[i];
        let (window, order) = terms.clone().map_or((String::new(), String::new()), |(from, to, order)| (format!("{} – {}", crate::clock::time_text(from, s.zone()), crate::clock::time_text(to, s.zone())), order));
        let case = held.and_then(|i| i.find(note)).map(|n| case_name(&n.case)).unwrap_or_else(|| short(note));
        vec![Cell::Mono(if order.is_empty() { "—".to_string() } else { order }), Cell::Text(case), Cell::Mono(window), Cell::Text(if pair.is_empty() { "1" } else { "2" }.to_string()), Cell::Text(if *shut { t(Key::DeskPassShut).to_string() } else { String::new() })]
    };
    let generation = crate::window::desk::common::gen_of(s, rows.len());
    let mut again: Option<usize> = None;
    crate::window::desk::common::section(ui, &fill1(Key::DeskPassIssued, &(all.len()).to_string()), "", |ui| {
        again = crate::window::desk::common::past_table(ui, "desk.pass.issued", &cols, generation, rows.len(), row_of, true, t(Key::DeskPassIssuedNone), &[]).0.filter(|i| rows.get(*i).is_some_and(|r| r.2));
        if let Some(d) = s.desk.last.as_ref().filter(|d| d.what == crate::work::DeskWhat::Pass && d.ok) {
            ui.add_space(galeed_ui::tokens::S3);
            for f in &d.files {
                let _ = galeed_ui::drop::file_row(ui, &file_name(f), &file_name(f), "PDF", false, "");
            }
            galeed_ui::fold::fold(ui, "desk.pass.details", t(Key::ToastDetail), |ui| {
                for f in &d.files {
                    galeed_ui::kv::kv(ui, &[(t(Key::DeskPassDir), galeed_ui::kv::Val::mono(&f.display().to_string()))]);
                }
            });
        }
    });
    if let Some((note, Some((from, to, order)), _, _)) = again.and_then(|i| rows.get(i)).cloned() {
        let what = DeskJob::PassIssue { note, from, to, order, second: None, dir: None, zone: s.zone(), out: Vec::new() };
        start(ui.ctx(), s, what);
    }
}

const PASS_DEFAULT: u64 = 48 * 3600;

fn pass_new(ui: &mut egui::Ui, s: &mut Shell, me: &str, hash: &str) {
    let Some(note) = s.inbox().as_ref().as_ref().ok().and_then(|i| i.find(hash)).cloned() else {
        s.back();
        return;
    };
    if s.desk.pass_done {
        s.desk.pass_done = false;
        s.back();
        return;
    }
    let now = super::now();
    if s.desk.pass_until.trim().is_empty() {
        s.desk.pass_until = ((now + PASS_DEFAULT) / 60 * 60).to_string();
    }
    galeed_ui::card::hero(ui, &case_name(&note.case), &format!("{} · {} · {}", short(&note.judge), procedure_name(s, me, &note), with_detail(t(Key::DispatchDeadlineAt), crate::clock::time_text(note.deadline, s.zone()))), false, &[]);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, t(Key::DeskPassForm), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            let zone = s.zone();
            fm.row_with(ui, None, t(Key::RosterExpires), "", galeed_ui::card::Value::None, |ui| { crate::window::desk::common::row_control(ui, |ui| {
                crate::window::desk::common::moment(ui, zone, "desk.pass.until", &mut s.desk.pass_until);
            }); });
            let cell = |v: &str| (!crate::seat_desk::skeleton_cell(v)).then(|| (t(Key::SkeletonCellCharset), true));
            let said = cell(&s.desk.pass_order);
            fm.field(ui, t(Key::DeskPassOrder), Some(t(Key::CommonOptional)), said, |ui, _| super::field(ui, &mut s.desk.pass_order, ""));
            let mut two = usize::from(s.desk.pass_two);
            fm.row_with(ui, None, t(Key::DeskPassColN), "", galeed_ui::card::Value::None, |ui| {
                let seg = [t(Key::DeskPassOne), t(Key::DeskPassTwo)];
                crate::window::desk::common::segmented(ui, "desk.pass.count", &seg, &[], &[], &mut two);
            });
            s.desk.pass_two = two == 1;
            if s.desk.pass_two {
                let said = cell(&s.desk.pass_order2);
                fm.field(ui, t(Key::DeskPassOrder2), Some(t(Key::CommonOptional)), said, |ui, _| super::field(ui, &mut s.desk.pass_order2, ""));
            }
            fm.field(ui, t(Key::DeskPassDir), Some(t(Key::CommonOptional)), None, |ui, _| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| super::pick_inline(ui, &mut s.desk.pass_dir, crate::platform::Pick::Folder, t(Key::PickLastUsed)));
            });
        });
    });
    let until = s.desk.pass_until.trim().parse::<u64>().ok();
    crate::window::desk::common::keys_row(ui, |ui| {
        if crate::window::desk::keys::write_key(ui, t(Key::DeskBlockedConfirmGo), galeed_ui::button::Role::Guide, until.is_some() && !s.worker.busy()).clicked() {
            s.desk.pass_confirm = true;
        }
    });
    if !s.desk.pass_confirm {
        return;
    }
    let Some(until) = until else {
        s.desk.pass_confirm = false;
        return;
    };
    let rows = vec![
        (t(Key::LedgerKindGaleedDispatch1).to_string(), format!("{} · {}", short(&note.judge), case_name(&note.case))),
        (t(Key::RosterExpires).to_string(), crate::clock::time_text(until, s.zone())),
        (t(Key::DeskPassColN).to_string(), t(if s.desk.pass_two { Key::DeskPassTwo } else { Key::DeskPassOne }).to_string()),
    ];
    let c = crate::window::desk::sheets::Confirm {
        id: "desk.pass.confirm",
        title: t(Key::DeskPassConfirmTitle),
        rows: &rows,
        note: None,
        cancel: t(Key::CfBack),
        go: t(Key::DeskBlockedConfirmGo),
        enabled: !s.worker.busy() && pass_orders_ok(s),
        ..Default::default()
    };
    match crate::window::desk::sheets::confirm(ui.ctx(), &c) {
        Some(true) => {
            let second = s.desk.pass_two.then(|| (now, until, s.desk.pass_order2.clone()));
            let dir = (!s.desk.pass_dir.trim().is_empty()).then(|| std::path::PathBuf::from(s.desk.pass_dir.trim()));
            let what = DeskJob::PassIssue { note: note.hash.clone(), from: now, to: until, order: s.desk.pass_order.clone(), second, dir, zone: s.zone(), out: Vec::new() };
            start(ui.ctx(), s, what);
        }
        Some(false) => s.desk.pass_confirm = false,
        None => {}
    }
}

pub fn report(ui: &mut egui::Ui, s: &mut Shell) {
    let Some(me) = me(s) else { return };
    if let Some(Frame::Procedure(h)) = s.nav.top(Page::Report).cloned() {
        return procedure_detail(ui, s, &me, &h);
    }
    let labels = [t(Key::DeskReportWrite), t(Key::DeskHomeProcedures)];
    crate::window::desk::common::tabs(ui, "desk.report", &labels, &[], &mut s.desk.report_tab);
    if s.desk.report_tab == 1 {
        return procedures(ui, s, &me);
    }
    let now = super::now();
    let note = s.desk.report_note.clone().and_then(|h| s.inbox().as_ref().as_ref().ok().and_then(|i| i.find(&h)).cloned());
    let pressed = super::toolbar_key_as(s, t(Key::DeskReportSign), SLOT_SIGN, galeed_ui::button::Role::Guide);
    let signing = pressed && note.is_some() && !s.desk.body.trim().is_empty();
    if pressed && !signing {
        s.fail(crate::actions::Refusal::named(REPORT_INCOMPLETE.into()));
    }
    let Some(note) = note else {
        let done = reported(s, &me);
        let tasks = s.inbox_queue(now);
        let queue: Vec<&crate::inbox::InRow> = tasks.iter().filter(|r| task_state(&done, &r.note, now).1 == STATE_TODO).collect();
        let mut anchor: Option<egui::Rect> = None;
        crate::window::desk::common::section(ui, t(Key::DeskReportPick), "", |ui| {
            galeed_ui::card::card(ui, |ui| {
                galeed_ui::width::then(ui, |ui| {
                        let key = crate::window::desk::keys::key(ui, t(Key::DeskReportPick), galeed_ui::button::Role::Secondary, !queue.is_empty());
                        if key.clicked() {
                            galeed_ui::menu::toggle(ui.ctx(), report_pick_id());
                        }
                        anchor = Some(key.rect);
                    }, |ui, _| (|ui: &mut egui::Ui| {
                        galeed_ui::paint::text(ui, &(t(if queue.is_empty() { Key::DeskTasksNone } else { Key::PickNone })), galeed_ui::tokens::Type::Body, c(C::Ink3));
                    })(ui)).1;
            });
        });
        if let Some(a) = anchor {
            if let Some(i) = note_picker(ui.ctx(), ui.clip_rect(), s, &me, report_pick_id(), a, &queue, "", t(Key::DeskTasksSearch), t(Key::DeskReportEmpty)) {
                s.desk.report_note = queue.get(i).map(|r| r.note.hash.clone());
                s.desk.last = None;
            }
            crate::window::desk::common::stay(ui, report_pick_id(), a);
        }
        return;
    };
    if let Some(f) = crate::window::desk_window::page_dropped(ui.ctx(), s, Some(crate::desk_action::DropKind::Report)) {
        s.desk.body = f.display().to_string();
    }
    let required = s.protocol(&note.protocol).map(|p| p.items).unwrap_or_default();
    s.desk.items.retain(|(k, _)| required.contains(k));
    for it in &required {
        if !s.desk.items.iter().any(|(k, _)| k == it) {
            s.desk.items.push((it.clone(), String::new()));
        }
    }
    let now_secs = crate::window::desk::now();
    if s.desk.kits_shown.as_ref().is_none_or(|k| k.stale(&s.data, &me, &s.desk.kit_dir, now_secs)) {
        s.desk.kits_shown = Some(crate::zikaron::shown(&s.data, &me, &s.desk.kit_dir, now_secs));
    }
    let shown = s.desk.kits_shown.clone().expect("read just above");
    let (zk, found, kits) = (shown.settings_dir.clone(), shown.found.clone(), shown.kits.clone());
    let mut check = false;
    let mut other = false;
    let context = format!("{} · {} · {}", case_name(&note.case), short(&note.judge), with_detail(t(Key::DispatchDeadlineAt), crate::clock::time_text(note.deadline, s.zone())));
    galeed_ui::width::then(ui, |ui| {
            if crate::window::desk::keys::key(ui, t(Key::DeskReportOther), galeed_ui::button::Role::Plain, true).clicked() {
                other = true;
            }
        }, |ui, _| (|ui: &mut egui::Ui| {
            ui.add(egui::Label::new(egui::RichText::new(context).font(galeed_ui::tokens::Type::Note.font()).color(c(C::Ink2))).truncate());
        })(ui)).1;
    if other {
        s.desk.report_note = None;
        s.desk.last = None;
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    galeed_ui::card::two_cols(ui, galeed_ui::tokens::SIDE_W, galeed_ui::tokens::MAIN_MIN_W, |ui, pane| match pane {
        galeed_ui::card::Side::Main => {
            crate::window::desk::common::section(ui, t(Key::RailReport), "", |ui| {
                galeed_ui::card::form(ui, |ui, fm| {
                    fm.field_tall(ui, t(Key::DeskReportBody), None, |ui, _| {
                        if s.desk.body.trim().is_empty() {
                            let ask = crate::window::desk::common::drop_zone(ui, "desk.report.drop", t(Key::DeskHomeDrop), None, 96.0);
                            if let Some(got) = crate::window::desk::common::pick_at(ui.ctx(), egui::Id::new(Key::DeskReportPick as usize), ask.then_some(crate::platform::Pick::File)) {
                                s.desk.body = got;
                            }
                        } else {
                            let name = galeed_ui::width::file_name(&s.desk.body);
                            if galeed_ui::drop::file_row(ui, "desk.report.body", &name, "", false, t(Key::SettingsRotateGo)) {
                                s.desk.body.clear();
                            }
                        }
                    });
                    fm.field_tall(ui, t(Key::TenureSucceedNote), None, |ui, _| galeed_ui::input::area_hint(ui, &mut s.desk.note_md, 3, ""));
                });
            });
            ui.add_space(galeed_ui::tokens::CARD_GAP);
            crate::window::desk::common::section(ui, t(Key::VerdictKit), "", |ui| {
                galeed_ui::card::form(ui, |ui, fm| {
                    if crate::window::desk::common::choice(ui, fm, t(Key::DeskReportKitNone), "", s.desk.kit_pick == KitPick::None, true) {
                        s.desk.kit_pick = KitPick::None;
                    }
                    for (i, k) in kits.iter().enumerate() {
                        let note_md = k.get("note_md").and_then(Value::as_str).unwrap_or_default();
                        let n = match k.get("contents") {
                            Some(Value::Arr(a)) => a.len(),
                            _ => 0,
                        };
                        let when = match k.get("created") {
                            Some(Value::Int(x)) => crate::clock::time_text(*x, s.zone()),
                            _ => String::new(),
                        };
                        let trailing = format!("{when} · {}", fill1(Key::DeskReportKitDigests, &(n).to_string()));
                        let id = k.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
                        if crate::window::desk::common::choice(ui, fm, note_md, &trailing, s.desk.kit_pick == KitPick::Listed(id.clone()), true) {
                            s.desk.kit_pick = KitPick::Listed(id);
                        }
                        if let Some(Some(r)) = shown.marks.get(i) {
                            fm.free(ui, |ui| crate::window::desk::kit_mark(ui, r, None));
                        }
                    }
                    if crate::window::desk::common::choice(ui, fm, t(Key::DeskReportKitDir), "", s.desk.kit_pick == KitPick::Dir, true) {
                        s.desk.kit_pick = KitPick::Dir;
                    }
                    if kit_choice(&s.desk.kit_pick, &kits, &s.desk.kit_dir).is_err() {
                        fm.free(ui, |ui| crate::window::desk::common::fault_line(ui, t(Key::RefusalReportKitGone)));
                    }
                    if s.desk.kit_pick == KitPick::Dir {
                        fm.free(ui, |ui| {
                            super::pick_path(ui, &mut s.desk.kit_dir, crate::platform::Pick::Folder);
                            if let Some(r) = shown.manual.as_ref() {
                                crate::window::desk::kit_mark(ui, r, None);
                            }
                        });
                    }
                    if let Some(absent) = found.absent() {
                        fm.note(ui, &crate::window::desk::member(crate::lang::Key::of_desk_zikaron(&(absent))));
                    }
                });
            });
            if !required.is_empty() {
                ui.add_space(galeed_ui::tokens::CARD_GAP);
                crate::window::desk::common::section(ui, t(Key::DeskReportItems), "", |ui| {
                    galeed_ui::card::form(ui, |ui, fm| {
                        for (k, v) in s.desk.items.iter_mut() {
                            fm.free(ui, |ui| crate::window::desk::common::field(ui, k.as_str(), None, |ui| galeed_ui::input::mono(ui, v, t(Key::DeskReportItemsTo))));
                        }
                    });
                });
            }
        }
        galeed_ui::card::Side::Side => {
            let gate = last_for(s, Some(note.hash.as_str())).and_then(|d| d.gate.clone());
            crate::window::desk::common::section(ui, t(Key::LedgerHealthChecks), "", |ui| {
                crate::window::desk::common::results(ui, &gate_rows(gate.as_ref()));
                ui.add_space(galeed_ui::tokens::S3);
                galeed_ui::card::form(ui, |ui, fm| {
                    for c in &gate_candidates(gate.as_ref()) {
                        if crate::window::desk::common::choice(ui, fm, &galeed_ui::card::short(c), t(Key::DeskGateRecipient), s.desk.recipient.trim() == c.as_str(), true) {
                            s.desk.recipient = c.clone();
                        }
                    }
                    fm.free(ui, |ui| crate::window::desk::common::field(ui, t(Key::DeskReportDir), Some(t(Key::CommonOptional)), |ui| super::pick_path_or(ui, &mut s.desk.report_dir, crate::platform::Pick::Folder, t(Key::PickLastUsed))));
                    fm.keys(ui, |ui| {
                        if crate::window::desk::keys::key(ui, t(Key::LedgerHealthGo), galeed_ui::button::Role::Secondary, !s.desk.body.trim().is_empty() && !s.worker.busy()).clicked() {
                            check = true;
                        }
                    });
                });
            });
            let signed_pack = s.reports_signed().as_ref().as_ref().ok().and_then(|v| v.iter().rev().find(|(h, _, _)| h.eq_ignore_ascii_case(&note.hash)).cloned());
            if let Some((_, pack, at)) = signed_pack {
                ui.add_space(galeed_ui::tokens::CARD_GAP);
                crate::window::desk::common::section(ui, t(Key::DeskReportSigned), "", |ui| {
                    galeed_ui::card::card(ui, |ui| {
                        galeed_ui::kv::kv(ui, &[(t(Key::DeskReportSignedAt), galeed_ui::kv::Val::mono(&crate::clock::time_text(at, s.zone())))]);
                        let sent = last_for(s, Some(note.hash.as_str())).filter(|d| d.what == crate::work::DeskWhat::Sign && d.ok).cloned();
                        if let Some(d) = &sent {
                            for f in &d.files {
                                let _ = galeed_ui::drop::file_row(ui, &file_name(f), &file_name(f), "", false, "");
                            }
                        }
                        let open = crate::reports::case_on_chain(&note).is_some();
                        let landed = crate::duty::committed_block(&s.duty_extra, &note.hash);
                        if let Some(block) = landed {
                            galeed_ui::kv::kv(ui, &[(t(Key::DeskReportOnChain), galeed_ui::kv::Val::mono(&fill1(Key::VerdictAtBlock, &block.to_string())))]);
                        }
                        let state = match last_for(s, Some(note.hash.as_str())).filter(|d| d.what == crate::work::DeskWhat::Commit) {
                            _ if s.worker.busy() => crate::window::desk::keys::Long::Busy(None),
                            Some(d) if d.ok => crate::window::desk::keys::Long::Done,
                            Some(_) => crate::window::desk::keys::Long::Failed,
                            None => crate::window::desk::keys::Long::Idle,
                        };
                        if open && landed.is_none() && crate::window::desk::keys::long_key(galeed_ui::page::Page::new(), ui, t(Key::DeskReportCommit), state) {
                            let what = DeskJob::ReportCommit { note: note.hash.clone(), wire: s.line_on(crate::reports::case_on_chain(&note).map_or(0, |(c, _, _)| c)) };
                            start(ui.ctx(), s, what);
                        }
                        if !open {
                            galeed_ui::paint::text(ui, &t(Key::RefusalReportCaseNotOnChain), galeed_ui::tokens::Type::Small, c(C::Ink3));
                        }
                        galeed_ui::fold::fold(ui, "desk.report.pack", t(Key::ToastDetail), |ui| {
                            galeed_ui::kv::kv(ui, &[(t(Key::DeskReportPack), galeed_ui::kv::Val::mono(&pack))]);
                            if let Some(d) = &sent {
                                for f in &d.files {
                                    galeed_ui::kv::kv(ui, &[(t(Key::DeskReportDir), galeed_ui::kv::Val::mono(&f.display().to_string()))]);
                                }
                            }
                        });
                    });
                });
            }
        }
    });
    let kit_choice = match kit_choice(&s.desk.kit_pick, &kits, &s.desk.kit_dir) {
        Ok(k) => k,
        Err(why) => {
            if check || signing {
                s.fail(crate::actions::Refusal::named(why.into()));
            }
            return;
        }
    };
    let draft = crate::reports::Draft {
        body: std::path::PathBuf::from(s.desk.body.trim()),
        note_md: s.desk.note_md.clone(),
        items: s.desk.items.clone(),
        recipient: chosen_recipient(s, &note.hash),
    };
    if check {
        let what = DeskJob::ReportGate { note: note.hash.clone(), draft: draft.clone(), kit: kit_choice.clone(), zikaron: zk.clone(), now: super::now(), wire: Some(s.line_on(crate::reports::case_on_chain(&note).map_or(0, |(c, _, _)| c))) };
        start(ui.ctx(), s, what);
    }
    if signing {
        s.desk.sign_confirm = true;
    }
    if !s.desk.sign_confirm {
        return;
    }
    let file = galeed_ui::width::file_name(&s.desk.body);
    let (with, with_raw) = match &kit_choice {
        crate::reports::Kit::None => (t(Key::DeskReportKitNone).to_string(), None),
        crate::reports::Kit::Listed(id) => (kits.iter().find(|k| k.get("id").and_then(Value::as_str) == Some(id.as_str())).and_then(|k| k.get("note_md")).and_then(Value::as_str).unwrap_or_default().to_string(), Some(id.clone())),
        crate::reports::Kit::Dir(d) => (file_name(d), Some(d.display().to_string())),
    };
    let mut raw = vec![(t(Key::DeskTaskHash).to_string(), note.hash.clone())];
    if let Some(r) = with_raw {
        raw.push((t(Key::VerdictKit).to_string(), r));
    }
    let rows = vec![
        (t(Key::ColCase).to_string(), case_name(&note.case)),
        (t(Key::DeskGateRecipient).to_string(), last_for(s, Some(note.hash.as_str())).and_then(|d| d.gate.as_ref()).and_then(|g| g.get("recipient")).and_then(Value::as_str).map_or_else(|| "—".to_string(), galeed_ui::card::short)),
        (t(Key::DeskReportBody).to_string(), file),
        (t(Key::VerdictKit).to_string(), with),
    ];
    let c = crate::window::desk::sheets::Confirm {
        id: "desk.report.confirm",
        title: t(Key::DeskReportSign),
        rows: &rows,
        raw: &raw,
        details: t(Key::ToastDetail),
        note: Some((t(Key::DeskReportConfirmNote), false)),
        cancel: t(Key::CfBack),
        go: t(Key::DeskBlockedConfirmGo),
        enabled: !s.worker.busy(),
        ..Default::default()
    };
    match crate::window::desk::sheets::confirm(ui.ctx(), &c) {
        Some(true) => {
            s.desk.sign_confirm = false;
            let dir = (!s.desk.report_dir.trim().is_empty()).then(|| std::path::PathBuf::from(s.desk.report_dir.trim()));
            let what = DeskJob::ReportSign { note: note.hash.clone(), draft, kit: kit_choice, zikaron: zk, now: super::now(), dir, wire: Some(s.line_on(crate::reports::case_on_chain(&note).map_or(0, |(c, _, _)| c))) };
            start(ui.ctx(), s, what);
        }
        Some(false) => s.desk.sign_confirm = false,
        None => {}
    }
}

pub fn pick_words(pick: Option<&str>, reason: Option<&str>) -> String {
    match (pick, reason) {
        (Some(galeed_evidence::Pick::ONE), _) => t(Key::PickOne).to_string(),
        (Some(galeed_evidence::Pick::CANDIDATES), Some(r)) => crate::lang::fill1(Key::PickCandidates, t(match r {
            "fork" => Key::PickReasonFork,
            "gap" => Key::PickReasonGap,
            _ => Key::PickReasonBroken,
        })),
        (Some(galeed_evidence::Pick::NONE), _) => t(Key::PickNoBinding).to_string(),
        _ => t(Key::PickUnread).to_string(),
    }
}

pub fn chosen_recipient(s: &Shell, note: &str) -> Option<String> {
    let chosen = s.desk.recipient.trim();
    gate_candidates(last_for(s, Some(note)).and_then(|d| d.gate.as_ref())).into_iter().find(|c| !chosen.is_empty() && c == chosen)
}

pub fn gate_candidates(g: Option<&Value>) -> Vec<String> {
    match g.and_then(|g| g.get("candidates")) {
        Some(Value::Arr(c)) => c.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        _ => Vec::new(),
    }
}

fn gate_rows(g: Option<&Value>) -> Vec<(String, String, galeed_ui::mark::Mark)> {
    let Some(g) = g else {
        let not_yet = t(Key::U3AuditChipNever).to_string();
        return [Key::DeskGateItems, Key::DeskGatePair, Key::DeskGateRecipient, Key::DeskGateOnTime].iter().map(|k| (t(*k).to_string(), not_yet.clone(), galeed_ui::mark::Mark::Todo)).collect();
    };
    let b = |k: &str| g.get(k) == Some(&Value::Bool(true));
    let mark = |ok: bool| if ok { galeed_ui::mark::Mark::Ok } else { galeed_ui::mark::Mark::Bad };
    let items: Vec<String> = match g.get("items") {
        Some(Value::Arr(items)) => items.iter().filter(|it| it.get("ok") != Some(&Value::Bool(true))).map(|it| format!("{} → {}", it.get("item").and_then(Value::as_str).unwrap_or_default(), it.get("to").and_then(Value::as_str).unwrap_or_default())).collect(),
        _ => Vec::new(),
    };
    let pair = g.get("pair").and_then(Value::as_str).unwrap_or_default();
    let recipient = g.get("recipient").and_then(Value::as_str).unwrap_or_default();
    let pick = g.get("pick");
    let mut said = pick_words(pick.and_then(|p| p.get("pick")).and_then(Value::as_str), pick.and_then(|p| p.get("reason")).and_then(Value::as_str));
    if let Some(Value::Arr(h)) = pick.and_then(|p| p.get(crate::reports::PICK_HOLES)) {
        let holes: Vec<&str> = h.iter().filter_map(Value::as_str).collect();
        if !holes.is_empty() {
            said = format!("{said} · {}", holes.join(" · "));
        }
    }
    if let Some(key) = g.get(crate::reports::RECIPIENT_REFUSED).and_then(Value::as_str).and_then(crate::actions::refusal_key) {
        said = t(key).to_string();
    }
    let late = b("late");
    vec![
        (t(Key::DeskGateItems).to_string(), items.join(" · "), if b("itemsOk") { galeed_ui::mark::Mark::Ok } else { galeed_ui::mark::Mark::Warn }),
        (t(Key::DeskGatePair).to_string(), String::new(), mark(pair == "PAIRED")),
        (t(Key::DeskGateRecipient).to_string(), if recipient.is_empty() { said } else { format!("{said} · {}", galeed_ui::card::short(recipient)) }, mark(b("recipientOk"))),
        (t(if late { Key::DeskGateLate } else { Key::DeskGateOnTime }).to_string(), String::new(), if late { galeed_ui::mark::Mark::Warn } else { galeed_ui::mark::Mark::Ok }),
    ]
}

fn procedures(ui: &mut egui::Ui, s: &mut Shell, me: &str) {
    if s.desk.editing.take().is_some() {
        s.desk.proto_name.clear();
        s.desk.proto_scene.clear();
        s.desk.proto_text.clear();
        s.desk.proto_items.clear();
    }
    let rows = (*s.protocols_table()).clone().unwrap_or_default();
    let q = s.desk.flow_q.trim().to_lowercase();
    let shown: Vec<&(crate::protocols::Row, bool)> = rows.iter().filter(|(r, _)| q.is_empty() || format!("{} {}", r.protocol.name, r.protocol.scene).to_lowercase().contains(&q)).collect();
    let cols = [Col::new(t(Key::ReadNetName)), Col::new(t(Key::DeskProcedureScene)), Col::new(t(Key::ColState))];
    let row_of = |i: usize| {
        let (r, used) = shown[i];
        vec![Cell::Text(r.protocol.name.clone()), Cell::Note(r.protocol.scene.clone()), if *used { Cell::Pill(galeed_ui::palette::Tone::Ok, t(Key::DeskProcedureInUse).to_string()) } else { Cell::Pill(galeed_ui::palette::Tone::Grey, t(Key::DeskProcedureDraft).to_string()) }, Cell::Empty]
    };
    let w = ui.available_width();
        galeed_ui::input::search(ui, &mut s.desk.flow_q, t(Key::DeskProceduresSearch), w);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let generation = crate::window::desk::common::gen_of(s, (&q, shown.len()));
    let open = crate::window::desk::common::rows(ui, "desk.procedures", &cols, true, true, t(Key::DeskProceduresNone), generation, shown.len(), row_of).row.and_then(|i| shown.get(i).map(|(r, _)| r.hash.clone()));
    if let Some(h) = open {
        if let Ok(pr) = s.protocol(&h) {
            (s.desk.proto_name, s.desk.proto_scene, s.desk.proto_text, s.desk.proto_items) = (pr.name, pr.scene, pr.text_md, pr.items.join("\n"));
        }
        s.desk.editing = Some(h.clone());
        s.push(Frame::Procedure(h));
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    editor(ui, s, me, None, false);
}

fn procedure_detail(ui: &mut egui::Ui, s: &mut Shell, me: &str, hash: &str) {
    let Ok(pr) = s.protocol(hash) else {
        s.back();
        return;
    };
    let used = s.protocol_in_use(hash);
    let pill = if used { (galeed_ui::palette::Tone::Ok, t(Key::DeskProcedureInUse)) } else { (galeed_ui::palette::Tone::Grey, t(Key::DeskProcedureDraft)) };
    galeed_ui::card::hero(ui, &pr.name, &pr.scene, false, &[galeed_ui::card::HeroPill { words: pill.1.to_string(), tone: pill.0, live: false }]);
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, t(Key::DeskProcedureItems), if used { Some(t(Key::RefusalProtocolInUse)) } else { None }.unwrap_or(""), |ui| {
        galeed_ui::card::card(ui, |ui| {
            if pr.items.is_empty() {
                galeed_ui::states::empty(ui, galeed_ui::icons::Glyph::Others, t(Key::DeskReportItemsNone));
            }
            for (i, it) in pr.items.iter().enumerate() {
                galeed_ui::paint::text(ui, &(format!("{}. {it}", i + 1)), galeed_ui::tokens::Type::Body, c(C::Ink));
            }
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    if editor(ui, s, me, if used { None } else { Some(hash) }, true) {
        match crate::desk_action::export_protocol_table(s, me.to_string()) {
            Ok(at) => s.toast.say_landed(t(Key::DeskProceduresExported), &[at]),
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        }
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    galeed_ui::card::card(ui, |ui| {
        galeed_ui::fold::fold(ui, "desk.procedure.details", t(Key::ToastDetail), |ui| {
            galeed_ui::kv::kv(ui, &[(t(Key::DeskProcedureHash), galeed_ui::kv::Val::mono(hash))]);
            galeed_ui::kv::kv(ui, &[(t(Key::ColState), galeed_ui::kv::Val::text(pill.1))]);
        });
    });
}

fn editor(ui: &mut egui::Ui, s: &mut Shell, me: &str, over: Option<&str>, export: bool) -> bool {
    let mut save = false;
    let mut exported = false;
    crate::window::desk::common::section(ui, t(if over.is_some() { Key::DeskProcedureEdit } else { Key::DeskProcedureNew }), "", |ui| {
        galeed_ui::card::card(ui, |ui| {
            crate::window::desk::common::field(ui, t(Key::ReadNetName), None, |ui| {
                super::field(ui, &mut s.desk.proto_name, "");
            });
            crate::window::desk::common::field(ui, t(Key::DeskProcedureScene), None, |ui| {
                super::field(ui, &mut s.desk.proto_scene, "");
            });
        });
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        let tools = super::studio::TOOL_KEYS.map(|k| t(k));
        galeed_ui::card::card_pad(ui, egui::vec2(0.0, 0.0), |ui| {
            galeed_ui::own::mdedit::md_editor(ui, "desk.procedure.text", &mut s.desk.proto_text, tools, 260.0, |_| {});
        });
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        galeed_ui::card::card(ui, |ui| {
            crate::window::desk::common::field(ui, t(Key::DeskProcedureItemsHint), None, |ui| {
                galeed_ui::input::area_hint(ui, &mut s.desk.proto_items, 4, "");
            });
            crate::window::desk::common::keys_row(ui, |ui| {
                if crate::window::desk::keys::primary(galeed_ui::page::Page::new(), ui, t(Key::ReadNetSave), !s.desk.proto_name.trim().is_empty()).clicked() {
                    save = true;
                }
                if export && crate::window::desk::keys::key(ui, t(Key::DeskProceduresExport), galeed_ui::button::Role::Secondary, true).clicked() {
                    exported = true;
                }
            });
        });
    });
    if save {
        let draft = Value::Obj(vec![
            ("items".into(), Value::Arr(s.desk.proto_items.lines().filter(|l| !l.trim().is_empty()).map(|l| Value::Str(l.to_string())).collect())),
            ("name".into(), Value::Str(s.desk.proto_name.clone())),
            ("scene".into(), Value::Str(s.desk.proto_scene.clone())),
            ("text_md".into(), Value::Str(s.desk.proto_text.clone())),
        ]);
        let got = match crate::protocols::Protocol::of_draft(&draft).map_err(str::to_string) {
            Ok(pr) => crate::desk_action::save_protocol(s, me.to_string(), over.map(str::to_string), pr),
            Err(e) => Err(e),
        };
        match got {
            Ok(row) => {
                s.refusal = None;
                s.toast.say(t(Key::SettingSaved));
                if over.is_some() {
                    s.back();
                } else {
                    s.desk.editing = Some(row.hash.clone());
                    s.push(Frame::Procedure(row.hash));
                }
            }
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        }
    }
    exported
}

pub fn subs_refresh(ctx: Option<&dyn crate::work::Window>, s: &mut Shell, pressed: bool) {
    let Some(me) = me(s) else { return };
    let data = s.data.clone();
    let now = super::now();
    crate::desk_action::read(s, ctx, pressed, crate::desk_task::Read::DeskSubsChain, move || {
        let got = crate::served::wire_of(&data, &me).and_then(|w| crate::served::refresh(&data, &me, &crate::publish::Line::Wire(&w), w.chain_id, &w.registry, now));
        Box::new(move |s: &mut Shell| match got {
            Ok(_) => s.refusal = None,
            Err(e) if pressed => s.fail(crate::actions::Refusal::named(e)),
            Err(_) => {}
        })
    });
}

fn publish_change(ctx: &egui::Context, s: &mut Shell, me: &str, change: crate::served::Change) {
    match crate::served::wire_of(&s.data, me) {
        Ok(wire) => start(ctx, s, DeskJob::ServicePublish { wire, change, at: super::now() }),
        Err(e) => s.fail(crate::actions::Refusal::named(e)),
    }
}

fn counter_word(c: &galeed_cli::service::Counter) -> (Tone, String) {
    use galeed_cli::service::Counter;
    let word = crate::window::desk::member(crate::lang::Key::of_desk_subs_counter(&(c.name()))).to_string();
    match c {
        Counter::Mutual => (Tone::Ok, word),
        Counter::OneSided => (Tone::Warn, word),
        Counter::Unread(tok) => (Tone::Bad, with_detail(&word, tok)),
        Counter::Mismatch => (Tone::Bad, word),
    }
}

pub fn subs(ui: &mut egui::Ui, s: &mut Shell) {
    let Some(me) = me(s) else { return };
    let mut receiving = false;
    if let Some(f) = crate::window::desk_window::page_dropped(ui.ctx(), s, Some(crate::desk_action::DropKind::Invitation)) {
        s.desk.request_file = f.display().to_string();
    }
    let rows = (*s.served_rows()).clone().unwrap_or_default();
    let listed = (*s.served_listed()).clone();
    let owed = (*s.served_owed()).clone();
    let (_, cited) = (*s.served_cited()).clone().unwrap_or_default();
    let inbox = s.inbox();
    let notes: &[crate::inbox::Note] = inbox.as_ref().as_ref().map(|i| i.notes.as_slice()).unwrap_or(&[]);
    let mut change: Option<crate::served::Change> = None;
    let mut reread = false;
    if let Some(list) = &owed {
        galeed_ui::card::card(ui, |ui| {
            galeed_ui::width::then(ui, |ui| {
                    if crate::window::desk::keys::primary(galeed_ui::page::Page::new(), ui, t(Key::DeskSubsMigratedGo), true).clicked() {
                        change = Some(crate::served::Change::Again);
                    }
                }, |ui, _| (|ui: &mut egui::Ui| {
                    galeed_ui::paint::text(ui, &(fill1(Key::DeskSubsMigrated, &(list.len()).to_string())), galeed_ui::tokens::Type::Body, c(C::Ink));
                })(ui)).1;
        });
        ui.add_space(galeed_ui::tokens::CARD_GAP);
    }
    let read_line = match &listed {
        Some(l) => {
            let verdict = crate::window::desk::member(crate::lang::Key::of_desk_subs_said(&(l.said.verdict()))).to_string();
            let verdict = l.said.token().map_or(verdict.clone(), |tok| with_detail(&verdict, tok));
            let line = format!("{verdict} · {}", with_detail(t(Key::DeskSubsReadAt), crate::clock::time_text(l.read_at, s.zone())));
            if l.sourcing == galeed_chain::consensus::SOURCING_SINGLE { format!("{line} · {}", t(Key::DoorSingleSource)) } else { line }
        }
        None => t(Key::DeskSubsReadNever).to_string(),
    };
    let standing: Vec<&galeed_cli::service::Element> = listed.as_ref().map(|l| l.elements.iter().filter(|e| l.said.serves().contains(&e.element)).collect()).unwrap_or_default();
    crate::window::desk::common::section(ui, &fill1(Key::DeskSubsServed, &(standing.len()).to_string()), "", |ui| {
        galeed_ui::card::card(ui, |ui| {
            galeed_ui::width::then(ui, |ui| {
                    if crate::window::desk::keys::key(ui, t(Key::SubsRefresh), galeed_ui::button::Role::Secondary, true).clicked() {
                        reread = true;
                    }
                }, |ui, _| (|ui: &mut egui::Ui| {
                    ui.add(egui::Label::new(egui::RichText::new(&read_line).font(galeed_ui::tokens::Type::Body.font()).color(c(C::Ink2))).truncate());
                })(ui)).1;
            galeed_ui::paint::rule(ui, 0.0);
            if standing.is_empty() {
                galeed_ui::states::empty(ui, galeed_ui::icons::Glyph::Others, t(Key::DeskSubsServedNone));
            }
            for e in &standing {
                let seat = t(if e.guild_judges.is_some() { Key::IdSeatGrantee } else { Key::IdSeatAuthor });
                let since = listed.as_ref().and_then(|l| l.since_of(&e.element)).map_or_else(|| "—".to_string(), |at| crate::clock::time_text(at, s.zone()));
                let n = crate::served::dispatches_in(&notes, e);
                let names: &[String] = e.guild_judges.as_deref().unwrap_or(&e.addrs);
                let m = cited.iter().filter(|c| names.iter().any(|a| a.eq_ignore_ascii_case(&c.judge))).count();
                let (tone, word) = counter_word(&e.names_me);
                let line = format!("{seat} · {since} · {} · {}", fill1(Key::DeskSubsDispatches, &(n).to_string()), fill1(Key::DeskSubsCited, &(m).to_string()));
                if ui.push_id((Key::DeskSubsServed as usize, &e.element), |ui| crate::window::desk::common::row_keys(ui, |ui| {
                    galeed_ui::paint::text(ui, &short(&e.element), galeed_ui::tokens::Type::Body, c(C::Ink));
                    ui.add_space(galeed_ui::tokens::S3);
                    galeed_ui::mark::pill(ui, &word, tone);
                    ui.add_space(galeed_ui::tokens::S3);
                    ui.add(egui::Label::new(egui::RichText::new(line).font(galeed_ui::tokens::Type::Body.font()).color(c(C::Ink2))).truncate());
                }, &[(galeed_ui::button::Role::Guide, t(Key::KitRemove))], &[]))
                .inner
                    == Some(0)
                {
                    s.desk.subs_remove = Some(e.element.clone());
                }
            }
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let pending: Vec<&crate::served::Row> = rows.iter().filter(|r| r.state == crate::served::State::Pending).collect();
    crate::window::desk::common::section(ui, &fill1(Key::DeskSubsPending, &(pending.len()).to_string()), "", |ui| {
        galeed_ui::card::card(ui, |ui| {
            if pending.is_empty() {
                galeed_ui::states::empty(ui, galeed_ui::icons::Glyph::Others, t(Key::DeskSubsPendingNone));
            }
            for r in &pending {
                let seat = crate::window::desk::member(crate::lang::Key::of_seat(&(r.invitation.seat)));
                let at = crate::clock::time_text(r.invitation.at, s.zone());
                match ui.push_id((Key::DeskSubsPending as usize, &r.invitation.from), |ui| crate::window::desk::common::row_keys(ui, |ui| {
                    galeed_ui::paint::text(ui, &short(&r.invitation.from), galeed_ui::tokens::Type::Body, c(C::Ink));
                    ui.add_space(galeed_ui::tokens::S3);
                    galeed_ui::paint::text(ui, &(format!("{seat} · {at}")), galeed_ui::tokens::Type::Body, c(C::Ink2));
                }, &[(galeed_ui::button::Role::Secondary, t(Key::DeskSubsShelve)), (galeed_ui::button::Role::Secondary, t(Key::DeskSubsAccept))], &[]))
                .inner
                {
                    Some(0) => {
                        if let Err(e) = crate::desk_action::shelve_invitation(s, me.to_string(), r.invitation.from.clone()) {
                            s.fail(crate::actions::Refusal::named(e));
                        }
                    }
                    Some(1) => change = Some(crate::served::Change::Accept(r.invitation.from.clone())),
                    _ => {}
                }
            }
        });
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, t(Key::DeskSubsReceive), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            fm.row_with(ui, None, t(Key::DeskSubsRequest), "", galeed_ui::card::Value::None, |ui| {
                super::pick_inline(ui, &mut s.desk.request_file, crate::platform::Pick::File, t(Key::PickNone));
            });
        });
    });
    crate::window::desk::common::keys_row(ui, |ui| {
        if crate::window::desk::keys::write_key(ui, t(Key::DeskSubsReceive), galeed_ui::button::Role::Secondary, true).clicked() {
            receiving = true;
        }
    });
    if receiving {
        let picked = crate::desk_action::read_picked(&s.desk.request_file).map_err(|r| r.name());
        match picked.and_then(|bytes| crate::desk_action::receive_request(s, me.to_string(), bytes)) {
            Ok(_) => {
                s.refusal = None;
                s.desk.request_file.clear();
                s.toast.say(t(Key::DeskSubsReceived));
            }
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        }
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let zone = s.zone();
    let cols = [Col::new(t(Key::ColCase)), Col::new(t(Key::ColOnChain)), Col::new(t(Key::IdSeatAuthor))];
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    crate::window::desk::common::section(ui, t(Key::DeskMirror), "", |ui| {
        let (from, to) = super::search_row(ui, zone, "desk.mirror.q", &mut s.desk.mirror_q, t(Key::DeskMirrorSearch));
        ui.add_space(galeed_ui::tokens::S2);
        let shown: Vec<_> = cited.iter().filter(|c| crate::sift::keep(zone, &[&case_name(&c.case), &c.judge], cite_at(c).secs(), &s.desk.mirror_q, &from, &to)).collect();
        let generation = crate::window::desk::common::gen_of(s, (&s.desk.mirror_q, &from, &to, shown.len()));
        crate::window::desk::common::rows(ui, "desk.mirror", &cols, true, false, t(Key::DeskMirrorNone), generation, shown.len(), |i| {
            let c = shown[i];
            vec![Cell::Text(case_name(&c.case)), Cell::Mono(super::chain_at(zone, cite_at(c))), crate::window::desk::cases::party_cell(&labels, &c.judge)]
        })
        .row
    });
    if let Some(who) = s.desk.subs_remove.clone() {
        if !standing.iter().any(|e| e.element == who) {
            s.desk.subs_remove = None;
        } else {
            let body = vec![t(Key::DeskSubsRemoveSays).to_string()];
            let raw = vec![(t(Key::DeskSubsColWho).to_string(), who.clone())];
            let title = with_detail(t(Key::DeskSubsRemoveTitle), short(&who));
            let c = crate::window::desk::sheets::Confirm { id: "desk.subs.remove", title: &title, body: &body, raw: &raw, details: t(Key::ToastDetail), cancel: t(Key::CfBack), go: t(Key::KitRemove), enabled: true, ..Default::default() };
            match crate::window::desk::sheets::confirm(ui.ctx(), &c) {
                Some(true) => {
                    change = Some(crate::served::Change::Remove(who));
                    s.desk.subs_remove = None;
                }
                Some(false) => s.desk.subs_remove = None,
                None => {}
            }
        }
    }
    if reread {
        subs_refresh(Some(ui.ctx()), s, true);
    }
    if let Some(c) = change {
        publish_change(ui.ctx(), s, &me, c);
    }
}


pub fn zikaron_row(ui: &mut egui::Ui, s: &mut Shell) {
    let Some(me) = me(s) else { return };
    let saved = s.zikaron_saved();
    if s.zikaron_dir.is_none() && saved.is_some() {
        s.zikaron_dir = saved.clone();
    }
    let found = crate::zikaron::find(&crate::platform::desk::app_data_place(), saved.as_deref());
    let mut typed = s.zikaron_dir.clone().unwrap_or_default();
    let mut save = false;
    let sheet_open = egui::Id::new("settings.zikaron.dir-sheet");
    use crate::zikaron::Says as _;
    let mut change = false;
    galeed_ui::card::form(ui, |ui, fm| {
        let mark = if matches!(found, crate::zikaron::Found::At { .. }) { galeed_ui::mark::Mark::Ok } else { galeed_ui::mark::Mark::Todo };
        let _ = fm.info(ui, t(Key::ColState), galeed_ui::card::Show::Mark(mark, t(found.sentence())));
        if let crate::zikaron::Found::At { kits, .. } = &found {
            let _ = fm.info(ui, t(Key::SettingsZikaronKits), galeed_ui::card::Show::Text(&kits.to_string()));
        }
        let shown = saved.clone().filter(|d| !d.trim().is_empty()).unwrap_or_else(|| t(Key::PickNone).to_string());
        change = fm.act_path(ui, t(Key::SettingsZikaronDir), &shown, galeed_ui::button::Key::new(t(Key::SettingsWhereChange), galeed_ui::button::Role::Secondary)).clicked();
    });
    if let crate::zikaron::Found::At { dir, layer, .. } = &found {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        crate::window::common::details_card(ui, "settings.zikaron.details", &[(t(layer.sentence()), galeed_ui::kv::Val::mono(&dir.display().to_string()))]);
    }
    if change {
        typed = saved.clone().unwrap_or_default();
        ui.ctx().data_mut(|d| d.insert_temp(sheet_open, true));
    }
    if ui.ctx().data(|d| d.get_temp::<bool>(sheet_open)).unwrap_or(false) {
        let id = "settings.zikaron.dir";
        let mut hit = None;
        crate::window::desk::sheet(ui.ctx(), id, crate::window::desk::dims::SHEET_WIDTHS[0], |ui| {
            crate::window::desk::sheet_title(ui, t(Key::SettingsZikaronDir));
            super::pick_field_or(ui, t(Key::SettingsZikaronDir), &mut typed, crate::platform::Pick::Folder, t(Key::PickNone));
            hit = crate::window::desk::sheets::sheet_keys(ui, &[(galeed_ui::button::Role::Secondary, t(Key::CfBack), true), (galeed_ui::button::Role::Primary, t(Key::ReadNetSave), typed.trim() != saved.clone().unwrap_or_default())]);
        });
        if crate::window::desk::sheets::sheet_esc(ui.ctx(), id) {
            hit = Some(0);
        }
        match hit {
            Some(0) => {
                typed = saved.clone().unwrap_or_default();
                ui.ctx().data_mut(|d| d.remove::<bool>(sheet_open));
            }
            Some(_) => {
                save = true;
                ui.ctx().data_mut(|d| d.remove::<bool>(sheet_open));
            }
            None => {}
        }
    }
    s.zikaron_dir = Some(typed.clone());
    if save {
        match crate::desk_action::set_kit_dir(s, me.to_string(), typed.clone()) {
            Ok(()) => s.toast.say(t(Key::SettingSaved)),
            Err(e) => s.fail(crate::actions::Refusal::named(e)),
        }
    }
}

#[allow(dead_code)]
fn lamp_of(ok: bool) -> Lamp {
    if ok {
        Lamp::Ok
    } else {
        Lamp::Bad
    }
}

fn split<T: Default>(got: Result<T, String>) -> (T, Option<String>) {
    match got {
        Ok(v) => (v, None),
        Err(e) => (T::default(), Some(e)),
    }
}

pub fn last_for<'a>(s: &'a Shell, note: Option<&str>) -> Option<&'a crate::work::DeskDone> {
    about(s.desk.last.as_ref(), note)
}

pub fn about<'a>(last: Option<&'a crate::work::DeskDone>, note: Option<&str>) -> Option<&'a crate::work::DeskDone> {
    last.filter(|d| note.is_some() && d.note.as_deref() == note)
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_desk_about_tests.rs"]
mod about_tests;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum KitPick {
    #[default]
    None,
    Listed(String),
    Dir,
}

pub const KIT_GONE: &str = "report.kit-gone";

pub fn kit_choice(pick: &KitPick, kits: &[Value], dir: &str) -> Result<crate::reports::Kit, &'static str> {
    match pick {
        KitPick::None => Ok(crate::reports::Kit::None),
        KitPick::Listed(id) if kits.iter().any(|k| k.get("id").and_then(Value::as_str) == Some(id.as_str())) => Ok(crate::reports::Kit::Listed(id.clone())),
        KitPick::Listed(_) => Err(KIT_GONE),
        KitPick::Dir => Ok(crate::reports::Kit::Dir(std::path::PathBuf::from(dir.trim()))),
    }
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_desk_kit_tests.rs"]
mod kit_tests;

fn pass_orders_ok(s: &Shell) -> bool {
    crate::seat_desk::skeleton_cell(&s.desk.pass_order) && (!s.desk.pass_two || crate::seat_desk::skeleton_cell(&s.desk.pass_order2))
}

fn pair_words(element: &str, address: &str, labels: &[(String, String)]) -> String {
    if let Some(name) = crate::window::desk::cases::noted(labels, address).or_else(|| crate::window::desk::cases::noted(labels, element)) {
        return fill1(Key::DeskRelationThrough, &name);
    }
    if crate::roster::written_address(element) == crate::roster::written_address(address) {
        return short(address);
    }
    format!("{} → {}", short(element), short(address))
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_desk_frames_tests.rs"]
mod desk_desk_frames_tests;
