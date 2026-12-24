use super::*;

pub fn probe_ledger_set_up(ctx: &egui::Context, shell: Shell, width: f32, height: f32) -> (Shell, bool, String) {
    let role = shell.settings.role;
    let mut ux = Ux::default();
    ux.nav.land(crate::nav::history_of(Place::View(crate::nav::View::Log, 0), role));
    ux.wizard_asked = true;
    let mut win = fresh_win(shell, Typed::default(), ux);
    win.faults_told = usize::MAX;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let mut clock = 0.0;
    let mut run = |win: &mut Win, events: Vec<egui::Event>| -> egui::FullOutput {
        clock += 0.1;
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(clock), events, ..Default::default() };
        ctx.run_ui(input, |ui| win.draw(ui))
    };
    let mut out = run(&mut win, Vec::new());
    for _ in 0..10 {
        out = run(&mut win, Vec::new());
    }
    let word = t(Key::WizGenesisTitle);
    let rows = galeed_ui::probe::rows(ctx);
    let at = texts_of(&out).iter().find(|d| d.text == word && !rows.iter().any(|r| r.contains(d.rect.center()))).map(|d| d.rect.center());
    let Some(at) = at else { return (win.shell, false, String::new()) };
    let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    let _ = run(&mut win, vec![egui::Event::PointerMoved(at), press(true), press(false)]);
    for _ in 0..4 {
        let _ = run(&mut win, Vec::new());
    }
    let step = win.ux.wizard.map(|s| format!("{s:?}")).unwrap_or_default();
    (win.shell, true, step)
}

pub fn probe_cli_sheet(ctx: &egui::Context, shell: Shell, width: f32, height: f32) -> (Shell, CliSheet) {
    let role = shell.settings.role;
    let mut ux = Ux::default();
    ux.nav.land(crate::nav::history_of(Place::Settings(crate::nav::Section::Cli), role));
    ux.wizard_asked = true;
    let mut win = fresh_win(shell, Typed::default(), ux);
    win.faults_told = usize::MAX;
    win.cli_open();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let mut clock = 0.0;
    let mut run = |win: &mut Win, events: Vec<egui::Event>| -> egui::FullOutput {
        clock += 0.1;
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(clock), events, ..Default::default() };
        ctx.run_ui(input, |ui| win.draw(ui))
    };
    let settle = |win: &mut Win, run: &mut dyn FnMut(&mut Win, Vec<egui::Event>) -> egui::FullOutput| {
        let mut out = run(win, Vec::new());
        for _ in 0..4 {
            out = run(win, Vec::new());
        }
        texts_of(&out)
    };
    let click = |at: egui::Pos2| {
        let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        vec![egui::Event::PointerMoved(at), press(true), press(false)]
    };
    let key = |k: egui::Key| egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
    let drawn = settle(&mut win, &mut run);
    let cell_in = |texts: &[Drawn]| texts.iter().find(|d| d.text == t(Key::CliLastsDays)).map(|d| egui::pos2(d.rect.left() - settings::CLI_SPAN_GAP - settings::CLI_SPAN_NUM_W / 2.0, d.rect.center().y));
    let toggle_in = |texts: &[Drawn]| texts.iter().find(|d| d.text == t(Key::CliLastsNever)).map(|d| d.rect.center());
    let mut reading = CliSheet::default();
    let Some(cell) = cell_in(&drawn) else { return (win.shell, reading) };
    let said_has = |texts: &[Drawn], s: &str| texts.iter().any(|d| d.text == s);
    let until = crate::lang::fill1(Key::CliAloneUntil, "");
    let _ = run(&mut win, click(cell));
    let _ = run(&mut win, vec![egui::Event::Text("400".into())]);
    let texts = settle(&mut win, &mut run);
    reading.days_typed = win.ux.cli_span[0].clone();
    reading.over_said = said_has(&texts, &crate::lang::filln(Key::CliLastsAtMost, &[t(Key::CliLastsDays), "365"]));
    let _ = run(&mut win, vec![key(egui::Key::Backspace), key(egui::Key::Backspace), key(egui::Key::Backspace)]);
    let _ = run(&mut win, vec![egui::Event::Text("2".into())]);
    let texts = settle(&mut win, &mut run);
    reading.days_fixed = win.ux.cli_span[0].clone();
    reading.expiry_said = texts.iter().any(|d| !until.is_empty() && d.text.starts_with(&until));
    let Some(toggle) = toggle_in(&texts) else { return (win.shell, reading) };
    let _ = run(&mut win, click(toggle));
    let texts = settle(&mut win, &mut run);
    reading.never_on = win.ux.cli_never;
    let Some(cell) = cell_in(&texts) else { return (win.shell, reading) };
    let _ = run(&mut win, click(cell));
    let _ = run(&mut win, vec![egui::Event::Text("9".into())]);
    let texts = settle(&mut win, &mut run);
    reading.days_while_never = win.ux.cli_span[0].clone();
    reading.quiet_while_never = !texts.iter().any(|d| !until.is_empty() && d.text.starts_with(&until));
    (win.shell, reading)
}

#[derive(Clone, Debug, PartialEq)]
pub struct AlertsReading {
    pub count: usize,
    pub texts: Vec<String>,
}

pub fn probe_alerts(ctx: &egui::Context, shell: Shell, rows: Vec<crate::watchx::Row>, width: f32, height: f32) -> (Shell, AlertsReading) {
    let role = shell.settings.role;
    let mut ux = Ux::default();
    ux.nav.land(crate::nav::history_of(Place::View(crate::nav::View::Alerts, 0), role));
    ux.wizard_asked = true;
    ux.watch_rows = Some(rows);
    let mut win = fresh_win(shell, Typed::default(), ux);
    win.faults_told = usize::MAX;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let mut out = None;
    let mut t = 0.0;
    for _ in 0..6 {
        t += 0.1;
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(t), ..Default::default() };
        out = Some(ctx.run_ui(input, |ui| win.draw(ui)));
    }
    let out = out.expect("frames ran");
    let texts = texts_of(&out).into_iter().filter(|d| d.rect.top() > galeed_ui::tokens::TOOLBAR_H && d.rect.left() > galeed_ui::tokens::RAIL_W).map(|d| d.text).collect();
    let count = win.alert_count();
    (win.shell, AlertsReading { count, texts })
}

pub fn probe_network_reading(ctx: &egui::Context, shell: Shell, width: f32, height: f32) -> (Shell, Option<f32>, Option<f32>, bool) {
    let role = shell.settings.role;
    let mut ux = Ux::default();
    ux.nav.land(crate::nav::history_of(Place::Settings(crate::nav::Section::Network), role));
    ux.wizard_asked = true;
    let mut win = fresh_win(shell, Typed::default(), ux);
    win.faults_told = usize::MAX;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let mut clock = 0.0;
    let mut settle = |win: &mut Win| {
        let mut out = egui::FullOutput::default();
        for _ in 0..10 {
            clock += 0.1;
            let input = egui::RawInput { screen_rect: Some(screen), time: Some(clock), ..Default::default() };
            out = ctx.run_ui(input, |ui| win.draw(ui));
        }
        out
    };
    let under = |out: &egui::FullOutput| texts_of(out).iter().find(|d| d.text == t(Key::SetAutoAnchor)).map(|d| d.rect.top());
    let before = under(&settle(&mut win));
    let (hold, wait) = std::sync::mpsc::channel::<()>();
    let _ = win.shell.tasks.spawn_turnless(crate::task::Kind::Chain, move || {
        let _ = wait.recv();
        Err(crate::fault::Fault::known(crate::fault::Known::Denied, "held by the probe"))
    });
    win.ux.asked.push(super::Asked { kind: crate::task::Kind::Chain, word: super::own::task_key(crate::task::Kind::Chain), rail: true });
    let out = settle(&mut win);
    let during = under(&out);
    let said = fill1(Key::NavDoing, t(Key::TaskChain));
    let reported = texts_of(&out).iter().any(|d| d.text == said);
    drop(hold);
    (win.shell, before, during, reported)
}

pub fn probe_id_menu_press(ctx: &egui::Context, shell: Shell, name: &str, width: f32, height: f32) -> (Shell, IdMenuPress) {
    let role = shell.settings.role;
    let mut ux = Ux::default();
    ux.nav.land(crate::nav::history_of(Place::Home, role));
    ux.wizard_asked = true;
    let mut win = fresh_win(shell, Typed::default(), ux);
    win.faults_told = usize::MAX;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let mut clock = 0.0;
    let mut run = |win: &mut Win, events: Vec<egui::Event>| -> egui::FullOutput {
        clock += 0.1;
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(clock), events, ..Default::default() };
        ctx.run_ui(input, |ui| win.draw(ui))
    };
    for _ in 0..6 {
        let _ = run(&mut win, Vec::new());
    }
    let menu = egui::Id::new("galeed-id-menu");
    galeed_ui::menu::set(ctx, menu, true);
    let mut out = run(&mut win, Vec::new());
    for _ in 0..6 {
        out = run(&mut win, Vec::new());
    }
    let at = texts_of(&out).into_iter().filter(|d| d.text == name).max_by(|a, b| a.rect.center().y.total_cmp(&b.rect.center().y)).map(|d| d.rect.center());
    let mut reading = IdMenuPress { pressed: at.is_some(), ..Default::default() };
    if let Some(at) = at {
        let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        let _ = run(&mut win, vec![egui::Event::PointerMoved(at), press(true), press(false)]);
        let _ = run(&mut win, Vec::new());
    }
    reading.wish = win.shell.identity_wish.clone();
    reading.flying = win.shell.tasks.flying().iter().map(|k| k.as_str().to_string()).collect();
    reading.flying.sort();
    galeed_ui::menu::set(ctx, menu, false);
    (win.shell, reading)
}

pub fn probe_gate_aside(ctx: &egui::Context, shell: Shell, press: bool, confirm: bool, width: f32, height: f32) -> (Shell, GateAside) {
    let role = shell.settings.role;
    let mut ux = Ux::default();
    ux.nav.land(crate::nav::history_of(Place::Home, role));
    ux.wizard_asked = true;
    let mut win = fresh_win(shell, Typed::default(), ux);
    win.faults_told = usize::MAX;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let mut clock = 0.0;
    let mut run = |win: &mut Win, events: Vec<egui::Event>| -> egui::FullOutput {
        clock += 0.1;
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(clock), events, ..Default::default() };
        ctx.run_ui(input, |ui| win.draw(ui))
    };
    let tap = |at: egui::Pos2| {
        let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        vec![egui::Event::PointerMoved(at), press(true), press(false)]
    };
    let mut out = run(&mut win, Vec::new());
    for _ in 0..6 {
        out = run(&mut win, Vec::new());
    }
    let key = texts_of(&out).iter().find(|d| d.text == t(Key::GateAside)).map(|d| d.rect.center());
    let mut reading = GateAside { key_drawn: key.is_some(), ..Default::default() };
    if let (true, Some(at)) = (press, key) {
        let _ = run(&mut win, tap(at));
        for _ in 0..8 {
            out = run(&mut win, Vec::new());
        }
        reading.sheet = texts_of(&out).into_iter().map(|d| d.text).collect();
        let go = texts_of(&out).iter().find(|d| d.text == t(Key::GateAsideGo)).map(|d| d.rect.center());
        if let (true, Some(at)) = (confirm, go) {
            reading.confirmed = true;
            let _ = run(&mut win, tap(at));
            for _ in 0..8 {
                let _ = run(&mut win, Vec::new());
            }
        }
    }
    reading.vault = Some(win.shell.vault.clone());
    reading.wizard = win.ux.wizard;
    reading.trouble = win.ux.gate_aside_trouble.clone();
    (win.shell, reading)
}

pub fn probe_gate_reset_empty(ctx: &egui::Context, shell: Shell, width: f32, height: f32) -> (Shell, GateReset) {
    let role = shell.settings.role;
    let mut ux = Ux::default();
    ux.nav.land(crate::nav::history_of(Place::Home, role));
    ux.wizard_asked = true;
    let mut win = fresh_win(shell, Typed::default(), ux);
    win.faults_told = usize::MAX;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let mut clock = 0.0;
    let mut run = |win: &mut Win, events: Vec<egui::Event>| -> egui::FullOutput {
        clock += 0.1;
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(clock), events, ..Default::default() };
        ctx.run_ui(input, |ui| win.draw(ui))
    };
    let mut out = run(&mut win, Vec::new());
    for _ in 0..6 {
        out = run(&mut win, Vec::new());
    }
    let key = texts_of(&out).iter().find(|d| d.text == t(Key::PinDoReset)).map(|d| d.rect.center());
    let mut reading = GateReset { pressed: key.is_some(), ..Default::default() };
    if let Some(at) = key {
        let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        let _ = run(&mut win, vec![egui::Event::PointerMoved(at), press(true), press(false)]);
        for _ in 0..8 {
            let _ = run(&mut win, Vec::new());
        }
    }
    reading.vault = Some(win.shell.vault.clone());
    reading.wizard = win.ux.wizard;
    (win.shell, reading)
}

pub struct Picture {
    pub prims: Vec<egui::ClippedPrimitive>,
    pub textures: std::collections::HashMap<egui::TextureId, egui::ColorImage>,
    pub ppp: f32,
}

fn take_textures(textures: &mut std::collections::HashMap<egui::TextureId, egui::ColorImage>, out: &egui::FullOutput) {
    for (id, delta) in &out.textures_delta.set {
        let egui::epaint::ImageData::Color(img) = &delta.image;
        match delta.pos {
            None => {
                textures.insert(*id, (**img).clone());
            }
            Some([x, y]) => {
                if let Some(t) = textures.get_mut(id) {
                    for row in 0..img.size[1] {
                        for col in 0..img.size[0] {
                            let (tx, ty) = (x + col, y + row);
                            if tx < t.size[0] && ty < t.size[1] {
                                t.pixels[ty * t.size[0] + tx] = img.pixels[row * img.size[0] + col];
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn probe_backup_export(ctx: &egui::Context, shell: Shell, pin: &str, password: &str, dir: &str, picture: Option<u8>, width: f32, height: f32) -> (Shell, BackupRun) {
    let role = shell.settings.role;
    let mut ux = Ux::default();
    ux.nav.land(crate::nav::history_of(Place::Settings(crate::nav::Section::Data), role));
    ux.wizard_asked = true;
    ux.lang_for = Some(shell.home.as_ref().map(|h| h.root().to_path_buf()));
    let mut win = fresh_win(shell, Typed::default(), ux);
    win.faults_told = usize::MAX;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let mut clock = 0.0;
    let mut textures = std::collections::HashMap::new();
    let mut run = |win: &mut Win, events: Vec<egui::Event>| -> egui::FullOutput {
        clock += 0.1;
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(clock), events, ..Default::default() };
        ctx.run_ui(input, |ui| win.draw(ui))
    };
    let tap = |at: egui::Pos2| {
        let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        vec![egui::Event::PointerMoved(at), press(true), press(false)]
    };
    let at = |out: &egui::FullOutput, s: &str| texts_of(out).iter().rev().find(|d| d.text == s).map(|d| d.rect.center());
    win.bk_open(Bk::Export);
    win.ux.bk_pin = pin.into();
    win.ux.bk_pw = password.into();
    win.ux.bk_pw2 = password.into();
    win.ux.bk_dir = dir.to_string();
    let mut out = run(&mut win, Vec::new());
    for _ in 0..8 {
        take_textures(&mut textures, &out);
        out = run(&mut win, Vec::new());
    }
    let mut reading = BackupRun::default();
    let Some(go) = at(&out, t(Key::IdExportGroup)) else { return (win.shell, reading) };
    reading.pressed = true;
    let words: Vec<&str> = stage_words(crate::task::Kind::Backup).iter().map(|k| t(*k)).collect();
    let mut events = tap(go);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(120);
    loop {
        let out = run(&mut win, std::mem::take(&mut events));
        take_textures(&mut textures, &out);
        let running = win.shell.tasks.in_flight(crate::task::Kind::Backup);
        let busy = running || win.shell.tasks.in_flight(crate::task::Kind::Vault);
        let stage = if running { crate::task::stage(crate::task::Kind::Backup).map(|s| s.at) } else { None };
        let drawn = texts_of(&out);
        let frame = BackupFrame {
            open: win.ux.bk == Some(Bk::Export),
            running,
            stage,
            words: words.iter().filter(|w| drawn.iter().any(|d| d.text == **w)).map(|w| w.to_string()).collect(),
            n: 1,
        };
        if picture.is_some() && stage == picture {
            reading.picture = Some(Picture { prims: ctx.tessellate(out.shapes.clone(), out.pixels_per_point), textures: textures.clone(), ppp: out.pixels_per_point });
        }
        match reading.frames.last_mut() {
            Some(last) if BackupFrame { n: last.n, ..frame.clone() } == *last => last.n += 1,
            _ => reading.frames.push(frame),
        }
        if running && stage.is_some() {
            if reading.open_after_esc.is_none() {
                let _ = run(&mut win, vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
                let o = run(&mut win, Vec::new());
                reading.open_after_esc = Some(win.ux.bk == Some(Bk::Export));
                if let Some(back) = at(&o, t(Key::CfBack)) {
                    let _ = run(&mut win, tap(back));
                    let _ = run(&mut win, Vec::new());
                    reading.open_after_back = Some(win.ux.bk == Some(Bk::Export));
                }
            }
        }
        if !busy || std::time::Instant::now() > until {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    for _ in 0..8 {
        let _ = run(&mut win, Vec::new());
    }
    reading.open_after = win.ux.bk == Some(Bk::Export);
    reading.trouble = win.ux.bk_trouble.clone().or_else(|| win.shell.failed.get(&crate::task::Kind::Backup).cloned());
    (win.shell, reading)
}

pub fn probe_pin_moves_on(ctx: &egui::Context, shell: Shell, old: &str, new: &str, width: f32, height: f32) -> (Shell, (bool, bool)) {
    let role = shell.settings.role;
    let mut ux = Ux::default();
    ux.nav.land(crate::nav::history_of(Place::Home, role));
    ux.wizard_asked = true;
    let mut win = fresh_win(shell, Typed::default(), ux);
    win.faults_told = usize::MAX;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let mut clock = 0.0;
    let mut run = |win: &mut Win, events: Vec<egui::Event>| -> egui::FullOutput {
        clock += 0.1;
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(clock), events, ..Default::default() };
        ctx.run_ui(input, |ui| win.draw(ui))
    };
    win.id_layer_open(IdModal::Pin);
    for _ in 0..6 {
        let _ = run(&mut win, Vec::new());
    }
    for ch in old.chars() {
        let _ = run(&mut win, vec![egui::Event::Text(ch.to_string())]);
    }
    for _ in 0..3 {
        let _ = run(&mut win, Vec::new());
    }
    let at_new = ctx.data(|d| d.get_temp::<bool>(egui::Id::new("galeed-id-pin-past-old"))).unwrap_or(false) && win.ux.pin_again.is_empty();
    for ch in new.chars() {
        let _ = run(&mut win, vec![egui::Event::Text(ch.to_string())]);
    }
    for _ in 0..3 {
        let _ = run(&mut win, Vec::new());
    }
    let at_again = !win.ux.pin_again.is_empty();
    (win.shell, (at_new, at_again))
}

pub fn probe_setting_rows_follow(ctx: &egui::Context, shell: Shell, width: f32, height: f32) -> (Shell, (bool, bool)) {
    let role = shell.settings.role;
    let mut ux = Ux::default();
    ux.nav.land(crate::nav::history_of(Place::Settings(crate::nav::Section::Notify), role));
    ux.wizard_asked = true;
    let mut win = fresh_win(shell, Typed::default(), ux);
    win.faults_told = usize::MAX;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let mut clock = 0.0;
    let mut run = |win: &mut Win| {
        clock += 0.1;
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(clock), ..Default::default() };
        let _ = ctx.run_ui(input, |ui| win.draw(ui));
    };
    for _ in 0..4 {
        run(&mut win);
    }
    win.ux.review_edit.edited("abc".into(), "600");
    win.ux.audit_edit.land();
    for _ in 0..2 {
        run(&mut win);
    }
    let stood = win.ux.review_edit.typed.as_deref() == Some("abc") && win.ux.audit_edit.landed;
    win.shell.settings.role = role.other();
    for _ in 0..2 {
        run(&mut win);
    }
    let gone = win.ux.review_edit == galeed_ui::fields::SavedEdit::default() && win.ux.audit_edit == galeed_ui::fields::SavedEdit::default();
    (win.shell, (stood, gone))
}

#[derive(Clone, Debug, Default)]
pub struct HoldPress {
    pub pressed: bool,
    pub under_way: bool,
    pub started: bool,
    pub busy: bool,
}

fn hold_win(shell: Shell, place: Place) -> Win {
    let role = shell.settings.role;
    let mut ux = Ux::default();
    ux.nav.land(crate::nav::history_of(place, role));
    ux.wizard_asked = true;
    ux.lang_for = Some(shell.home.as_ref().map(|h| h.root().to_path_buf()));
    let mut win = fresh_win(shell, Typed::default(), ux);
    win.faults_told = usize::MAX;
    win
}

fn hold_press(ctx: &egui::Context, win: &mut Win, key: &str, idle: bool, width: f32, height: f32) -> bool {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let mut clock = 0.0;
    let mut run = |win: &mut Win, events: Vec<egui::Event>| -> egui::FullOutput {
        clock += 0.1;
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(clock), events, ..Default::default() };
        ctx.run_ui(input, |ui| win.draw(ui))
    };
    let mut out = run(win, Vec::new());
    for _ in 0..6 {
        out = run(win, Vec::new());
    }
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while idle && !win.shell.desk.writing_now().is_empty() && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(20));
        out = run(win, Vec::new());
    }
    let Some(at) = texts_of(&out).iter().rev().find(|d| d.text == key).map(|d| d.rect.center()) else { return false };
    let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    let _ = run(win, vec![egui::Event::PointerMoved(at), press(true), press(false)]);
    true
}

pub fn probe_restore_held(ctx: &egui::Context, shell: Shell, pin: &str, path: &str, password: &str, width: f32, height: f32) -> (Shell, HoldPress) {
    let mut win = hold_win(shell, Place::Settings(crate::nav::Section::Data));
    win.bk_open(Bk::Restore(RestoreFrom::Settings));
    win.ux.bk_path = path.to_string();
    win.ux.bk_pw = password.into();
    win.ux.bk_pin = pin.into();
    let mut reading = HoldPress { pressed: hold_press(ctx, &mut win, t(Key::PinRecoverTitle), true, width, height), ..Default::default() };
    reading.under_way = crate::home::machine_dir().map(|m| crate::pen::under_way_path(&m).exists()).unwrap_or(false);
    reading.started = win.shell.tasks.in_flight(crate::task::Kind::Vault) || win.shell.tasks.in_flight(crate::task::Kind::Backup);
    reading.busy = win.ux.bk_trouble.as_ref().and_then(|f| f.which()) == Some(crate::fault::Known::BusyForRekey);
    (win.shell, reading)
}

#[derive(Clone, Debug, Default)]
pub struct Acted {
    pub held: Option<crate::fault::Fault>,
    pub landed: Vec<String>,
    pub landed_writable: bool,
    pub last: Vec<String>,
    pub toasts: Vec<(String, String)>,
}

pub fn probe_act(ctx: &egui::Context, shell: Shell, place: Place, act: Option<Action>, until: &mut dyn FnMut(&Shell) -> bool) -> (Shell, Acted) {
    let mut win = hold_win(shell, place);
    let mut got = Acted::default();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 820.0));
    let begun = std::time::Instant::now();
    let frame = |win: &mut Win| -> Vec<String> {
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(begun.elapsed().as_secs_f64()), ..Default::default() };
        let out = ctx.run_ui(input, |ui| win.draw(ui));
        texts_of(&out).into_iter().map(|d| d.text).collect()
    };
    let _ = frame(&mut win);
    let restores = matches!(act, Some(Action::RestoreBackup { .. }));
    if let Some(a) = act {
        while begun.elapsed() < std::time::Duration::from_secs(60) && (!win.shell.desk.writing_now().is_empty() || win.shell.tasks.flying().into_iter().any(|k| k.writes_local())) {
            std::thread::sleep(std::time::Duration::from_millis(15));
            let _ = frame(&mut win);
        }
        got.held = win.own_hold(&a);
        if got.held.is_none() {
            let _ = win.act(a, begun.elapsed().as_secs_f64());
        }
    }
    let mut landed = !restores;
    while begun.elapsed() < std::time::Duration::from_secs(90) {
        let flew = win.shell.tasks.in_flight(crate::task::Kind::Vault);
        let texts = frame(&mut win);
        if !landed && flew && !win.shell.tasks.in_flight(crate::task::Kind::Vault) {
            landed = true;
            got.landed = texts.clone();
            got.landed_writable = win.shell.writable();
        }
        if let Some(said) = win.toasts.showing() {
            let one = (said.to_string(), format!("{:?}", win.toasts.showing_tone()));
            if got.toasts.last() != Some(&one) {
                got.toasts.push(one);
            }
        }
        got.last = texts;
        if landed && until(&win.shell) {
            for _ in 0..3 {
                got.last = frame(&mut win);
            }
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    (win.shell, got)
}

pub fn probe_primary_held(ctx: &egui::Context, shell: Shell, id: &str, pin: &str, width: f32, height: f32) -> (Shell, HoldPress) {
    let mut win = hold_win(shell, Place::Settings(crate::nav::Section::Keys));
    win.shell.desk.worker.hold_for_test(crate::desk_task::Kind::Signed);
    win.id_layer_open(IdModal::Primary(id.to_string()));
    win.ux.id_pin = pin.into();
    let mut reading = HoldPress { pressed: hold_press(ctx, &mut win, t(Key::PrimaryTitle), false, width, height), ..Default::default() };
    reading.started = win.shell.tasks.in_flight(crate::task::Kind::Vault);
    reading.busy = win.ux.id_trouble.as_ref().and_then(|f| f.which()) == Some(crate::fault::Known::BusyForRekey);
    (win.shell, reading)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {}

pub fn probe_task_words(ctx: &egui::Context, shell: Shell, acts: &[(Action, crate::task::Kind)], width: f32, height: f32) -> (Shell, Vec<(Option<Key>, String, String)>) {
    let role = shell.settings.role;
    let mut ux = Ux::default();
    ux.nav.land(crate::nav::history_of(Place::Home, role));
    ux.wizard_asked = true;
    let mut win = fresh_win(shell, Typed::default(), ux);
    win.faults_told = usize::MAX;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let mut clock = 0.0;
    let mut said = Vec::new();
    for (a, k) in acts {
        let word = super::own::action_word(a);
        let (hold, wait) = std::sync::mpsc::channel::<()>();
        let _ = win.shell.tasks.spawn_turnless(*k, move || {
            let _ = wait.recv();
            Err(crate::fault::Fault::known(crate::fault::Known::Denied, "held by the probe"))
        });
        win.ux.acting = word;
        let _ = win.told(Applied::Started(*k), None, 0.0);
        win.ux.acting = None;
        let mut out = egui::FullOutput::default();
        for _ in 0..4 {
            clock += 0.1;
            let input = egui::RawInput { screen_rect: Some(screen), time: Some(clock), ..Default::default() };
            out = ctx.run_ui(input, |ui| win.draw(ui));
        }
        let shown = fill1(Key::NavDoing, t(word.unwrap_or_else(|| super::own::task_key(*k))));
        let rail = texts_of(&out).into_iter().map(|d| d.text).find(|x| *x == shown).unwrap_or_default();
        let refused = fill1(Key::SaidInFlight, t(win.word_of(*k)));
        drop(hold);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while win.shell.tasks.in_flight(*k) && std::time::Instant::now() < until {
            win.shell.drain();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        win.ux.asked.clear();
        said.push((word, rail, refused));
    }
    (win.shell, said)
}

pub fn probe_desk_rail(ctx: &egui::Context, shell: Shell, signings: &[&str], width: f32, height: f32) -> (Shell, Vec<(Key, String)>) {
    let role = shell.settings.role;
    let mut ux = Ux::default();
    ux.nav.land(crate::nav::history_of(Place::Home, role));
    ux.wizard_asked = true;
    let mut win = fresh_win(shell, Typed::default(), ux);
    win.faults_told = usize::MAX;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let mut clock = 0.0;
    let mut said = Vec::new();
    for name in signings {
        let word = crate::work::Signing::word_named(name).unwrap_or(Key::StageSign);
        win.shell.desk.worker = crate::work::Worker::default();
        win.shell.desk.worker.hold_said_for_test(crate::desk_task::Kind::Signed, word);
        let mut out = egui::FullOutput::default();
        for _ in 0..4 {
            clock += 0.1;
            let input = egui::RawInput { screen_rect: Some(screen), time: Some(clock), ..Default::default() };
            out = ctx.run_ui(input, |ui| win.draw(ui));
        }
        let shown = fill1(Key::NavDoing, t(word));
        let rail = texts_of(&out).into_iter().map(|d| d.text).find(|x| *x == shown).unwrap_or_default();
        said.push((word, rail));
    }
    win.shell.desk.worker = crate::work::Worker::default();
    (win.shell, said)
}

pub fn probe_task_long(k: crate::task::Kind) -> bool {
    super::own::task_long(k)
}

pub fn probe_fault_toast(ctx: &egui::Context, shell: Shell, fault: crate::fault::Fault, width: f32, height: f32) -> (Shell, Vec<String>) {
    let mut win = fresh_win(shell, Typed::default(), Ux::default());
    win.faults_told = win.shell.faults.len();
    win.shell.faults.push(fault);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let mut out = egui::FullOutput::default();
    for i in 0..3 {
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(0.1 * (i + 1) as f64), ..Default::default() };
        out = ctx.run_ui(input, |ui| win.draw(ui));
    }
    (win.shell, texts_of(&out).into_iter().map(|d| d.text).collect())
}

pub fn probe_send_sheet(ctx: &egui::Context, shell: Shell, width: f32, height: f32) -> (Shell, Vec<String>) {
    let role = shell.settings.role;
    let mut ux = Ux::default();
    ux.nav.land(crate::nav::history_of(Place::View(crate::nav::View::Log, 0), role));
    ux.wizard_asked = true;
    let mut win = fresh_win(shell, Typed::default(), ux);
    win.faults_told = usize::MAX;
    win.shell.gas = Some((1, 21_000));
    win.ux.u3.confirm = Some(U3Confirm::Send { count: 1 });
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let mut out = egui::FullOutput::default();
    for i in 0..4 {
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(0.1 * (i + 1) as f64), ..Default::default() };
        out = ctx.run_ui(input, |ui| win.draw(ui));
    }
    (win.shell, texts_of(&out).into_iter().map(|d| d.text).collect())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateKeyReading {
    pub word: String,
    pub press: String,
    pub enabled: bool,
    pub busy: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateRowReading {
    pub line: String,
    pub small: String,
    pub key: Option<UpdateKeyReading>,
}

pub fn probe_update_row(shell: Shell) -> (Shell, UpdateRowReading) {
    let win = fresh_win(shell, Typed::default(), Ux::default());
    let row = win.update_row();
    let key = row.key.map(|(k, p, _)| {
        let (enabled, busy) = win.update_key_on(p);
        UpdateKeyReading { word: t(k).to_string(), press: format!("{p:?}"), enabled, busy }
    });
    let (line, small) = (row.line, row.small);
    (win.shell, UpdateRowReading { line, small, key })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateSwitchReading {
    pub title: String,
    pub sub: String,
    pub on: bool,
    pub enabled: bool,
}

pub fn probe_update_switches(shell: Shell, press: Option<usize>) -> (Shell, Vec<UpdateSwitchReading>) {
    let mut win = fresh_win(shell, Typed::default(), Ux::default());
    if let Some(p) = press.and_then(|i| win.update_turns().get(i).map(|s| s.press)) {
        win.own_update_go(p, 0.1, false);
    }
    let seen = win.update_turns().iter().map(|s| UpdateSwitchReading { title: s.title.to_string(), sub: s.sub.to_string(), on: s.on, enabled: s.enabled }).collect();
    (win.shell, seen)
}

#[derive(Clone, Debug)]
pub enum NoticeStep {
    Say(crate::update::Say),
    Lang(crate::lang::Lang),
    Other(String),
    Wait(f64),
    Away,
    Relined(bool),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NoticeFrame {
    pub showing: Option<String>,
    pub keys: Vec<String>,
    pub waiting: usize,
}

pub fn probe_update_notice(ctx: &egui::Context, shell: Shell, steps: Vec<NoticeStep>, width: f32, height: f32) -> (Shell, Vec<NoticeFrame>) {
    let mut win = fresh_win(shell, Typed::default(), Ux::default());
    win.faults_told = win.shell.faults.len();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let mut t = 0.0;
    let run = |win: &mut Win, t: &mut f64, step: f64, events: Option<Vec<egui::Event>>| {
        *t += step;
        let now = *t;
        let toasts_only = events.is_some();
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(now), events: events.unwrap_or_default(), ..Default::default() };
        let mut rects = Vec::new();
        let _ = ctx.run_ui(input, |ui| {
            if toasts_only {
                let left = if win.rail_shown() { tk::RAIL_W } else { 0.0 };
                let drawn = win.toasts.draw(ui.ctx(), left);
                rects = drawn.rects;
                if let Some(tag) = drawn.pressed {
                    win.toast_pressed(tag, now);
                }
            } else {
                win.draw(ui);
            }
        });
        rects
    };
    let frame = |win: &Win| NoticeFrame { showing: win.toasts.showing().map(str::to_string), keys: win.toasts.showing_keys().into_iter().map(|(l, _)| l).collect(), waiting: win.toasts.waiting() };
    let mut seen = Vec::new();
    let _ = run(&mut win, &mut t, 0.1, None);
    for step in steps {
        match step {
            NoticeStep::Say(s) => win.shell.update.say = Some(s),
            NoticeStep::Lang(l) => crate::lang::set(l),
            NoticeStep::Other(text) => win.toasts.say(text, galeed_ui::toast::Tone::Note, t),
            NoticeStep::Wait(secs) => {
                let _ = run(&mut win, &mut t, secs, None);
            }
            NoticeStep::Relined(on) => win.shell.update.relined(on, false),
            NoticeStep::Away => {
                let mut rects = Vec::new();
                for _ in 0..20 {
                    rects = run(&mut win, &mut t, 0.1, Some(Vec::new()));
                }
                if let Some(r) = rects.first().copied() {
                    for x in (r.left() as i32..r.right() as i32).rev().step_by(6) {
                        if win.toasts.live() == 0 {
                            break;
                        }
                        let p = egui::pos2(x as f32, r.center().y);
                        let _ = run(&mut win, &mut t, 0.05, Some(vec![egui::Event::PointerMoved(p)]));
                        let press = |pressed| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
                        let _ = run(&mut win, &mut t, 0.05, Some(vec![press(true), press(false)]));
                    }
                }
            }
        }
        let _ = run(&mut win, &mut t, 0.1, None);
        seen.push(frame(&win));
    }
    (win.shell, seen)
}

#[derive(Clone, Debug, Default)]
pub struct Idled {
    pub secs: f64,
    pub turns: usize,
    pub paints: usize,
}

pub fn probe_idle(ctx: &egui::Context, shell: Shell, place: Place, start: f64, secs: f64, seen: bool, width: f32, height: f32) -> (Shell, Idled) {
    use std::sync::{Arc, Condvar, Mutex};
    let role = shell.settings.role;
    let mut ux = Ux::default();
    ux.nav.land(crate::nav::history_of(place, role));
    ux.wizard_asked = true;
    let mut win = fresh_win(shell, Typed::default(), ux);
    win.faults_told = usize::MAX;
    let bell: Arc<(Mutex<Option<std::time::Instant>>, Condvar)> = Arc::default();
    let ring = bell.clone();
    ctx.set_request_repaint_callback(move |asked| {
        if let Some(at) = std::time::Instant::now().checked_add(asked.delay) {
            let mut due = ring.0.lock().unwrap_or_else(|e| e.into_inner());
            *due = Some(due.map_or(at, |d| d.min(at)));
            ring.1.notify_all();
        }
    });
    let woken = ctx.clone();
    win.shell.tasks.wake_with(Some(Arc::new(move || woken.request_repaint())));
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let began = std::time::Instant::now();
    let until = began + std::time::Duration::from_secs_f64(secs);
    let vsync = std::time::Duration::from_micros(16_667);
    let mut out = Idled::default();
    loop {
        let frame = std::time::Instant::now();
        *bell.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(start + began.elapsed().as_secs_f64()), ..Default::default() };
        let full = ctx.run_ui(input, |ui| if seen { win.draw(ui) } else { win.turn(ui.ctx()) });
        out.turns += 1;
        if seen {
            let _ = ctx.tessellate(full.shapes, full.pixels_per_point);
            out.paints += 1;
        }
        let asked = full.viewport_output.get(&egui::ViewportId::ROOT).map_or(std::time::Duration::MAX, |v| v.repaint_delay);
        let next = frame.checked_add(asked.max(vsync)).unwrap_or(until).min(until);
        let mut due = bell.0.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            let at = due.map_or(next, |d| d.max(frame + vsync).min(next));
            let now = std::time::Instant::now();
            if now >= at {
                break;
            }
            due = bell.1.wait_timeout(due, at - now).unwrap_or_else(|e| e.into_inner()).0;
        }
        drop(due);
        if std::time::Instant::now() >= until {
            break;
        }
    }
    out.secs = began.elapsed().as_secs_f64();
    ctx.set_request_repaint_callback(|_| {});
    win.shell.tasks.wake_with(None);
    (win.shell, out)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Repicked {
    pub sheet: &'static str,
    pub shown: bool,
    pub after: bool,
    pub reopened: bool,
    pub path: String,
}

pub fn probe_backup_repick(ctx: &egui::Context, shell: Shell, f: &crate::fault::Fault, to: &str, width: f32, height: f32) -> (Shell, Vec<Repicked>) {
    let role = shell.settings.role;
    let mut ux = Ux::default();
    ux.nav.land(crate::nav::history_of(Place::Settings(Section::Data), role));
    ux.wizard_asked = true;
    let mut win = fresh_win(shell, Typed::default(), ux);
    win.faults_told = usize::MAX;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
    let mut clock = 0.0;
    let mut reads = |win: &mut Win| -> bool {
        let mut seen = false;
        for _ in 0..8 {
            clock += 0.1;
            let input = egui::RawInput { screen_rect: Some(screen), time: Some(clock), ..Default::default() };
            let out = ctx.run_ui(input, |ui| win.draw(ui));
            seen = texts_of(&out).iter().any(|d| d.text.contains(f.human()));
        }
        seen
    };
    let mut got = Vec::new();
    for (sheet, salt, which) in [("peek", "bk-peek", Bk::Peek), ("restore", "bk-restore", Bk::Restore(RestoreFrom::Settings))] {
        let mut one = Repicked { sheet, ..Default::default() };
        win.bk_open(which);
        win.ux.bk_path = "/backups/one.galeed".into();
        win.shell.failed.insert(crate::task::Kind::Backup, f.clone());
        one.shown = reads(&mut win);
        let pass = galeed_ui::motion::pass(ctx);
        ctx.data_mut(|d| d.get_temp_mut_or_default::<PathMail>(path_mail()).answer = Some((egui::Id::new(("galeed-foot-pick", salt)), to.to_string(), pass)));
        one.after = reads(&mut win);
        one.path = win.ux.bk_path.clone();
        win.shell.failed.insert(crate::task::Kind::Backup, f.clone());
        win.ux.bk_close();
        win.bk_open(which);
        one.reopened = reads(&mut win);
        win.ux.bk_close();
        win.shell.failed.remove(&crate::task::Kind::Backup);
        let _ = reads(&mut win);
        got.push(one);
    }
    (win.shell, got)
}
