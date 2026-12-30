use crate::casepost as cp;
use crate::exhibits as ex;
use crate::lang::{fill1, fill2, t, Key};
use crate::state::Shell;
use crate::window::desk::chat::Here;
use galeed::json::Value;

pub const TABS: [Key; 3] = [Key::CaseTabOverview, Key::VerdictTabEvidence, Key::MsgTab];

pub fn tab_at(k: Key) -> u8 {
    TABS.iter().position(|x| *x == k).unwrap_or(0) as u8
}

pub(crate) fn stamp(s: &Shell) -> u64 {
    crate::window::desk::chat::stamp(s)
}

pub fn shown(s: &Shell, key: &str) -> Option<Vec<ex::Row>> {
    match &s.post.store {
        Some((k, _, Ok(rows))) if k == key => Some(rows.clone()),
        _ => None,
    }
}

pub enum Held {
    Reading,
    Unread(String),
    Rows(Vec<ex::Row>),
}

pub fn held(s: &Shell, key: &str) -> Held {
    match &s.post.store {
        Some((k, _, Err(why))) if k == key => Held::Unread(why.clone()),
        _ => shown(s, key).map_or(Held::Reading, Held::Rows),
    }
}

pub fn count(s: &Shell, key: &str) -> usize {
    shown(s, key).map_or(0, |r| r.len())
}

pub fn tab_words(s: &Shell, key: &str) -> Vec<String> {
    let held = count(s, key);
    TABS.iter().map(|k| if *k == Key::VerdictTabEvidence && held > 0 { format!("{}  {held}", t(*k)) } else { t(*k).to_string() }).collect()
}

pub fn load(s: &mut Shell, h: &Here, me: &str) {
    let st = stamp(s);
    let fresh = matches!(&s.post.store, Some((k, g, _)) if *k == h.key && *g == st);
    let want = (h.key.clone(), st);
    if fresh || s.post.store_loading.as_ref() == Some(&want) {
        return;
    }
    let Ok(c) = cp::case_ref(h.chain, &h.venue, &h.case) else { return };
    s.post.store_loading = Some(want.clone());
    let (data, me) = (s.data.clone(), me.to_string());
    let started = crate::desk_action::read(s, None, false, cp::READ, move || {
        let got = ex::rows_on(&data, &me, &c).map_err(|e| cp::said_text(&e));
        Box::new(move |s: &mut Shell| {
            if s.post.store_loading.as_ref() == Some(&want) {
                s.post.store_loading = None;
            }
            s.post.store = Some((want.0, want.1, got));
        })
    });
    if !started {
        s.post.store_loading = None;
    }
}

pub fn what(r: &ex::Row) -> Option<String> {
    let files = r.files?;
    Some(match r.messages {
        Some(n) if files > 0 => fill2(Key::EvMsgsFiles, &n.to_string(), &files.to_string()),
        Some(n) => fill1(Key::EvMsgs, &n.to_string()),
        None => fill1(Key::VerdictFilesN, &files.to_string()),
    })
}

pub fn title_of(r: &ex::Row) -> String {
    match what(r) {
        Some(w) => format!("{}{}{w}", ex::code_of(r), crate::verdict::LABEL_SEP),
        None => ex::code_of(r),
    }
}

fn who(labels: &[(String, String)], r: &ex::Row) -> String {
    match r.class {
        ex::CLASS_SEAT => String::new(),
        _ => labels.iter().find(|(a, _)| a.eq_ignore_ascii_case(&r.by)).map(|(_, l)| l.clone()).unwrap_or_else(|| crate::window::desk::chat::short(&r.by)),
    }
}

fn when(s: &Shell, r: &ex::Row) -> String {
    match (r.at, r.block) {
        (Some(at), _) => s.time_text(at),
        (None, Some(b)) => fill1(Key::VerdictAtBlock, &(b as usize).to_string()),
        _ => String::new(),
    }
}

pub fn sub_of(s: &Shell, labels: &[(String, String)], r: &ex::Row) -> String {
    let note = r.note.as_ref().map(|n| crate::lang::with_detail(t(Key::StudioCardNote), n.split_whitespace().collect::<Vec<_>>().join(" "))).unwrap_or_default();
    let parts: Vec<String> = [who(labels, r), when(s, r), crate::window::desk::chat::short(&r.manifest), note].into_iter().filter(|x| !x.is_empty()).collect();
    parts.join(crate::verdict::LABEL_SEP)
}

fn members_unread(r: &ex::Row) -> bool {
    r.state == ex::ROW_MISSING && r.why.as_deref() == Some(galeed_casepost::post::E_CHAIN_UNREAD)
}

pub fn standing(r: &ex::Row) -> (galeed_ui::mark::Mark, Option<(&'static str, galeed_ui::palette::Tone, bool)>) {
    use galeed_ui::{mark::Mark, palette::Tone};
    match r.state {
        ex::ROW_LANDED if r.savable() => (Mark::Ok, None),
        ex::ROW_LANDED => (Mark::Todo, Some((t(Key::HomeNotOpen), Tone::Grey, false))),
        ex::ROW_WAITING if r.refused.is_some() => (Mark::Warn, None),
        ex::ROW_WAITING => (Mark::Busy, Some((t(Key::StoreWaiting), Tone::Blue, true))),
        ex::ROW_MISSING if members_unread(r) => (Mark::Busy, Some((t(Key::MsgUnreadTitle), Tone::Grey, false))),
        ex::ROW_MISSING => (Mark::Todo, Some((t(Key::GovNotReceived), Tone::Grey, false))),
        state => {
            let said = crate::window::desk::chat::evidence_pill(state, r.why.as_deref().unwrap_or_default());
            (match state { ex::UNMATCHED => Mark::Bad, ex::CHECKING => Mark::Busy, _ => Mark::Todo }, Some(said))
        }
    }
}

pub fn pill(ui: &mut egui::Ui, said: (&str, galeed_ui::palette::Tone, bool)) {
    let (words, tone, live) = said;
    let _ = if live { galeed_ui::mark::pill_live(ui, words, tone) } else { galeed_ui::mark::pill(ui, words, tone) };
}

const NAV_ROOM: f32 = 15.0;

pub const GROUPS: [(&str, Key); 3] = [(ex::CLASS_PARTY, Key::ColParties), (ex::CLASS_VERIFIER, Key::IdSeatVerifier), (ex::CLASS_SEAT, Key::VerdictBySelf)];

pub fn tab(ui: &mut egui::Ui, s: &mut Shell, h: &Here, _parties: &str) {
    let Some(me) = crate::window::desk::chat::owner(s) else {
        super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(cp::NOT_JUDGE.to_string())));
        return;
    };
    load(s, h, &me);
    let rows = match held(s, &h.key) {
        Held::Rows(rows) => rows,
        Held::Unread(why) => {
            super::fault(ui, super::Unread::of(&crate::actions::Refusal::named(why)));
            return galeed_ui::card::form(ui, |ui, f| f.note(ui, t(Key::MsgUnreadTitle)));
        }
        Held::Reading => return galeed_ui::card::form(ui, |ui, f| f.note(ui, t(Key::PeekReading))),
    };
    if cp::last_round().is_some_and(|r| cp::all_down(&r)) {
        super::fault(ui, super::Unread::headed(Key::MsgRelaysDown, &crate::actions::Refusal::named(galeed_casepost::refuse::RELAY_DOWN.to_string())));
    }
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    let any_landed = rows.iter().any(ex::Row::savable);
    let busy = crate::window::desk::chat::busy(s);
    let save_all = crate::window::desk::common::keys_row(ui, |ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| crate::window::desk::keys::key(ui, t(Key::StoreSaveAll), galeed_ui::button::Role::Secondary, any_landed && !busy).clicked()).inner
    });
    if save_all {
        open_save(s, &h.key, None);
    }
    let mut add: Option<bool> = None;
    let mut save: Option<String> = None;
    let mut open: Option<ex::Row> = None;
    let mut again: Option<(bool, String)> = None;
    for (class, head) in GROUPS {
        let mine: Vec<&ex::Row> = rows.iter().filter(|r| r.class == class).collect();
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let pressed = galeed_ui::card::group_head(ui, t(head), |ui| {
                (class != ex::CLASS_PARTY) && crate::window::desk::keys::keyed(ui, galeed_ui::button::Key::new(t(Key::ReadNetAdd), galeed_ui::button::Role::Secondary).enabled(!busy).lead(galeed_ui::icons::Glyph::Plus)).clicked()
            });
            if pressed {
                add = Some(class == ex::CLASS_VERIFIER);
            }
            galeed_ui::card::form(ui, |ui, f| {
                if mine.is_empty() {
                    f.note(ui, t(Key::StoreNone));
                }
                for r in &mine {
                    f.key(("store-row", r.manifest.clone()));
                    let refused = r.refused.clone().filter(|_| r.state == ex::ROW_WAITING);
                    let (lead, said) = standing(r);
                    let nav = s.submissions.iter().any(|c| c.manifest.eq_ignore_ascii_case(&r.manifest));
                    let title = title_of(r);
                    let sub = match &refused {
                        Some(why) => super::refusal_sentence(&crate::actions::Refusal::named(why.clone())),
                        None if members_unread(r) => t(Key::MsgChainWait).to_string(),
                        None => sub_of(s, &labels, r),
                    };
                    let (resp, hit) = f.line(ui, Some(galeed_ui::card::Lead::Mark(lead)), &title, &sub, false, nav, galeed_ui::palette::c(galeed_ui::palette::C::Ink), |ui| {
                        if !nav {
                            ui.allocate_exact_size(egui::vec2(NAV_ROOM, 1.0), egui::Sense::hover());
                        }
                        match r.state {
                            ex::ROW_LANDED if r.savable() => galeed_ui::button::icon_key(ui, galeed_ui::icons::Glyph::Down, 26.0, !busy, t(Key::ReadNetSave)).clicked(),
                            ex::ROW_WAITING if refused.is_some() => {
                                if galeed_ui::button::icon_key(ui, galeed_ui::icons::Glyph::No, 26.0, !busy, t(Key::KitRemove)).clicked() {
                                    again = Some((false, r.manifest.clone()));
                                }
                                if galeed_ui::button::icon_key(ui, galeed_ui::icons::Glyph::Refresh, 26.0, !busy, t(Key::U3Retry)).clicked() {
                                    again = Some((true, r.manifest.clone()));
                                }
                                false
                            }
                            _ => {
                                if let Some(said) = said {
                                    pill(ui, said);
                                }
                                false
                            }
                        }
                    });
                    if hit {
                        save = Some(r.manifest.clone());
                    } else if resp.clicked() && nav {
                        open = Some((*r).clone());
                    }
                }
            });
        });
    }
    if let Some(m) = save {
        open_save(s, &h.key, Some(&m));
    }
    if let Some((retry, m)) = again {
        if let Ok(c) = cp::case_ref(h.chain, &h.venue, &h.case) {
            let (data, owner, now) = (s.data.clone(), me.to_string(), crate::deskcore::now());
            if retry {
                match s.signer() {
                    Some(signer) => crate::window::desk::chat::spawn(
                        s,
                        move || {
                            let key = crate::publish::signing_key(&data, &signer).map_err(|r| (r.name(), String::new()))?;
                            ex::retry_self(&data, &owner, &key, &c, &m, now)
                        },
                        added,
                    ),
                    None => s.fail(crate::actions::Refusal::named(galeed_cli::names::R_NO_KEY.to_string())),
                }
            } else {
                crate::window::desk::chat::spawn(s, move || ex::drop_self(&data, &owner, &c, &m), |s, _| s.post.local += 1);
            }
        }
    }
    if let Some(verifier) = add {
        s.post.adding = Some(cp::Adding { key: h.key.clone(), verifier, ..cp::Adding::default() });
    }
    if let Some(r) = open {
        if let Some(c) = s.submissions.iter().find(|c| c.manifest.eq_ignore_ascii_case(&r.manifest)).map(crate::verdict::submission_key) {
            s.go(crate::state::Page::Verdicts);
            s.push(crate::desk_nav::Frame::Submission(c));
        }
    }
    sheets(ui, s, h, &me);
}

pub fn parties_of(s: &Shell, h: &Here) -> String {
    let labels = crate::window::desk::cases::party_labels(s).unwrap_or_default();
    s.seats.iter().position(|x| x.case_id.eq_ignore_ascii_case(&h.case) && x.seat == h.seat).map(|i| crate::window::desk::cases::case_name(s, &labels, i)).unwrap_or_default()
}

const SAVED_IN: &str = "savedIn";

pub fn open_save(s: &mut Shell, key: &str, manifest: Option<&str>) {
    let dir = ex::save_dir(&s.data).display().to_string();
    s.post.saving = Some(cp::Saving { key: key.to_string(), manifest: manifest.map(str::to_string), dir, picking: false });
}

fn added(s: &mut Shell, v: &Value) {
    if v.get("ok") == Some(&Value::Bool(true)) {
        done(s, t(Key::StoreAdded));
    } else {
        s.post.local += 1;
        let why = ["token", "refused", "reason"].iter().find_map(|k| v.get(k).and_then(Value::as_str)).unwrap_or(ex::E_CHAIN).to_string();
        s.fail(crate::actions::Refusal::named(why));
    }
}

fn done(s: &mut Shell, words: &str) {
    s.post.local += 1;
    s.toast.say(words);
}

pub fn sheets(ui: &mut egui::Ui, s: &mut Shell, h: &Here, me: &str) {
    save_sheet(ui, s, h, me);
    add_sheet(ui, s, h, me);
}

fn save_sheet(ui: &mut egui::Ui, s: &mut Shell, h: &Here, me: &str) {
    use galeed_ui::{button::Role, fields, sheet, tokens as tk};
    let Some(mut sv) = s.post.saving.clone().filter(|x| x.key == h.key) else { return };
    let id = egui::Id::new(("galeed-store-save", h.key.as_str()));
    if let Some(p) = crate::window::desk::common::pick_at(ui.ctx(), id, std::mem::take(&mut sv.picking).then_some(crate::platform::Pick::Folder)).filter(|p| !p.is_empty()) {
        sv.dir = p;
    }
    let (mut go, mut back, mut pick) = (false, false, false);
    let busy = crate::window::desk::chat::busy(s);
    let mut typed = sv.dir.clone();
    let out = sheet::show(
        ui.ctx(),
        sheet::Spec::new("store-save", tk::SHEET_W),
        &mut typed,
        |ui, typed| {
            sheet::title(ui, t(Key::StoreSaveTitle), "");
            fields::stack(ui, |ui, st| {
                let (_, hit) = st.field(ui, t(Key::StoreSaveIn), None, None, |ui, w| fields::joined(ui, typed, "", w, fields::Look::default(), Some(|ui: &mut egui::Ui| fields::inner_key(ui, t(Key::PickFolder), None).clicked())));
                pick = hit.unwrap_or(false);
            });
        },
        |ui, typed| {
            go = crate::window::desk::keys::key(ui, t(Key::ReadNetSave), Role::Primary, !busy && !typed.trim().is_empty()).clicked();
            back = crate::window::common::foot_cancel(ui, true);
        },
    );
    sv.dir = typed;
    sv.picking = pick;
    if back || out.esc {
        s.post.saving = None;
        return;
    }
    if go {
        s.post.saving = None;
        let Ok(c) = cp::case_ref(h.chain, &h.venue, &h.case) else { return };
        let (data, me, dir, manifest, parties) = (s.data.clone(), me.to_string(), std::path::PathBuf::from(sv.dir.trim()), sv.manifest.clone(), parties_of(s, h));
        crate::window::desk::chat::spawn(s, move || ex::save_into(&data, &me, &c, manifest.as_deref(), &dir, Some(&parties)).map(|v| galeed_cli::cmd::with(v, SAVED_IN, galeed_cli::cmd::s(&ex::save_place(&dir, Some(&parties)).display().to_string()))), |s, v| {
            let failed: Vec<String> = v.get("rows").and_then(Value::as_arr).map(|a| a.iter().filter(|x| x.get("ok") != Some(&Value::Bool(true))).filter_map(|x| x.get("token").and_then(Value::as_str).map(str::to_string)).collect()).unwrap_or_default();
            match failed.first() {
                Some(why) => s.fail(crate::actions::Refusal::named(why.clone())),
                None => {
                    s.post.local += 1;
                    let at = v.get(SAVED_IN).and_then(Value::as_str).unwrap_or_default();
                    s.toast.say_landed(t(Key::SettingSaved), &[std::path::PathBuf::from(at)]);
                }
            }
        });
        return;
    }
    s.post.saving = Some(sv);
}

fn verifiers(s: &Shell, h: &Here) -> Vec<String> {
    let Some(i) = s.seats.iter().position(|x| x.case_id.eq_ignore_ascii_case(&h.case) && x.seat == h.seat) else { return Vec::new() };
    s.committed.iter().find(|c| c.case_id.eq_ignore_ascii_case(&s.seats[i].case_id)).map(|c| c.set.verifiers.clone()).unwrap_or_default()
}

fn add_sheet(ui: &mut egui::Ui, s: &mut Shell, h: &Here, me: &str) {
    use galeed_ui::{button::Role, fields, sheet, tokens as tk};
    let Some(mut ad) = s.post.adding.clone().filter(|x| x.key == h.key) else { return };
    let id = egui::Id::new(("galeed-store-add", h.key.as_str()));
    let ask = std::mem::take(&mut ad.picking).then_some(if ad.verifier { crate::platform::Pick::Folder } else { crate::platform::Pick::File });
    if let Some(p) = crate::window::desk::common::pick_at(ui.ctx(), id, ask).filter(|p| !p.is_empty()) {
        if ad.verifier {
            ad.pack = p;
        } else if !ad.files.iter().any(|f| f.to_string_lossy() == p) {
            ad.files.push(std::path::PathBuf::from(p));
        }
    }
    let candidates = verifiers(s, h);
    if ad.verifier && ad.who.is_empty() {
        if let Some(first) = candidates.first() {
            ad.who = first.clone();
        }
    }
    let (mut go, mut back, mut pick) = (false, false, false);
    let mut drop: Option<usize> = None;
    let busy = crate::window::desk::chat::busy(s);
    let ready = !busy && if ad.verifier { galeed::hexform::is_hex20(&ad.who.to_ascii_lowercase()) && !ad.pack.trim().is_empty() } else { !ad.files.is_empty() };
    let out = sheet::show(
        ui.ctx(),
        sheet::Spec::new("store-add", tk::SHEET_W),
        &mut ad,
        |ui, ad| {
            if ad.verifier {
                sheet::title(ui, t(Key::StoreAddVerifier), t(Key::StoreAddVerifierSub));
            } else {
                sheet::title(ui, t(Key::StoreAddSelf), t(Key::StoreAddSub));
            }
            fields::stack(ui, |ui, st| {
                if ad.verifier {
                    let look = fields::Look { mono: true, ..Default::default() };
                    st.field(ui, t(Key::IdSeatVerifier), None, None, |ui, w| {
                        if candidates.len() > 1 {
                            let at = candidates.iter().position(|c| c.eq_ignore_ascii_case(&ad.who)).unwrap_or(0);
                            let shorts: Vec<String> = candidates.iter().map(|c| crate::window::desk::chat::short(c)).collect();
                            let words: Vec<&str> = shorts.iter().map(String::as_str).collect();
                            if let Some(i) = galeed_ui::seg::tabs(ui, "store-add-verifier", &words, at) {
                                ad.who = candidates[i].clone();
                            }
                        } else {
                            let _ = fields::joined(ui, &mut ad.who, "0x…", w, look, None::<fn(&mut egui::Ui)>);
                        }
                    });
                    let (_, hit) = st.field(ui, t(Key::StorePack), None, None, |ui, w| fields::joined(ui, &mut ad.pack, "", w, fields::Look::default(), Some(|ui: &mut egui::Ui| fields::inner_key(ui, t(Key::PickFolder), None).clicked())));
                    pick = hit.unwrap_or(false);
                } else {
                    let mut shown = ad.files.iter().filter_map(|f| f.file_name().map(|n| n.to_string_lossy().into_owned())).collect::<Vec<_>>().join("、");
                    let (_, hit) = st.field(ui, t(Key::U3File), None, None, |ui, w| fields::joined(ui, &mut shown, "", w, fields::Look::default(), Some(|ui: &mut egui::Ui| fields::inner_key(ui, t(Key::PickFile), None).clicked())));
                    pick = hit.unwrap_or(false);
                }
            });
            if !ad.verifier && !ad.files.is_empty() {
                galeed_ui::card::form(ui, |ui, f| {
                    for (i, p) in ad.files.iter().enumerate() {
                        f.key(("store-add-file", i));
                        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        let (_, x) = f.line(ui, Some(galeed_ui::card::Lead::Glyph(galeed_ui::icons::Glyph::File)), &name, "", false, false, galeed_ui::palette::c(galeed_ui::palette::C::Ink), |ui| galeed_ui::button::icon_key(ui, galeed_ui::icons::Glyph::No, 26.0, true, t(Key::KitRemove)).clicked());
                        if x {
                            drop = Some(i);
                        }
                    }
                });
            }
        },
        |ui, _| {
            go = crate::window::desk::keys::key(ui, t(Key::StoreAddKey), Role::Primary, ready).clicked();
            back = crate::window::common::foot_cancel(ui, true);
        },
    );
    if let Some(i) = drop {
        ad.files.remove(i);
    }
    ad.picking = pick;
    if back || out.esc {
        s.post.adding = None;
        return;
    }
    if go {
        s.post.adding = None;
        let Ok(c) = cp::case_ref(h.chain, &h.venue, &h.case) else { return };
        let (data, me, now) = (s.data.clone(), me.to_string(), crate::deskcore::now());
        let Some(signer) = s.signer() else {
            s.fail(crate::actions::Refusal::named(galeed_cli::names::R_NO_KEY.to_string()));
            return;
        };
        if ad.verifier {
            let (who, pack) = (ad.who.to_ascii_lowercase(), std::path::PathBuf::from(ad.pack.trim()));
            crate::window::desk::chat::spawn(s, move || ex::add_verifier(&data, &me, &c, &who, &pack, now), |s, _| done(s, t(Key::StoreAdded)));
        } else {
            let files = ad.files.clone();
            crate::window::desk::chat::spawn(
                s,
                move || {
                    let key = crate::publish::signing_key(&data, &signer).map_err(|r| (r.name(), String::new()))?;
                    let read = ex::read_files(&files)?;
                    ex::add_self(&data, &me, &key, &c, &read, now)
                },
                added,
            );
        }
        return;
    }
    s.post.adding = Some(ad);
}
