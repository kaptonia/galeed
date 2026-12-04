use galeed_ui::palette::{c, C};
use crate::doorcheck::{self, Checked, Owned};
use crate::lang::{t, with_detail, Key};
use crate::state::Shell;
use crate::work::Reading;
use galeed::json::Value;

pub const INTAKE_PASTE: usize = 0;
pub const INTAKE_FILE: usize = 1;
pub const INTAKE_RECORD: usize = 2;

pub const R_KITS_UNREADABLE: &str = "picked-folder-unreadable";

pub const CHECKS: [&str; 6] = ["note", "pass", "clock", "ledger", "anchor", "bench"];

#[derive(Clone, Debug)]
pub struct Form {
    pub open: bool,
    pub intake: usize,
    pub payload: String,
    pub file: String,
    pub said: Option<&'static str>,
    pub judge: String,
    pub judge_from: &'static str,
    pub contract: String,
    pub kits: String,
    pub kits_unread: bool,
    pub candidates: Vec<String>,
    pub endpoint: String,
    pub registry: String,
    pub start: String,
    pub bench: bool,
    pub own_clock: bool,
    pub record: Option<(String, Vec<u8>)>,
    pub sent: Option<Owned>,
    pub checked: Option<Checked>,
    pub home: Vec<(u64, String, String, String)>,
}

pub fn home_rows(data: &std::path::Path, account: &str) -> Vec<(u64, String, String, String)> {
    let Some(s) = crate::endpoints::family_home(data, account).and_then(|h| crate::settings::Settings::read(&h).ok()) else { return Vec::new() };
    s.chains.iter().filter(|c| c.standing.anchors() && !c.nodes.is_empty()).map(|c| (c.chain_id, c.nodes.join(crate::endpoints::SEP), crate::key::Address(c.registry).hex(), c.from_block.to_string())).collect()
}

impl Default for Form {
    fn default() -> Form {
        let row = &crate::deploy::KNOWN[0];
        Form {
            open: false,
            intake: INTAKE_PASTE,
            payload: String::new(),
            file: String::new(),
            said: None,
            judge: String::new(),
            judge_from: doorcheck::FROM_TYPED,
            contract: String::new(),
            kits: String::new(),
            kits_unread: false,
            candidates: Vec::new(),
            endpoint: crate::own::preset_urls(row).join(crate::endpoints::SEP),
            registry: row.registry.to_string(),
            start: row.from_block.to_string(),
            bench: false,
            own_clock: false,
            record: None,
            sent: None,
            checked: None,
            home: Vec::new(),
        }
    }
}

impl Form {
    pub fn follow_chain(&mut self, chain: u64) {
        let preset = |d: &crate::deploy::Deployment| (crate::own::preset_urls(d).join(crate::endpoints::SEP), d.registry.to_string(), d.from_block.to_string());
        let now = (self.endpoint.clone(), self.registry.clone(), self.start.clone());
        let held = |(_, e, r, s): &(u64, String, String, String)| (e.clone(), r.clone(), s.clone());
        let untouched = crate::deploy::KNOWN.iter().any(|d| preset(d) == now) || self.home.iter().any(|h| held(h) == now);
        if !untouched {
            return;
        }
        if let Some(h) = self.home.iter().find(|(c, ..)| *c == chain) {
            (self.endpoint, self.registry, self.start) = held(h);
        } else if let Some(d) = crate::deploy::KNOWN.iter().find(|d| d.chain_id == chain) {
            (self.endpoint, self.registry, self.start) = preset(d);
        }
    }

    pub fn door_chain(&self, seat: Option<u64>) -> Option<u64> {
        let d = galeed_papers::payload::decode(&payload_bytes(&self.payload)).ok()?;
        let case = galeed::json::read_open(&d.note)?.get(galeed_cli::names::D_CASE).cloned()?;
        Some(galeed_cli::papers::case_seat(&case).map(|(c, ..)| c).or(seat).unwrap_or(galeed_cli::chain::first().id))
    }

    pub fn start_bad(&self) -> bool {
        !self.start.trim().is_empty() && self.start.trim().parse::<u64>().is_err()
    }

    pub fn kits_bad(&self) -> bool {
        self.kits_unread
    }

    pub fn set_kits(&mut self, kits: String) {
        self.kits_unread = crate::doorcheck::kits_unread(&kits);
        self.kits = kits;
    }

    pub fn owned(&self, device_now: u64, seat: u64) -> Owned {
        let chain = self.door_chain((seat != 0).then_some(seat)).unwrap_or(seat);
        let mut net = self.clone();
        net.follow_chain(chain);
        Owned {
            payload: payload_bytes(&self.payload),
            judge: self.judge.trim().to_string(),
            judge_from: self.judge_from,
            endpoint: net.endpoint.trim().to_string(),
            chain_id: chain,
            registry: net.registry.trim().to_string(),
            start: net.start.trim().parse().ok(),
            bench: self.bench,
            own_clock: self.own_clock.then_some(device_now),
            record: self.record.as_ref().filter(|_| self.intake == INTAKE_RECORD).map(|(_, b)| b.clone()),
            kits: Some(self.kits.trim().to_string()).filter(|k| !k.is_empty()),
        }
    }
}

pub fn payload_bytes(text: &str) -> Vec<u8> {
    text.trim().as_bytes().to_vec()
}


pub fn open(s: &mut Shell) -> Result<(), crate::actions::Refusal> {
    s.door.open = true;
    Ok(())
}


pub fn take_file(f: &mut Form, bytes: &[u8]) {
    take(f, crate::passscan::from_file(bytes));
}

pub fn take_record(f: &mut Form, path: &str) -> Result<(), String> {
    f.intake = INTAKE_RECORD;
    f.checked = None;
    let read = crate::actions::read_handed(std::path::Path::new(path.trim())).ok_or_else(|| super::R_UNREADABLE.to_string());
    match read.and_then(|b| doorcheck::refusal_papers(&b).map(|(payload, ..)| (payload, b))) {
        Ok((payload, bundle)) => {
            f.payload = String::from_utf8_lossy(&payload).into_owned();
            f.record = Some((path.to_string(), bundle));
            Ok(())
        }
        Err(why) => {
            f.record = None;
            Err(why)
        }
    }
}

fn take(f: &mut Form, got: Result<Vec<u8>, &'static str>) {
    f.payload.clear();
    match got {
        Ok(p) => {
            f.payload = String::from_utf8_lossy(&p).to_string();
            f.said = None;
        }
        Err(why) => f.said = Some(why),
    }
    f.checked = None;
}

pub fn take_contract(f: &mut Form, bytes: &[u8]) {
    drop_contract_judge(f);
    f.candidates = doorcheck::judges_in_contract(bytes);
    if let [one] = f.candidates.as_slice() {
        f.judge = one.clone();
        f.judge_from = doorcheck::FROM_CONTRACT;
    }
}

fn drop_contract_judge(f: &mut Form) {
    f.candidates.clear();
    if f.judge_from == doorcheck::FROM_CONTRACT {
        f.judge.clear();
        f.judge_from = doorcheck::FROM_TYPED;
    }
}

pub fn pick(f: &mut Form, i: usize) {
    if let Some(a) = f.candidates.get(i) {
        f.judge = a.clone();
        f.judge_from = doorcheck::FROM_CONTRACT;
    }
}

pub fn submit(ctx: &egui::Context, s: &mut Shell) {
    if s.door.start_bad() {
        s.fail(crate::actions::Refusal::named(super::settings::START_BLOCK_BAD.to_string()));
        return;
    }
    let kits = s.door.kits.clone();
    s.door.set_kits(kits);
    if s.door.kits_bad() {
        s.fail(crate::actions::Refusal::named(R_KITS_UNREADABLE.into()));
        return;
    }
    let owned = s.door.owned(super::now(), s.seat_chain().unwrap_or(0));
    s.door.sent = Some(owned.clone());
    s.door.checked = None;
    crate::desk_action::apply(s, Some(ctx), crate::desk_action::Action::LongRead(Reading::Door(Box::new(owned))));
}

pub fn mark_of(state: &str) -> galeed_ui::mark::Mark {
    match state {
        "PASS" => galeed_ui::mark::Mark::Ok,
        "FAIL" => galeed_ui::mark::Mark::Bad,
        _ => galeed_ui::mark::Mark::Todo,
    }
}

pub fn tone_of(verdict: &str) -> (galeed_ui::palette::Tone, Key) {
    match verdict {
        "GREEN" => (galeed_ui::palette::Tone::Ok, Key::AuditPass),
        "PARTIAL" => (galeed_ui::palette::Tone::Warn, Key::DeskVerdictPartial),
        _ => (galeed_ui::palette::Tone::Bad, Key::U3CheckFail),
    }
}


fn token_text(v: Option<&Value>) -> String {
    match v {
        Some(Value::Str(x)) => x.clone(),
        Some(Value::Arr(a)) => a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" · "),
        _ => String::new(),
    }
}

fn label(ui: &mut egui::Ui, s: &str) {
    crate::window::desk::note_row(ui, s);
}

pub fn show(ctx: &egui::Context, s: &mut Shell) {
    if let Some(path) = crate::window::desk_window::page_dropped(ctx, s, None) {
        s.door.intake = INTAKE_FILE;
        s.door.file = path.display().to_string();
        read_file(s);
    }
    super::full(ctx, "door", crate::window::desk::dims::SEED_CARD_WIDTH, |ui| {
        let h = ui.ctx().content_rect().height() * 0.8;
        crate::window::desk::common::scroll(ui, h, "door", |ui| body(ui, s));
    });
    keep_keyboard(ctx, s);
}

const KEYBOARD_PASTE: &str = "door.keyboard.paste";
const KEYBOARD_JUDGE: &str = "door.keyboard.judge";

fn keep_keyboard(ctx: &egui::Context, s: &Shell) {
    let id_of = |k: &str| ctx.data(|d| d.get_temp::<egui::Id>(egui::Id::new(k)));
    let (paste, judge) = (id_of(KEYBOARD_PASTE), id_of(KEYBOARD_JUDGE));
    let focused = ctx.memory(|m| m.focused());
    if [paste, judge].into_iter().flatten().any(|id| Some(id) == focused) {
        return;
    }
    if let Some(id) = (s.door.intake == INTAKE_PASTE).then_some(paste).flatten().or(judge) {
        ctx.memory_mut(|m| m.request_focus(id));
    }
}

pub fn take_path(s: &mut Shell, path: &str) {
    s.door.intake = INTAKE_FILE;
    s.door.file = path.to_string();
    read_file(s);
}

fn read_file(s: &mut Shell) {
    let path = std::path::PathBuf::from(s.door.file.trim());
    match crate::actions::read_handed(&path) {
        Some(b) => take_file(&mut s.door, b.as_slice()),
        None => take(&mut s.door, Err(crate::passscan::WHY_UNKNOWN_FILE)),
    }
}

fn labelled<R>(ui: &mut egui::Ui, label: &str, note: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    crate::window::desk::common::field(ui, label, None, |ui| {
        let r = add(ui);
        if !note.is_empty() {
            galeed_ui::paint::text(ui, note, galeed_ui::tokens::Type::Small, c(C::Ink3));
        }
        r
    })
}

fn network_rows(f: &Form, chain: Option<u64>) -> Vec<(&'static str, Vec<String>, bool)> {
    let name = match chain {
        None => t(Key::DoorNetFromPass).to_string(),
        Some(c) => crate::deploy::KNOWN.iter().find(|d| d.chain_id == c).map_or_else(|| c.to_string(), |d| t(d.label).to_string()),
    };
    if chain.is_none() {
        return vec![(t(Key::SetChain), vec![name], false)];
    }
    vec![
        (t(Key::SetChain), vec![name], false),
        (t(Key::SetNodes), f.endpoint.split(crate::endpoints::SEP).map(str::trim).filter(|e| !e.is_empty()).map(str::to_string).collect(), true),
        (t(Key::StudioWireRegistry), vec![f.registry.clone()], true),
        (t(Key::StudioWireStart), vec![f.start.clone()], false),
    ]
}

fn body(ui: &mut egui::Ui, s: &mut Shell) {
    super::title(ui, t(Key::DoorEntry));
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, t(Key::DoorPass), "", |ui| galeed_ui::card::card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = galeed_ui::tokens::S3;
        let tabs = [t(Key::MenuPaste), t(Key::DoorIntakeFile), t(Key::DeskBlockedOne)];
        crate::window::desk::common::tabs(ui, "door.intake", &tabs, &[], &mut s.door.intake);
        if s.door.intake == INTAKE_RECORD {
            let mut path = s.door.record.as_ref().map(|(p, _)| p.clone()).unwrap_or_default();
            if super::pick_field(ui, t(Key::DoorRecordFile), &mut path, crate::platform::Pick::File) {
                if let Err(why) = take_record(&mut s.door, &path) {
                    s.fail(crate::actions::Refusal::named(why));
                }
            }
            if let Some(at) = s.door.checked.as_ref().and_then(|c| c.record_at) {
                label(ui, &with_detail(t(Key::DoorRecordAt), crate::clock::time_text(at, s.zone())));
            }
        } else if s.door.intake == INTAKE_PASTE {
            let r = galeed_ui::input::area_hint(ui, &mut s.door.payload, 3, t(Key::DoorPasteHint));
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(KEYBOARD_PASTE), r.id));
        } else {
            let chosen = (!s.door.file.trim().is_empty()).then(|| galeed_ui::width::file_name(&s.door.file));
            let ask = crate::window::desk::common::drop_zone(ui, "door.file", t(Key::DoorFileHint), chosen.as_deref().map(|n| (n, t(Key::DoorFileChange))), 96.0);
            if let Some(got) = crate::window::desk::common::pick_at(ui.ctx(), egui::Id::new("door.file.pick"), ask.then_some(crate::platform::Pick::File)) {
                s.door.file = got;
                read_file(s);
            }
            if !s.door.payload.is_empty() {
                label(ui, &with_detail(t(Key::DoorFileGot), s.door.payload.len()));
            }
        }
        if let Some(why) = s.door.said {
            super::fault(ui, &with_detail(t(Key::DoorSaid), crate::window::desk::member(crate::lang::Key::of_door_why(&(why)))), "", why);
        }
    }));
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, t(Key::IdSeatAuthor), "", |ui| galeed_ui::card::card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = galeed_ui::tokens::CARD_GAP;
        let from = if s.door.judge_from == doorcheck::FROM_CONTRACT { crate::window::desk::member(crate::lang::Key::of_door_judge_from(&(s.door.judge_from))) } else { "" };
        labelled(ui, t(Key::Address), from, |ui| {
            let r = super::field(ui, &mut s.door.judge, "0x…");
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(KEYBOARD_JUDGE), r.id));
            if r.changed() {
                s.door.judge_from = doorcheck::FROM_TYPED;
            }
        });
        if super::pick_field(ui, t(Key::DoorContractHint), &mut s.door.contract, crate::platform::Pick::File) {
            match crate::actions::read_handed(std::path::Path::new(s.door.contract.trim())) {
                Some(b) => take_contract(&mut s.door, b.as_slice()),
                None => {
                    drop_contract_judge(&mut s.door);
                    s.fail(crate::actions::Refusal::named(super::R_UNREADABLE.into()));
                }
            }
        }
        let unread = s.door.kits_bad().then(|| super::said(super::R_UNREADABLE));
        crate::window::desk::common::field_said(ui, t(Key::DoorKits), None, unread.as_deref().map(|w| (w, true)), |ui| {
            let (hit, who) = super::path_row(ui, "", &s.door.kits, t(Key::PickFolder), t(Key::PickNone));
            if !s.door.kits.trim().is_empty() && crate::window::desk::keys::key(ui, t(Key::PickClear), galeed_ui::button::Role::Secondary, true).clicked() {
                s.door.set_kits(String::new());
            }
            if let Some(got) = crate::window::desk::common::pick_at(ui.ctx(), who, hit.then_some(crate::platform::Pick::Folder)) {
                s.door.set_kits(got);
            }
        });
        if s.door.candidates.len() > 1 {
            labelled(ui, t(Key::DoorContractPick), "", |ui| {
                let mut picked = None;
                for (i, a) in s.door.candidates.iter().enumerate() {
                    if super::link(ui, &crate::window::desk::rail::short(a)).clicked() {
                        picked = Some(i);
                    }
                }
                if let Some(i) = picked {
                    pick(&mut s.door, i);
                }
            });
        }
    }));
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, t(Key::SetChain), "", |ui| {
        galeed_ui::card::card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = galeed_ui::tokens::S4;
            let chain = s.door.door_chain(s.seat_chain());
            if let Some(c) = chain {
                if let Some(a) = s.account() {
                    s.door.home = Some(home_rows(&s.data, &a)).filter(|r| r.len() > 1).unwrap_or_default();
                }
                s.door.follow_chain(c);
            }
            for (title, lines, mono) in network_rows(&s.door, chain) {
                labelled(ui, title, "", |ui| {
                    for l in &lines {
                        let ty = if mono { galeed_ui::tokens::Type::Mono } else { galeed_ui::tokens::Type::Body };
                        ui.add(egui::Label::new(egui::RichText::new(l).font(ty.font()).color(c(C::Ink))).wrap());
                    }
                });
            }
        });
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        galeed_ui::card::form(ui, |ui, form| {
            form.row_with(ui, None, t(Key::DoorBench), "", galeed_ui::card::Value::None, |ui| {
                crate::window::desk::common::flip(ui, &mut s.door.bench, true);
            });
            form.row_with(ui, None, t(Key::DoorOwnClock), "", galeed_ui::card::Value::None, |ui| {
                crate::window::desk::common::flip(ui, &mut s.door.own_clock, true);
            });
        })
    });
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let w = ui.available_width();
    ui.allocate_ui_with_layout(egui::vec2(w, galeed_ui::tokens::KEY_H), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = galeed_ui::tokens::KEY_GAP;
        if crate::window::desk::keys::key(ui, t(Key::DoorCheck), galeed_ui::button::Role::Primary, !s.door.payload.trim().is_empty()).clicked() {
            submit(ui.ctx(), s);
        }
        if crate::window::desk::keys::key(ui, t(Key::OldDataBack), galeed_ui::button::Role::Secondary, true).clicked() {
            s.door = Form::default();
        }
    });
    if let Some(sent) = s.door.sent.as_ref() {
        if s.door.owned(sent.own_clock.unwrap_or(0), s.seat_chain().unwrap_or(0)) != *sent {
            s.door.sent = None;
            s.door.checked = None;
        }
    }
    if let Some(c) = s.door.checked.clone() {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        result(ui, &c);
    } else if s.door.sent.is_some() && s.worker.reading() {
        ui.add_space(galeed_ui::tokens::CARD_GAP);
        checking(ui, doorcheck::progress());
    }
}

fn checking(ui: &mut egui::Ui, told: Option<bool>) {
    crate::window::desk::common::section(ui, t(Key::DoorResult), "", |ui| galeed_ui::card::card(ui, |ui| {
        let head = |name: &str| crate::window::desk::member(crate::lang::Key::of_door_check(&(name)));
        galeed_ui::states::okline(ui, galeed_ui::mark::Mark::Work, &format!("{} · {}", head("ledger"), t(Key::StructureChecking)));
        if told == Some(true) {
            galeed_ui::states::okline(ui, galeed_ui::mark::Mark::Ok, &format!("{} · {}", head("anchor"), t(Key::DispatchCounts)));
        }
        galeed_ui::mark::pill_live(ui, t(Key::StructureChecking), galeed_ui::palette::Tone::Blue);
    }));
}

fn result(ui: &mut egui::Ui, c: &Checked) {
    crate::window::desk::common::section(ui, t(Key::DoorResult), "", |ui| galeed_ui::card::card(ui, |ui| {
        if let Some(why) = &c.record_fail {
            super::fault(ui, &super::said(why), "", why);
            return;
        }
        if let Some(face) = &c.payload_fail {
            let token = face.get("token").map(|v| token_text(Some(v))).unwrap_or_default();
            super::fault(ui, &with_detail(t(Key::DoorPayloadBad), super::check_token_words(&token)), "", &token);
            return;
        }
        if c.one_witness {
            super::fault(ui, t(Key::DoorOneWitness), t(Key::DoorCheckAgain), galeed_cli::exit::R_ONE_WITNESS);
            return;
        }
        if let Some(why) = c.undecided() {
            let head = crate::window::desk::member(crate::lang::Key::of_door_check(&("anchor")));
            let line = if why == galeed_cli::door_fast::N_NOT_DISPATCHED {
                format!("{head} · {} · {}", t(Key::CheckUndecided), super::check_token_words("NOT_DISPATCHED"))
            } else {
                format!("{head} · {}", t(Key::CheckUndecided))
            };
            galeed_ui::states::okline(ui, galeed_ui::mark::Mark::Todo, &line);
            galeed_ui::mark::pill(ui, t(Key::CheckUndecided), galeed_ui::palette::Tone::Grey);
            return;
        }
        let r = c.result();
        for name in CHECKS {
            let one = r.get("checks").and_then(|x| x.get(name));
            let state = one.and_then(|x| x.get("state")).and_then(Value::as_str).unwrap_or_default();
            let token = token_text(one.and_then(|x| x.get("token")));
            let head = crate::window::desk::member(crate::lang::Key::of_door_check(&(name)));
            let state_word = super::check_state_word(state);
            let line = if token.is_empty() { format!("{head} · {state_word}") } else { format!("{head} · {state_word} · {}", super::check_token_words(&token)) };
            galeed_ui::states::okline(ui, mark_of(state), &line);
        }
        let (tone, key) = tone_of(&c.verdict());
        galeed_ui::mark::pill(ui, t(key), tone);
        if c.offline {
            galeed_ui::states::okline(ui, galeed_ui::mark::Mark::Todo, t(Key::DoorOffline));
        }
        let notes = c.notes();
        if let Some(m) = notes.get(doorcheck::key::MISSING).and_then(Value::as_str) {
            galeed_ui::states::okline(ui, galeed_ui::mark::Mark::Todo, &with_detail(t(Key::DoorMissing), crate::window::desk::member(crate::lang::Key::of_door_missing(&(m)))));
        }
        if notes.get(galeed_cli::names::K_KITS).and_then(Value::as_str) == Some(galeed_cli::names::N_KITS_NONE) {
            galeed_ui::states::okline(ui, galeed_ui::mark::Mark::Todo, t(Key::DoorKitsNone));
        }
        ui.add_space(6.0);
        let echo = |v: Option<&Value>| match v {
            Some(Value::Null) | None => t(Key::CfBlank).to_string(),
            Some(Value::Str(x)) => x.clone(),
            Some(other) => galeed::json::canonical_text(other),
        };
        galeed_ui::kv::kv(ui, &[(t(Key::DoorScope), galeed_ui::kv::Val::text(&c.scope_md))]);
        galeed_ui::fold::fold(ui, "door.result.raw", t(Key::ToastDetail), |ui| {
            for name in CHECKS {
                let one = r.get("checks").and_then(|x| x.get(name));
                let state = one.and_then(|x| x.get("state")).and_then(Value::as_str).unwrap_or_default();
                galeed_ui::kv::kv(ui, &[(crate::window::desk::member(crate::lang::Key::of_door_check(&(name))), galeed_ui::kv::Val::mono(&format!("{state} {}", token_text(one.and_then(|x| x.get("token"))))))]);
            }
            galeed_ui::kv::kv(ui, &[(t(Key::DoorRoot), galeed_ui::kv::Val::mono(&echo(r.get("root"))))]);
            galeed_ui::kv::kv(ui, &[(t(Key::DoorBasis), galeed_ui::kv::Val::mono(&echo(r.get("basis"))))]);
            galeed_ui::kv::kv(ui, &[(t(Key::DoorBenchRead), galeed_ui::kv::Val::mono(&echo(r.get("bench"))))]);
            galeed_ui::kv::kv(ui, &[(t(Key::DoorCurrentRead), galeed_ui::kv::Val::mono(&echo(r.get(galeed_cli::names::K_CURRENT))))]);
            galeed_ui::kv::kv(ui, &[(t(Key::ColCase), galeed_ui::kv::Val::mono(&echo(Some(&c.case))))]);
            if let Some(root) = notes.get(doorcheck::key::ROOT).and_then(Value::as_str) {
                galeed_ui::kv::kv(ui, &[(t(Key::DoorRootResolved), galeed_ui::kv::Val::mono(root))]);
            }
        });
    }));
    let notes = c.notes();
    let clock = notes.get(doorcheck::key::CLOCK).and_then(Value::as_str);
    let single = |k: &str| notes.get(k).and_then(Value::as_str) == Some(galeed_chain::consensus::SOURCING_SINGLE);
    let single = single(galeed_cli::names::K_SOURCING) || single(doorcheck::key::REGISTRY_SOURCING);
    if clock.is_none() && !single {
        return;
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    crate::window::desk::common::section(ui, t(Key::StudioCardNote), "", |ui| galeed_ui::card::card(ui, |ui| {
        if let Some(clock) = clock {
            label(ui, crate::window::desk::member(crate::lang::Key::of_door_clock(&(clock))));
        }
        if single {
            label(ui, t(Key::DoorSingleSource));
        }
    }));
}


#[cfg(test)]
#[path = "../../tests/window_desk/desk_doorcheck_tabs_tests.rs"]
mod desk_doorcheck_tabs_tests;
