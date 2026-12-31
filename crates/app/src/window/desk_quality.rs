use galeed_ui::palette::{c, C};
use crate::lang::{t, fill1, Key};
use crate::quality::{self, key, Profile};
use crate::state::Shell;
use galeed::json::Value;
use galeed_cli::names as n;
use crate::ledger::Lamp;

fn canon_json(v: &Value) -> String {
    galeed::json::canonical_text(v)
}

pub(crate) fn brief(v: &Value) -> Option<String> {
    match v {
        Value::Null => Some("—".to_string()),
        Value::Bool(b) => Some(t(if *b { Key::CommonYes } else { Key::CommonNo }).to_string()),
        Value::Int(x) => Some(x.to_string()),
        Value::Arr(a) => Some(a.len().to_string()),
        Value::Obj(_) => None,
        Value::Str(x) => (!raw_like(x)).then(|| x.clone()),
    }
}

fn total(v: &Value) -> Option<String> {
    match v {
        Value::Obj(m) => m.iter().map(|(_, x)| if let Value::Int(n) = x { Some(*n) } else { None }).sum::<Option<u64>>().map(|n| n.to_string()),
        other => brief(other),
    }
}

pub(crate) fn raw_like(x: &str) -> bool {
    let x = x.trim();
    x.starts_with("0x") || x.contains(':') || (x.len() > 24 && !x.contains(' ')) || (!x.is_empty() && x.chars().all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit()) && x.chars().any(|c| c.is_ascii_uppercase()))
}

fn member_name(s: &Shell, prof: &Profile) -> String {
    let labels = s.account().and_then(|g| crate::roster::labels(&s.data, &g).ok()).unwrap_or_default();
    let listed = crate::roster::written_address(&prof.listed);
    labels.iter().find(|(k, _)| k.eq_ignore_ascii_case(&listed)).map_or_else(|| crate::window::desk::rail::short(&prof.final_addr()), |(_, l)| l.clone())
}

pub(crate) use crate::deskcore::quality::label_key;

fn label_words(v: Option<&Value>) -> String {
    match v.and_then(Value::as_str) {
        Some(l) => {
            Key::of_board_label(l).map_or_else(|| "—".to_string(), |k| t(k).to_string())
        }
        None => "—".to_string(),
    }
}

fn version_words(v: Option<&Value>) -> String {
    match v {
        Some(Value::Obj(_)) => match v.and_then(|x| x.get(key::VERSION)) {
            Some(Value::Int(n)) => fill1(Key::GuildVersion, &(*n as usize).to_string()),
            _ => "—".to_string(),
        },
        Some(x) => brief(x).unwrap_or_else(|| "—".to_string()),
        None => "—".to_string(),
    }
}

fn count(v: Option<&Value>) -> String {
    v.and_then(|x| total(x)).unwrap_or_else(|| "—".to_string())
}

fn days(secs: u64) -> String {
    (secs / crate::dossier::DAY_SECONDS).to_string()
}

pub fn read_all(s: &mut Shell, ctx: &egui::Context, guild: &str) {
    let Some(draft) = s.roster.draft.clone() else { return };
    let wire = s.reader_line().with_kits(crate::guildaudit::kits(&s.data, guild));
    let pointer = match crate::quality::pool_pointer(&s.data, guild, wire.chain_id) {
        Ok(p) => p,
        Err(why) => return s.fail(crate::actions::Refusal::named(why)),
    };
    let mut addrs: Vec<String> = draft.judges.iter().map(|j| j.addr.clone()).collect();
    if !s.quality.candidate.trim().is_empty() {
        addrs.push(s.quality.candidate.trim().to_string());
    }
    let r = crate::work::Reading::Profiles { data: s.data.clone(), guild: guild.to_string(), wire, pointer, who: addrs };
    crate::desk_action::apply(s, Some(ctx), crate::desk_action::Action::LongRead(r));
}

fn final_of(s: &Shell, listed: &str) -> String {
    let w = crate::roster::written_address(listed);
    s.quality.profiles.iter().find(|p| p.listed.eq_ignore_ascii_case(&w)).map(|p| p.final_addr()).unwrap_or(w)
}

fn audit_members(s: &Shell) -> Vec<String> {
    let mut out: Vec<String> = s.roster.draft.as_ref().map(|d| d.judges.iter().map(|j| final_of(s, &j.addr)).collect()).unwrap_or_default();
    let cand = s.quality.candidate.trim();
    if !cand.is_empty() {
        out.push(final_of(s, cand));
    }
    out
}

pub fn read_button(ui: &mut egui::Ui, s: &Shell) -> bool {
    let (label, enabled) = audit_face(s);
    audit_key(ui, label, enabled)
}

fn auditing_apart(s: &Shell, labels: &[(String, usize)]) -> Vec<(String, usize)> {
    let auditing = audit_states(s).iter().filter(|(_, st, _)| matches!(st, crate::guildaudit::Open::Auditing | crate::guildaudit::Open::Before(_))).count();
    let mut out: Vec<(String, usize)> = labels.to_vec();
    if let Some(u) = out.iter_mut().find(|(l, _)| l == quality::key::UNAUDITED) {
        let moved = auditing.min(u.1);
        u.1 -= moved;
        if moved > 0 {
            out.push(("auditing".to_string(), moved));
        }
    }
    out.retain(|(_, c)| *c > 0);
    out
}

pub fn audit_face(s: &Shell) -> (Key, bool) {
    let sts = audit_states(s);
    let all_done = !sts.is_empty() && sts.iter().all(|(_, _, fresh)| *fresh);
    let open = sts.iter().any(|(_, x, fresh)| !fresh && !matches!(x, crate::guildaudit::Open::Auditing | crate::guildaudit::Open::Before(_)));
    (if all_done { Key::AuditAgain } else { Key::AuditDo }, all_done || open)
}

fn audit_states(s: &Shell) -> Vec<(String, crate::guildaudit::Open, bool)> {
    let wire = s.reader_line();
    audit_members(s)
        .into_iter()
        .map(|m| {
            let st = crate::guildaudit::state(&wire, &m);
            let seen = s.quality.profiles.iter().find(|p| p.final_addr().eq_ignore_ascii_case(&m)).and_then(|p| p.case.ledger.as_ref());
            let fresh = crate::guildaudit::done(&st) && (seen.is_none() || crate::guildaudit::current(&st, seen));
            (m, st, fresh)
        })
        .collect()
}

pub fn audit_key(ui: &mut egui::Ui, label: Key, enabled: bool) -> bool {
    let r = crate::window::desk::keys::key(ui, t(label), galeed_ui::button::Role::Secondary, enabled);
    let r = if enabled { r } else { r.on_disabled_hover_text(t(Key::AuditAllQueued)) };
    r.clicked()
}

pub fn ask_audits(s: &mut Shell, ctx: &egui::Context, guild: &str) {
    let wire = s.reader_line().with_kits(crate::guildaudit::kits(&s.data, guild));
    let sts = audit_states(s);
    let again = !sts.is_empty() && sts.iter().all(|(_, _, fresh)| *fresh);
    let members: Vec<String> = sts.into_iter().filter(|(_, _, fresh)| again || !fresh).map(|(m, _, _)| m).collect();
    crate::guildaudit::ask(&wire, &members, Some(crate::work::Window::handle(ctx)));
    if s.quality.profiles.is_empty() && !s.worker.busy() {
        read_all(s, ctx, guild);
    }
}

pub fn board_card(ui: &mut egui::Ui, s: &mut Shell, guild: &str) -> f32 {
    let top = ui.cursor().min.y;
    let Some(draft) = s.roster.draft.clone() else { return 0.0 };
    let watch = s.tenure.logs.is_some().then_some(&s.tenure.rows[..]);
    let got = crate::silence::options(&s.data, guild).and_then(|o| quality::board(&s.data, guild, &draft, &s.quality.profiles, watch, quality::now_of(&s.quality.profiles), o.near_secs()));
    let mut read = false;
    if galeed_ui::width::then(ui, |ui| read_button(ui, s), |ui, _| (|ui: &mut egui::Ui| {
            galeed_ui::paint::text(ui, &t(Key::BoardTitle), galeed_ui::tokens::Type::Note, c(C::Ink2));
        })(ui)).1 {
        read = true;
    }
    let card_at = ui.cursor().min.y - top;
    let b = match got {
        Ok(b) => b,
        Err(e) => {
            super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(e.clone())));
            if read {
                ask_audits(s, ui.ctx(), guild);
            }
            return card_at;
        }
    };
    let unread = t(Key::SetNotRead).to_string();
    galeed_ui::card::form(ui, |ui, fm| {
        fm.row(ui, t(Key::WizardStepSeat), "", galeed_ui::card::Value::Mono(&b.seats.to_string()));
        let labels = if b.labels.is_empty() { t(Key::SetNotRead).to_string() } else { auditing_apart(s, &b.labels).iter().map(|(l, c)| format!("{} {c}", t(label_key(l)))).collect::<Vec<_>>().join(" · ") };
        let _ = fm.info(ui, t(Key::PageAudit), galeed_ui::card::Show::Text(&labels));
        fm.row(ui, t(Key::BoardLapses), &b.lapses_note(), galeed_ui::card::Value::Mono(&b.lapses.to_string()));
        fm.row(ui, t(Key::BoardNear), "", galeed_ui::card::Value::Mono(&b.near.map_or_else(|| unread.clone(), |n| n.to_string())));
        fm.row(ui, t(Key::BoardSuccessions), "", galeed_ui::card::Value::Mono(&b.successions.map_or_else(|| unread.clone(), |n| n.to_string())));
        fm.row(ui, t(Key::BoardComplaints), "", galeed_ui::card::Value::Mono(&format!("{} / {}", b.complaints.0, b.complaints.1)));
        let v = if b.verifiers.is_empty() { t(Key::BoardVerifiersNone).to_string() } else { b.verifiers.iter().map(|(a, c)| format!("{} · {}", crate::window::desk::rail::short(a), c.map_or_else(|| unread.clone(), |n| n.to_string()))).collect::<Vec<_>>().join("\n") };
        let _ = fm.info(ui, t(Key::BoardVerifiers), galeed_ui::card::Show::Text(&v));
        let raw: Vec<(&str, galeed_ui::kv::Val)> = b.verifiers.iter().map(|(a, _)| (t(Key::BoardVerifiers), galeed_ui::kv::Val::mono(a.clone()))).collect();
        if !raw.is_empty() {
            crate::window::common::details_row(ui, fm, "board.details", &raw);
        }
    });
    if read {
        ask_audits(s, ui.ctx(), guild);
    }
    card_at
}

const COLS: [&str; 6] = [n::SIGNAL_AUDIT_LABEL, key::S_OVERDUE, n::SIGNAL_ANCHOR_AGE, key::RESIGN_DURING, n::SIGNAL_LAPSES, n::SIGNAL_SEATS];

fn col_key(name: &str) -> Key {
    Key::of_quality_col(name).unwrap_or(Key::CheckTokenOther)
}

fn cell(sig: &[quality::Signal], name: &str) -> String {
    match sig.iter().find(|x| x.name == name).map(|x| &x.value) {
        Some(Value::Int(v)) if name == n::SIGNAL_ANCHOR_AGE => days(*v),
        Some(Value::Int(v)) => v.to_string(),
        Some(v @ Value::Str(_)) if name == n::SIGNAL_AUDIT_LABEL => label_words(Some(v)),
        Some(other) => brief(other).unwrap_or_else(|| "—".to_string()),
        None => "—".to_string(),
    }
}

fn member_rows(s: &Shell) -> Vec<Profile> {
    let mut rows: Vec<Profile> = Vec::new();
    for j in s.roster.draft.as_ref().map(|d| d.judges.clone()).unwrap_or_default() {
        let w = crate::roster::written_address(&j.addr);
        rows.push(s.quality.profiles.iter().find(|p| p.listed.eq_ignore_ascii_case(&w)).cloned().unwrap_or_else(|| Profile { listed: w, ..Profile::default() }));
    }
    for p in &s.quality.profiles {
        if !rows.iter().any(|r| r.listed.eq_ignore_ascii_case(&p.listed)) {
            rows.push(p.clone());
        }
    }
    rows
}

pub fn members_tab(ui: &mut egui::Ui, s: &mut Shell, guild: &str) {
    let mut read = false;
    let (label, enabled) = audit_face(s);
    let mut candidate = s.quality.candidate.clone();
    crate::window::desk::common::section(ui, t(Key::ReviewTabMembers), "", |ui| galeed_ui::card::card(ui, |ui| {
        if galeed_ui::width::then(ui, |ui| audit_key(ui, label, enabled), |ui, _| {
            crate::window::desk::common::field(ui, t(Key::QualityCandidate), Some(t(Key::CommonOptional)), |ui| galeed_ui::input::line(ui, &mut candidate, ""));
            ui.add_space(galeed_ui::tokens::S3);
        }).1 {
            read = true;
        }
    }));
    s.quality.candidate = candidate;
    if read {
        ask_audits(s, ui.ctx(), guild);
    }
    let wire = s.reader_line();
    let profiles = member_rows(s);
    let mut rows: Vec<(usize, Vec<quality::Signal>)> = (0..profiles.len()).map(|i| (i, quality::signals(&profiles[i]))).collect();
    if let Some(by) = s.quality.sort.clone() {
        quality::sort_by(&mut rows, &by, |(_, x)| x.as_slice());
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let _open: Option<usize>;
    let mut sort: Option<String> = None;
    let titles: Vec<String> = COLS.iter().map(|c| t(col_key(c)).to_string()).collect();
    let mut cols = vec![galeed_ui::own::table::Col::new(t(Key::IdSeatAuthor)), galeed_ui::own::table::Col::new(t(Key::ColState))];
    let states = crate::guildaudit::cell_states();
    for (c, title) in COLS.iter().zip(&titles) {
        let col = if quality::sortable(quality::kind_of(c)) { galeed_ui::own::table::Col::sortable(title, s.quality.sort.as_deref() == Some(*c)) } else { galeed_ui::own::table::Col::new(title) };
        cols.push(if *c == n::SIGNAL_AUDIT_LABEL { col.fitting(&states) } else { col });
    }
    let row_of = |k: usize| {
        let (i, sig) = &rows[k];
        let prof = &profiles[*i];
        let standing = crate::admission::seen(&prof.case).map(|x| crate::window::desk::rail::status_words(&x)).unwrap_or_default();
        let read = prof.case.lineage.is_some();
        let lamp = if !read { Lamp::Off } else if prof.says.is_some() || prof.unqueried > 0 || !prof.off.is_empty() || !prof.carried.is_empty() { Lamp::Warn } else { Lamp::Ok };
        let mut cells = vec![galeed_ui::own::table::Cell::Text(member_name(s, prof)), galeed_ui::own::table::Cell::Lamp(crate::window::desk::common::mark_of(lamp), standing)];
        for c in COLS {
            if c == n::SIGNAL_AUDIT_LABEL {
                cells.push(galeed_ui::own::table::Cell::Text(crate::guildaudit::cell(&crate::guildaudit::state(&wire, &prof.final_addr()))));
                continue;
            }
            let v = match (read, c == n::SIGNAL_SEATS) {
                (false, _) => "—".to_string(),
                (true, true) => count(quality::numbers(prof).get(key::CASES)),
                (true, false) => cell(sig, c),
            };
            cells.push(if quality::kind_of(c) == n::KIND_NUMBER { galeed_ui::own::table::Cell::Mono(v) } else { galeed_ui::own::table::Cell::Text(v) });
        }
        cells
    };
    let generation = crate::window::desk::common::gen_of(s, (guild, rows.len()));
    let pressed = crate::window::desk::common::rows(ui, "quality.members", &cols, true, true, t(Key::SetNotRead), generation, rows.len(), row_of);
    let (row, head) = (pressed.row, pressed.head);
    let open = row.map(|k| rows[k].0);
    if let Some(i) = head.filter(|i| *i > 1) {
        sort = Some(COLS[i - 2].to_string());
    }
    if let Some(by) = sort {
        s.quality.sort = Some(by);
        crate::desk_trace::mark(galeed::marks::Feature::G7);
    }
    if let Some(i) = open {
        if let Some(p) = profiles.get(i) {
            if !s.quality.profiles.iter().any(|q| q.listed.eq_ignore_ascii_case(&p.listed)) {
                s.quality.profiles.push(p.clone());
            }
            s.push(crate::desk_nav::Frame::Member(p.listed.clone()));
        }
    }
}

pub fn judge_page(ui: &mut egui::Ui, s: &mut Shell, i: usize) {
    let Some(prof) = s.quality.profiles.get(i).cloned() else {
        s.back();
        return;
    };
    if crate::window::desk::keys::keyed(ui, galeed_ui::button::Key::new(t(Key::NavBack), galeed_ui::button::Role::Plain).lead(galeed_ui::icons::Glyph::Back)).clicked() {
        s.back();
        return;
    }
    super::detail_title(ui, &member_name(s, &prof));
    crate::window::desk::rail::name_card(ui, s, &prof.final_addr());
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let guild = s.account().unwrap_or_default();
    let near = match crate::silence::options(&s.data, &guild) {
        Ok(o) => Some(o.near_secs()),
        Err(why) => {
            super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(why.clone())));
            None
        }
    };
    if let Some(why) = &prof.says {
        super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(why.clone())));
    }
    let raw_of = |v: Option<&Value>| canon_json(v.unwrap_or(&Value::Null));
    let a = quality::archive(&prof);
    let wire = s.reader_line();
    let st = crate::guildaudit::state(&wire, &prof.final_addr());
    let seen = prof.case.ledger.as_ref().map(|(e, _)| e.len());
    let mut audit_line = crate::guildaudit::said_of(&wire, &prof.final_addr(), &st, seen);
    if let crate::guildaudit::Open::Done(r) = &st {
        if let Some(Value::Int(at)) = r.get(crate::guildaudit::res::AT) {
            audit_line.push_str(&format!(" · {}", s.time_text(*at)));
        }
        audit_line.push_str(&crate::window::desk::quality::chains_said(r));
    }
    let mut ask = false;
    crate::window::desk::common::section(ui, t(Key::QualityArchive), "", |ui| galeed_ui::card::card(ui, |ui| {
        crate::window::desk::kv(ui, &[(t(Key::AuditSection), galeed_ui::kv::Val::text(&audit_line))]);
        crate::window::desk::kv(ui, &[(t(Key::PageAudit), galeed_ui::kv::Val::text(&label_words(a.get(key::LABEL))))]);
        crate::window::desk::kv(ui, &[(t(Key::QualityHead), galeed_ui::kv::Val::mono(&count(a.get(key::HEAD_SEQ))))]);
        let age = match a.get(key::ANCHOR_AGE) {
            Some(Value::Int(x)) => fill1(Key::SpanDays, &((*x / crate::dossier::DAY_SECONDS) as usize).to_string()),
            _ => t(Key::VerdictRefundUnread).to_string(),
        };
        crate::window::desk::kv(ui, &[(t(Key::QualityAge), galeed_ui::kv::Val::text(&age))]);
        crate::window::desk::kv(ui, &[(t(Key::QualityExcluded), galeed_ui::kv::Val::mono(&count(a.get(key::EXCLUDED))))]);
        crate::window::desk::kv(ui, &[(t(Key::QualityDiscarded), galeed_ui::kv::Val::mono(&count(a.get(key::DISCARDED))))]);
        let raw = vec![
            (t(Key::IdSeatAuthor).to_string(), prof.final_addr()),
            (t(Key::PageAudit).to_string(), raw_of(a.get(key::LABEL))),
            (t(Key::QualityExcluded).to_string(), raw_of(a.get(key::EXCLUDED))),
            (t(Key::QualityDiscarded).to_string(), raw_of(a.get(key::DISCARDED))),
        ];
        let fresh = crate::guildaudit::done(&st) && (prof.case.ledger.is_none() || crate::guildaudit::current(&st, prof.case.ledger.as_ref()));
        if !fresh && crate::window::desk::common::keys_row(ui, |ui| crate::window::desk::keys::key(ui, t(Key::AuditDo), galeed_ui::button::Role::Secondary, !matches!(st, crate::guildaudit::Open::Auditing)).clicked()) {
            ask = true;
        }
        super::roster::details(ui, "quality.archive.details", &raw);
    }));
    if ask {
        let w = wire.clone().with_kits(crate::guildaudit::kits(&s.data, &s.account().unwrap_or_default()));
        crate::guildaudit::ask(&w, &[prof.final_addr()], Some(crate::work::Window::handle(ui.ctx())));
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let judges = s.roster.draft.as_ref().map(|d| d.judges.clone()).unwrap_or_default();
    let m = quality::amanah_region(&prof, &guild, &crate::panel::guild_chains(&s.data, &s.account().unwrap_or_default(), s.wire.chain_id), crate::panel::judged_over(&s.panel, s.wire.chain_id, &judges));
    crate::window::desk::common::section(ui, t(Key::GuildTabTerms), "", |ui| galeed_ui::card::card(ui, |ui| {
        crate::window::desk::kv(ui, &[(t(Key::QualityCurrent), galeed_ui::kv::Val::text(&version_words(m.get(key::CURRENT))))]);
        crate::window::desk::kv(ui, &[(t(Key::QualityHistory), galeed_ui::kv::Val::text(&fill1(Key::ReviewHistoryN, &(m.get(key::HISTORY).and_then(|h| if let Value::Arr(a) = h { Some(a.len()) } else { None }).unwrap_or(0)).to_string())))]);
        crate::window::desk::kv(ui, &[(t(Key::QualityDiff), galeed_ui::kv::Val::mono(&count(m.get(key::DIFF))))]);
        crate::window::desk::kv(ui, &[(t(Key::QualityVenues), galeed_ui::kv::Val::mono(&format!("+{} −{}", count(m.get(key::VENUES_ADDED)), count(m.get(key::VENUES_REMOVED)))))]);
        let dp = match m.get(key::DOUBLE_PUB) {
            Some(Value::Bool(true)) => Key::QualityDoubleSame,
            Some(Value::Bool(false)) => Key::QualityDoubleDiffers,
            _ => Key::VerdictRefundUnread,
        };
        crate::window::desk::kv(ui, &[(t(Key::QualityDouble), galeed_ui::kv::Val::text(t(dp)))]);
        crate::window::desk::kv(ui, &[(t(Key::RosterColGuildVersion), galeed_ui::kv::Val::text(&version_words(m.get(key::GUILD_TRACK))))]);
        let raw = vec![
            (t(Key::QualityCurrent).to_string(), raw_of(m.get(key::CURRENT))),
            (t(Key::QualityDiff).to_string(), raw_of(m.get(key::DIFF))),
            (t(Key::QualityVenues).to_string(), format!("+{} −{}", raw_of(m.get(key::VENUES_ADDED)), raw_of(m.get(key::VENUES_REMOVED)))),
            (t(Key::RosterColGuildVersion).to_string(), raw_of(m.get(key::GUILD_TRACK))),
        ];
        super::roster::details(ui, "quality.amanah.details", &raw);
    }));
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let wv = quality::watch_region(&prof, near.unwrap_or(0));
    let near_count = |v: Option<&Value>, f: fn(Option<&Value>) -> String| if near.is_some() { f(v) } else { t(Key::SetNotRead).to_string() };
    crate::window::desk::common::section(ui, t(Key::QualityWatch), "", |ui| galeed_ui::card::card(ui, |ui| {
        crate::window::desk::kv(ui, &[(t(Key::HomeJudgeInFlight), galeed_ui::kv::Val::mono(&count(wv.get(key::IN_FLIGHT))))]);
        crate::window::desk::kv(ui, &[(t(Key::QualityNear), galeed_ui::kv::Val::mono(&near_count(wv.get(key::NEAR), count)))]);
        crate::window::desk::kv(ui, &[(t(Key::QualityColOverdue), galeed_ui::kv::Val::mono(&count(wv.get(key::OVERDUE))))]);
        crate::window::desk::kv(ui, &[(t(Key::QualityLapsed), galeed_ui::kv::Val::mono(&count(wv.get(key::LAPSED))))]);
        for (key, n) in [(Key::QualityQuotesApart, quality::quotes_apart(&prof).count()), (Key::QualityQuotesUnread, quality::quotes_unread(&prof))].into_iter().filter(|(_, n)| *n > 0) {
            galeed_ui::paint::text(ui, &fill1(key, &n.to_string()), galeed_ui::tokens::Type::Small, c(C::Ink2));
        }
        let seats = wv.get(key::SEATS).and_then(|v| if let Value::Int(x) = v { Some(*x) } else { None }).unwrap_or(0);
        let disputed = wv.get(key::DISPUTED).and_then(|v| if let Value::Int(x) = v { Some(*x) } else { None }).unwrap_or(0);
        crate::window::desk::kv(ui, &[(t(Key::QualityDispute), galeed_ui::kv::Val::mono(&format!("{disputed}/{seats}")))]);
        if prof.unqueried > 0 {
            galeed_ui::paint::text(ui, &(fill1(Key::QualityUnqueried, &(prof.unqueried).to_string())), galeed_ui::tokens::Type::Small, c(C::Warn));
        }
        for (chain, why) in &prof.off {
            galeed_ui::states::okline(ui, galeed_ui::mark::Mark::Warn, &format!("{} · {}", crate::window::desk::cases::chain_named(s, *chain), crate::window::desk::refusal_sentence(&crate::actions::Refusal::named(why.clone()))));
        }
        let mut raw = vec![
            (t(Key::HomeJudgeInFlight).to_string(), raw_of(wv.get(key::IN_FLIGHT))),
            (t(Key::QualityNear).to_string(), near_count(wv.get(key::NEAR), raw_of)),
            (t(Key::QualityColOverdue).to_string(), raw_of(wv.get(key::OVERDUE))),
            (t(Key::QualityLapsed).to_string(), raw_of(wv.get(key::LAPSED))),
        ];
        if let Some(apart) = wv.get(key::QUOTES_APART) {
            raw.push((t(Key::ResolveQuote).to_string(), canon_json(apart)));
        }
        for r in &prof.carried {
            let why = crate::window::desk::member(crate::lang::Key::of_quality_carried(&(r.get(key::WHY).and_then(Value::as_str).unwrap_or_default())));
            galeed_ui::states::okline(ui, galeed_ui::mark::Mark::Warn, why);
            raw.push((why.to_string(), r.get(key::TX).and_then(Value::as_str).unwrap_or_default().to_string()));
        }
        super::roster::details(ui, "quality.watch.details", &raw);
    }));
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let id = quality::identity_region(&prof);
    crate::window::desk::common::section(ui, t(Key::IdGroup), "", |ui| galeed_ui::card::card(ui, |ui| {
        crate::window::desk::kv(ui, &[(t(Key::QualitySuccessions), galeed_ui::kv::Val::mono(&count(id.get(key::SUCCESSIONS))))]);
        crate::window::desk::kv(ui, &[(t(Key::QualityResignations), galeed_ui::kv::Val::mono(&count(id.get(key::RESIGNATIONS))))]);
        crate::window::desk::kv(ui, &[(t(Key::QualityRegistry), galeed_ui::kv::Val::mono(&count(id.get(key::REGISTRY))))]);
        let sig = quality::signals(&prof);
        let forms = quality::RESIGN_FORMS.iter().map(|f| format!("{} {}", t(col_key(f)), cell(&sig, f))).collect::<Vec<_>>().join(" · ");
        crate::window::desk::kv(ui, &[(t(Key::QualityForms), galeed_ui::kv::Val::text(&forms))]);
        let raw = vec![
            (t(Key::QualitySuccessions).to_string(), raw_of(id.get(key::SUCCESSIONS))),
            (t(Key::QualityResignations).to_string(), raw_of(id.get(key::RESIGNATIONS))),
            (t(Key::QualityRegistry).to_string(), raw_of(id.get(key::REGISTRY))),
        ];
        super::roster::details(ui, "quality.identity.details", &raw);
    }));
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let nums = quality::numbers(&prof);
    crate::window::desk::common::section(ui, t(Key::QualityNumbers), "", |ui| galeed_ui::card::card(ui, |ui| {
        let (amounts, apart) = (amounts_line(s, &prof), quality::amounts_on(&prof).iter().any(|a| a.of != Key::ColAmount));
        crate::window::desk::kv(ui, &[(t(col_key(n::SIGNAL_SEATS)), galeed_ui::kv::Val::mono(&count(nums.get(key::CASES))))]);
        if !amounts.is_empty() {
            galeed_ui::paint::text(ui, &amounts.join(if apart { crate::verdict::LABEL_SEP } else { " + " }), galeed_ui::tokens::Type::Body, c(C::Ink2));
        }
        if let Some(Value::Int(n)) = nums.get(key::AMOUNTS_UNREAD).filter(|v| **v != Value::Int(0)) {
            crate::window::desk::note_cell(ui, &[(&fill1(Key::QualityAmountsUnread, &n.to_string()), C::Ink3)]);
        }
        super::roster::details(ui, "quality.numbers.details", &[(t(Key::QualityNumbers).to_string(), raw_of(nums.get(key::AMOUNTS)))]);
    }));
}

pub fn complete(p: &Profile) -> bool {
    p.says.is_none() && p.unqueried == 0
}

pub fn amounts_line(s: &Shell, p: &Profile) -> Vec<String> {
    let shown = |a: &quality::Sum| crate::money::show(&s.tokens_on(a.chain), &a.token, &crate::money::Raw::units(a.units));
    quality::amounts_on(p).iter().map(|a| if a.of == Key::ColAmount { shown(a) } else { format!("{} {}", t(a.of), shown(a)) }).collect()
}

#[cfg(test)]
#[path = "../../tests/window_desk/desk_quality_amounts_tests.rs"]
mod amounts_tests;

pub fn chains_said(r: &Value) -> String {
    let (read, unread) = crate::guildaudit::chains_read(r);
    if read.is_empty() && unread.is_empty() {
        return String::new();
    }
    let mut out = format!(" · {}", crate::lang_own::fill_chain(Key::AuditChainsRead, &crate::own::chains_said(&read)));
    if !unread.is_empty() {
        out.push_str(&format!(" · {}", crate::lang_own::fill_chain(Key::AuditChainsOff, &crate::own::chains_said(&unread.iter().map(|(c, _)| *c).collect::<Vec<_>>()))));
    }
    out
}
