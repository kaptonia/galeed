use crate::complaints::{self, Complaint};
use crate::lang::{t, Key};
use crate::state::Shell;
use galeed::json::Value;
use crate::ledger::Lamp;

const READ_SIX: crate::desk_task::Read = crate::desk_task::Read::ComplaintSix;
const READ_COMPARE: crate::desk_task::Read = crate::desk_task::Read::ComplaintCompare;

fn canon_json(v: &Value) -> String {
    galeed::json::canonical_text(v)
}

fn state_key(d: &str) -> Key {
    Key::of_complaints_state(d).unwrap_or(Key::CheckTokenOther)
}

fn state_of(c: &Complaint) -> (Lamp, String) {
    if c.disposition.is_empty() {
        (Lamp::Warn, t(Key::TenureStateOpen).to_string())
    } else if c.anchor.is_empty() {
        (Lamp::Ok, t(state_key(&c.disposition)).to_string())
    } else {
        (Lamp::Ok, format!("{} · {}", t(state_key(&c.disposition)), t(Key::LampAnchored)))
    }
}

fn receive(s: &mut Shell, guild: &str, ctx: &egui::Context) {
    let turn = s.complaints.file.ask();
    let bytes = match crate::desk_action::read_picked(s.complaints.file.path()) {
        Ok(b) => b,
        Err(r) => return s.complaints.file.land(turn, r.name()),
    };
    let w = crate::complaints::filed_line(&s.data, &s.account().unwrap_or_default(), &bytes, s.line_first());
    let draft = s.roster.draft.clone().unwrap_or_default();
    let (data, guild, guild_now) = (s.data.clone(), guild.to_string(), s.guild_chain().unwrap_or_else(|| guild.to_string()));
    crate::desk_action::read(s, Some(ctx), true, READ_SIX, move || {
        let got = crate::publish::Line::Wire(&w).open(w.chain_id).and_then(|(net, eps)| {
            let now = galeed_chain::chaintime::chain_time(&net.wire, &eps, w.chain_id).seconds;
            complaints::receive_filed(&data, &guild, &guild_now, &bytes, &net, &eps, w.chain_id, &w.registry, crate::window::desk::now(), now, &draft)
        });
        Box::new(move |s: &mut Shell| match got {
            Ok(r) => {
                s.complaints.open = Some(r.id.clone());
                s.complaints.says = None;
                s.complaints.file.pick(String::new());
                s.complaints.preview = None;
                if r.check_added {
                    s.toast.say(t(Key::ComplaintsCheckAdded));
                } else if r.before {
                    s.toast.say(t(Key::ComplaintsReceivedBefore));
                } else if r.own_bench {
                    s.toast.say(t(Key::ComplaintsOwnBench));
                } else {
                    s.toast.say(t(Key::ComplaintsReceived));
                }
            }
            Err(e) => s.complaints.file.land(turn, e),
        })
    });
}

pub(crate) fn preview_rows(f: &complaints::file::Filed) -> Vec<(String, String)> {
    let role = t(if f.role == complaints::file::ROLE_BUYER { Key::RoleBuyer } else { Key::RoleSeller });
    let mut rows = vec![
        (t(Key::ComplaintsComplainant).to_string(), format!("{} · {}", crate::window::desk::rail::short(&f.complainant), role)),
        (t(Key::IdSeatAuthor).to_string(), crate::window::desk::rail::short(&f.judge)),
        (t(Key::ColCase).to_string(), crate::window::desk::rail::short(&f.case_id)),
        (t(Key::ComplaintsText).to_string(), f.text.clone()),
    ];
    for a in &f.attachments {
        rows.push((t(attachment_key(&a.kind)).to_string(), a.name.clone()));
    }
    rows
}

fn attachment_key(kind: &str) -> Key {
    match kind {
        k if k == complaints::file::KIND_DISPATCH => Key::ComplaintsAttachDispatch,
        k if k == complaints::file::KIND_PASS => Key::ComplaintsAttachPass,
        k if k == complaints::file::KIND_AUDIT => Key::ComplaintsAttachAudit,
        _ => Key::ComplaintsAttachOther,
    }
}

pub fn complaints_tab(ui: &mut egui::Ui, s: &mut Shell, guild: &str) {
    let rows = match complaints::book(&s.data, guild) {
        Ok(r) => r,
        Err(e) => {
            super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(e.clone())));
            return;
        }
    };
    let mut take = false;
    if s.complaints.preview.as_ref().map(|(p, _)| p.as_str()) != Some(s.complaints.file.path()) {
        s.complaints.preview = s.complaints.file.chosen().then(|| (s.complaints.file.path().to_string(), crate::desk_action::read_picked(s.complaints.file.path()).map_err(|r| r.name()).and_then(|b| complaints::file::read(&b))));
    }
    let preview = s.complaints.preview.clone();
    crate::window::desk::common::section(ui, t(Key::ComplaintsReceive), "", |ui| galeed_ui::card::form(ui, |ui, fm| {
        fm.row_with(ui, None, t(Key::ComplaintsFile), "", galeed_ui::card::Value::None, |ui| {
            super::pick_said(ui, &mut s.complaints.file, |ui, slot| super::pick_inline(ui, slot, crate::platform::Pick::File, t(Key::PickNone)));
        });
        match preview.as_ref().map(|(_, f)| f) {
            Some(Ok(f)) => {
                for (k, v) in preview_rows(f) {
                    let _ = fm.info(ui, &k, galeed_ui::card::Show::Text(&v));
                }
            }
            Some(Err(why)) => fm.note(ui, &super::refusal_sentence(&crate::actions::Refusal::named(why.clone()))),
            None => {}
        }
        if let Some(why) = s.complaints.file.concluded().or(s.complaints.says.as_ref()) {
            fm.note(ui, &super::refusal_sentence(&crate::actions::Refusal::named(why.clone())));
        }
    }));
    let ready = matches!(preview, Some((_, Ok(_)))) && !s.reading_now(READ_SIX);
    if crate::window::desk::common::keys_row(ui, |ui| crate::window::desk::keys::key(ui, t(Key::ComplaintsTake), galeed_ui::button::Role::Secondary, ready).clicked()) {
        take = true;
    }
    if take {
        receive(s, guild, ui.ctx());
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let cols = [galeed_ui::own::table::Col::new(t(Key::ComplaintsColAt)), galeed_ui::own::table::Col::new(t(Key::IdSeatAuthor)), galeed_ui::own::table::Col::new(t(Key::ComplaintsColPresented)), galeed_ui::own::table::Col::new(t(Key::ColState))];
    let row_of = |i: usize| {
        let c = &rows[i];
        let (lamp, word) = state_of(c);
        vec![
            galeed_ui::own::table::Cell::Mono(s.time_text(c.at)),
            galeed_ui::own::table::Cell::Text(super::gstats::member_name(s, &c.judge)),
            galeed_ui::own::table::Cell::Note(t(if c.presented { Key::ComplaintsPresentedYes } else { Key::ComplaintsPresentedNo }).to_string()),
            crate::window::desk::common::pill(crate::window::desk::common::mark_of(lamp), word),
        ]
    };
    let generation = crate::window::desk::common::gen_of(s, (guild, rows.len()));
    let pick: Option<String> = crate::window::desk::common::section(ui, t(Key::ReviewTabComplaints), "", |ui| crate::window::desk::common::past_table(ui, "complaints.book", &cols, generation, rows.len(), row_of, true, t(Key::ComplaintsEmpty), &[]).0).map(|i| rows[i].id.clone());
    if pick.is_some() {
        s.complaints.open = pick;
    }
    let Some(open) = s.complaints.open.clone() else { return };
    let Some(c) = rows.iter().find(|x| x.id == open).cloned() else { return };
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    handle_card(ui, s, guild, &c);
}

fn case_words(s: &Shell, r: &crate::gcases::Row) -> String {
    super::gcases::parties_words(s, &r.seat.parties, &r.seat.case_id)
}

pub fn disposition_words(d: &str) -> String {
    t(state_key(d)).to_string()
}

pub(crate) fn fill_blocks(s: &mut Shell, c: &Complaint, tied: Option<&crate::gcases::Row>, chain: u64) {
    if s.complaints.filled.0 != c.id {
        s.complaints.filled = (c.id.clone(), c.presented);
        (s.complaints.from, s.complaints.to) = (String::new(), String::new());
    }
    if s.complaints.filled.1 {
        return;
    }
    if !s.complaints.from.is_empty() || !s.complaints.to.is_empty() {
        s.complaints.filled.1 = true;
        return;
    }
    let Some(block) = tied.and_then(|r| r.seat.block) else { return };
    let id = c.id.clone();
    let guild = s.account().unwrap_or_default();
    let w = if chain == s.first_chain() { s.line_first() } else { crate::endpoints::read_line(&s.data, &guild, chain) };
    let started = crate::desk_action::read(s, None, false, READ_COMPARE, move || {
        let head = crate::publish::Line::Wire(&w).open(chain).ok().and_then(|(net, eps)| galeed_chain::consensus::head_block(&net.wire, &eps, chain).ok()).map(|(h, _)| h);
        Box::new(move |s: &mut Shell| {
            if s.complaints.filled.0 == id && s.complaints.to.is_empty() {
                s.complaints.to = head.map(|h| h.to_string()).unwrap_or_default();
            }
        })
    });
    if started {
        s.complaints.from = block.to_string();
        s.complaints.filled.1 = true;
    }
}

fn handle_card(ui: &mut egui::Ui, s: &mut Shell, guild: &str, c: &Complaint) {
    let tied = (!c.case.is_empty()).then(|| crate::gcases::rows(&s.quality.profiles).into_iter().find(|r| r.seat.case_id.eq_ignore_ascii_case(&c.case))).flatten();
    let on = tied.as_ref().map_or_else(|| s.first_chain(), |r| r.item.chain_id);
    fill_blocks(s, c, tied.as_ref(), on);
    let mut open_case: Option<String> = None;
    let mut compare = false;
    let mut dispose = false;
    let mut remove = false;
    let mut anchor = false;
    let mut raw = vec![(t(Key::ComplaintsColId).to_string(), c.id.clone()), (t(Key::IdSeatAuthor).to_string(), c.judge.clone())];
    if !c.complainant.is_empty() {
        raw.push((t(Key::ComplaintsComplainant).to_string(), c.complainant.clone()));
    }
    if !c.case.is_empty() {
        raw.push((t(Key::ComplaintsCase).to_string(), c.case.clone()));
    }
    let done = complaints::dispose_refused(c).is_some();
    crate::window::desk::common::section(ui, t(Key::ComplaintsHandle), "", |ui| {
        galeed_ui::card::form(ui, |ui, fm| {
            crate::window::addrbook_own::party_line(ui, fm, s, t(Key::IdSeatAuthor), &c.judge);
            if !c.complainant.is_empty() {
                let role = t(if c.role == complaints::file::ROLE_BUYER { Key::RoleBuyer } else { Key::RoleSeller });
                crate::window::addrbook_own::party_line(ui, fm, s, &format!("{} · {role}", t(Key::ComplaintsComplainant)), &c.complainant);
            }
            let _ = fm.info(ui, t(Key::ComplaintsColAt), galeed_ui::card::Show::Text(&s.time_text(c.at)));
            match tied.as_ref() {
                Some(r) => {
                    if fm.row(ui, t(Key::ComplaintsCase), "", galeed_ui::card::Value::NavWith(&case_words(s, r))).clicked() {
                        open_case = Some(r.key());
                    }
                }
                None => {
                    let _ = fm.info(ui, t(Key::ComplaintsCase), galeed_ui::card::Show::Text(if c.case.is_empty() { t(Key::ComplaintsCaseNone) } else { t(Key::VerdictRefundUnread) }));
                }
            }
            if c.presented {
                let verdict = c.check.get("verdict").and_then(Value::as_str).unwrap_or_default();
                let said = match verdict {
                    "" => "—",
                    "GREEN" => t(Key::AuditPass),
                    "PARTIAL" => t(Key::DeskVerdictPartial),
                    _ => t(Key::U3CheckFail),
                };
                let _ = fm.info(ui, t(Key::ComplaintsCheck), galeed_ui::card::Show::Text(said));
            } else {
                let n = |k: &str| match c.ledger.get(k) {
                    Some(Value::Int(x)) => x.to_string(),
                    _ => "—".to_string(),
                };
                let dispatches = match c.ledger.get(crate::complaints::key::DISPATCHES) {
                    Some(Value::Int(x)) => x.to_string(),
                    _ if c.ledger.get(crate::complaints::key::JUDGE).is_some() => t(Key::BoardLabelUnaudited).to_string(),
                    _ => "—".to_string(),
                };
                let _ = fm.info(ui, t(Key::ComplaintsLedgerCompare), galeed_ui::card::Show::Text(&format!("{} / {dispatches}", n(crate::complaints::key::COMMITTED))));
            }
            if done {
                let _ = fm.info(ui, t(Key::ComplaintsDisposition), galeed_ui::card::Show::Text(&state_of(c).1));
                let _ = fm.info(ui, t(Key::StudioCardNote), if c.note.is_empty() { galeed_ui::card::Show::Empty("—") } else { galeed_ui::card::Show::Text(&c.note) });
            }
        });
        if c.presented {
            raw.push((t(Key::ComplaintsCheck).to_string(), canon_json(&c.check)));
        } else {
            if c.ledger != Value::Null {
                raw.push((t(Key::ComplaintsLedgerCompare).to_string(), canon_json(&c.ledger)));
            }
        }
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        if !c.presented {
            galeed_ui::card::form(ui, |ui, fm| {
                fm.field(ui, t(Key::StudioItemFromBlock), None, None, |ui, _| galeed_ui::input::line(ui, &mut s.complaints.from, ""));
                fm.field(ui, t(Key::ComplaintsTo), None, None, |ui, _| galeed_ui::input::line(ui, &mut s.complaints.to, ""));
                fm.keys(ui, |ui| {
                    if crate::window::desk::keys::key(ui, t(Key::ComplaintsLedgerRead), galeed_ui::button::Role::Secondary, !s.worker.busy()).clicked() {
                        compare = true;
                    }
                });
            });
            ui.add_space(galeed_ui::tokens::CARD_GAP);
        }
        galeed_ui::card::form(ui, |ui, fm| {
        if complaints::dispose_refused(c).is_none() {
            for d in complaints::DISPOSITIONS {
                if crate::window::desk::common::one_of(ui, fm, &format!("complaint-{d}"), t(state_key(d)), s.complaints.disposition == d) {
                    s.complaints.disposition = d.to_string();
                }
            }
            fm.field_tall(ui, t(Key::StudioCardNote), None, |ui, _| galeed_ui::input::area_hint(ui, &mut s.complaints.note, 3, ""));
            fm.free(ui, |ui| super::roster::details(ui, "complaints.details", &raw));
            fm.keys(ui, |ui| {
                if crate::window::desk::keys::write_key(ui, t(Key::ComplaintsDispose), galeed_ui::button::Role::Guide, complaints::disposition_ok(&s.complaints.disposition)).clicked() {
                    dispose = true;
                }
            });
        } else {
            raw.push((t(Key::ComplaintsHash).to_string(), c.hash.clone()));
            if !c.anchor.is_empty() {
                fm.row_with(ui, Some(galeed_ui::mark::Mark::Ok), t(Key::LampAnchored), "", galeed_ui::card::Value::None, |_| {});
                raw.push((t(Key::LampAnchored).to_string(), c.anchor.clone()));
            }
            fm.free(ui, |ui| super::roster::details(ui, "complaints.details", &raw));
            let anchorable = complaints::anchor_refused(c).is_none();
            if c.disposition == complaints::REMOVE || anchorable {
                fm.keys(ui, |ui| {
                    if anchorable && crate::window::desk::keys::key(ui, t(Key::DispatchGoAnchor), galeed_ui::button::Role::Secondary, !s.worker.busy()).clicked() {
                        anchor = true;
                    }
                    if c.disposition == complaints::REMOVE && crate::window::desk::keys::key(ui, t(Key::RosterRemove), galeed_ui::button::Role::Secondary, true).clicked() {
                        remove = true;
                    }
                });
            }
        }
        });
    });
    if compare {
        match complaints::period(&s.complaints.from, &s.complaints.to) {
            Err(e) => s.complaints.says = Some(e.to_string()),
            Ok(period) => {
                let prof = s.quality.profiles.iter().find(|x| x.of_record(&c.judge)).cloned();
                match prof {
                    Some(prof) => {
                        let w = if on == s.first_chain() { s.line_first() } else { crate::endpoints::read_line(&s.data, guild, on) };
                        let (guild, id) = (guild.to_string(), c.id.clone());
                        crate::desk_action::read(s, Some(ui.ctx()), true, READ_COMPARE, move || {
                            let got = crate::publish::Line::Wire(&w).open(w.chain_id).map(|(net, eps)| complaints::ledger_compare_on(&net, &eps, w.chain_id, &prof, period));
                            Box::new(move |s: &mut Shell| match got {
                                Ok(v) => {
                                    if let Err(e) = complaints::keep_ledger(&s.data, &guild, &id, v) {
                                        s.complaints.says = Some(e);
                                    }
                                }
                                Err(e) => s.complaints.says = Some(e),
                            })
                        });
                    }
                    None => s.complaints.says = Some(complaints::R_NEED_PROFILE.to_string()),
                }
            }
        }
    }
    if dispose {
        let (disposition, note) = (s.complaints.disposition.clone(), s.complaints.note.clone());
        match crate::desk_action::dispose_complaint(s, guild.to_string(), c.id.clone(), disposition, note) {
            Ok(_) => {
                s.complaints.disposition.clear();
                s.complaints.note.clear();
                s.toast.say(t(Key::ComplaintsDisposed));
            }
            Err(e) => s.complaints.says = Some(e),
        }
    }
    if remove {
        if let Some(d) = s.roster.draft.clone() {
            let keys_of = |listed: &str| complaints::keys_here(s, listed);
            match complaints::carry(&s.data.clone(), guild, d, c, &keys_of) {
                Ok(d) => {
                    s.roster_kept = Some(d.clone());
                    s.roster.draft = Some(d);
                    s.toast.say(t(Key::ComplaintsRemoved));
                    s.go(crate::state::Page::Guild);
                    s.roster.section = crate::window::desk::roster::SECTION_PUBLISH;
                }
                Err(e) => s.complaints.says = Some(e),
            }
        }
    }
    if anchor {
        s.complaints.confirming = true;
    }
    if let Some(key) = open_case {
        s.go(crate::state::Page::Cases);
        s.push(crate::desk_nav::Frame::GuildCase(key));
        return;
    }
    confirm_anchor(ui.ctx(), s, guild, c);
}

fn confirm_anchor(ctx: &egui::Context, s: &mut Shell, guild: &str, c: &Complaint) {
    if !s.complaints.confirming {
        return;
    }
    let body = vec![t(Key::GuildAnchorWhole).to_string()];
    let raw = vec![(t(Key::ComplaintsHash).to_string(), c.hash.clone()), (t(Key::TenureSucceedFrom).to_string(), crate::roster::written_address(guild)), (t(Key::ComplaintsDisposition).to_string(), canon_json(&c.doc))];
    let busy = s.worker.busy();
    let words = crate::window::desk::sheets::Confirm {
        id: "complaint-anchor",
        title: t(Key::DispatchGoAnchor),
        body: &body,
        raw: &raw,
        details: t(Key::ToastDetail),
        note: None,
        cancel: t(Key::CfBack),
        go: t(Key::StudioPublishGo),
        enabled: !busy,
        ..Default::default()
    };
    match crate::window::desk::sheets::confirm(ctx, &words) {
        Some(true) => {
            s.complaints.confirming = false;
            let wire = s.line_first();
            super::studio::sign_job(ctx, s, crate::work::Signing::ComplaintAnchor { wire, id: c.id.clone() });
            crate::desk_trace::mark(galeed::marks::Feature::G10);
        }
        Some(false) => s.complaints.confirming = false,
        None => {}
    }
}
