use galeed_ui::palette::{c, C};
use crate::company::{self as co, Ask};
use crate::lang::{t, with_detail, Key};
use crate::state::Shell;
use galeed::json::Value;
use galeed_cli::names as n;

pub fn job(ctx: &egui::Context, s: &mut Shell, make: impl Fn(Ask) -> crate::work::Signing + Send + 'static) {
    let ask = s.company.take_ask();
    let what = make(ask);
    s.company.again = Some(Box::new(make));
    super::studio::sign_job(ctx, s, what);
}

pub fn go_word(s: &Shell, own: Key) -> &'static str {
    if s.company_mode().is_some() { t(Key::CompanyExportGo) } else { t(own) }
}

pub fn confirm_lines(s: &Shell, engage: bool) -> Vec<String> {
    let Some(m) = s.company_mode() else { return Vec::new() };
    let mut out = vec![with_detail(t(Key::CompanyConfirmAs), &m.company)];
    if engage {
        out.push(t(Key::CompanyEngageEffective).to_string());
    }
    out
}

pub fn settings_card(ui: &mut egui::Ui, s: &mut Shell) {
    let Some(acct) = s.account() else { return };
    let cur = s.company_setting().unwrap_or_else(co::Setting::factory);
    let (mut on, mut company, mut time_check) = s.company.typed.clone().unwrap_or((cur.on, cur.company.clone(), cur.time_check));
    let mut save = false;
    let busy = s.worker.busy();
    galeed_ui::card::form(ui, |ui, fm| {
        if fm.switch(ui, t(Key::SettingsHomeCompany), t(Key::CompanySwitchSays), on, !busy) {
            on = !on;
            save = true;
        }
        let now = if company.trim().is_empty() { "—".to_string() } else { super::rail::short(company.trim()) };
        fm.row_with(ui, None, t(Key::CompanyAddress), "", galeed_ui::card::Value::None, |ui| {
            if crate::window::desk::keys::key(ui, t(Key::SettingsWhereChange), galeed_ui::button::Role::Secondary, !busy).clicked() {
                s.company.address_sheet = Some(company.clone());
            }
            ui.add_space(galeed_ui::tokens::S2);
            galeed_ui::paint::text(ui, &now, galeed_ui::tokens::Type::Mono, galeed_ui::palette::c(galeed_ui::palette::C::Ink));
        });
        if fm.switch(ui, t(Key::CompanyTimeCheck), t(Key::CompanyTimeCheckSays), time_check, !busy) {
            time_check = !time_check;
            save = true;
        }
    });
    match &s.company.saved {
        Some(Ok(_)) => galeed_ui::states::okline(ui, galeed_ui::mark::Mark::Ok, t(Key::SettingSaved)),
        Some(Err(face)) => galeed_ui::states::okline(ui, galeed_ui::mark::Mark::Bad, &super::refusal_sentence(&crate::actions::Refusal::named(crate::roster::reason_of(face)))),
        None => {}
    }
    ui.add_space(galeed_ui::tokens::CARD_GAP);
    let mut raw = vec![(t(Key::CompanyNow), galeed_ui::kv::Val::text(t(if cur.on { Key::CompanyNowOn } else { Key::CompanyNowOff })))];
    if !cur.company.is_empty() {
        raw.push((t(Key::CompanyAddress), galeed_ui::kv::Val::mono(&cur.company)));
    }
    if !cur.ledger.is_empty() {
        raw.push((t(Key::CompanyLedger), galeed_ui::kv::Val::mono(&cur.ledger)));
    }
    crate::window::common::details_card(ui, "company.details", &raw);
    if save && cur.on && !on && !open_rows(s, &acct).is_empty() {
        s.company.closing = true;
        save = false;
    }
    if s.company.closing {
        let rows = open_rows(s, &acct);
        let mut body: Vec<String> = rows.iter().map(|r| {
            let hash = r.get(co::key::HASH).and_then(Value::as_str).unwrap_or_default();
            format!("{} · {}", super::rail::short(hash), state_word(s.zone(), r))
        }).collect();
        body.push(t(Key::CompanyCloseSays).to_string());
        let words = crate::window::desk::sheets::Confirm {
            id: "company-close",
            title: t(Key::CompanyCloseTitle),
            body: &body,
            note: None,
            cancel: t(Key::CfBack),
            go: t(Key::CompanyCloseGo),
            enabled: !s.worker.busy(),
            ..Default::default()
        };
        match crate::window::desk::sheets::confirm(ui.ctx(), &words) {
            Some(true) => {
                s.company.closing = false;
                save = true;
            }
            Some(false) => {
                s.company.closing = false;
                on = cur.on;
            }
            None => {}
        }
    }
    if let Some(mut typed) = s.company.address_sheet.clone() {
        let mut hit = None;
        crate::window::desk::sheets::sheet_area(ui.ctx(), "company.address", 480.0, |ui| {
            galeed_ui::sheet::title(ui, t(Key::CompanyAddress), "");
            crate::window::desk::common::field(ui, t(Key::CompanyAddress), None, |ui| {
                super::field(ui, &mut typed, "0x…");
            });
            hit = crate::window::desk::sheets::sheet_keys(ui, &[(galeed_ui::button::Role::Secondary, t(Key::CfBack), true), (galeed_ui::button::Role::Primary, t(Key::WizFinish), true)]);
        });
        if crate::window::desk::sheets::sheet_esc(ui.ctx(), "company.address") {
            hit = Some(0);
        }
        match hit {
            Some(1) => {
                company = typed.trim().to_string();
                s.company.address_sheet = None;
                save = true;
            }
            Some(_) => s.company.address_sheet = None,
            None => s.company.address_sheet = Some(typed),
        }
    }
    let typed = (on, company.clone(), time_check);
    if s.company.typed.as_ref().is_some_and(|was| *was != typed) {
        s.company.saved = None;
    }
    s.company.typed = Some(typed);
    if save {
        let (data, wire) = (s.data.clone(), super::roster::wire_of(s));
        crate::desk_action::read(s, Some(ui.ctx()), true, co::READ_SAVE, move || {
            let got = co::save(&data, &acct, on, &company, time_check, &crate::publish::Line::Wire(&wire), wire.chain_id);
            Box::new(move |s: &mut Shell| {
                if got.is_ok() {
                    s.company.typed = None;
                }
                s.company.saved = Some(got);
            })
        });
    }
}

fn open_rows(s: &Shell, acct: &str) -> Vec<Value> {
    let done = [galeed_anchor::company::P_EXECUTED, galeed_anchor::company::P_OBJECTED, galeed_anchor::company::P_EXPIRED];
    co::book(&s.data, acct).unwrap_or_default().into_iter().filter(|r| !done.contains(&r.get(co::key::STATE).and_then(Value::as_str).unwrap_or(galeed_anchor::company::P_UNSENT))).collect()
}

pub fn refresh(ctx: Option<&dyn crate::work::Window>, s: &mut Shell, pressed: bool) {
    let Some(acct) = s.account() else { return };
    let (data, wire) = (s.data.clone(), super::roster::wire_of(s));
    let now = super::now();
    crate::desk_action::read(s, ctx, pressed, co::READ_PROGRESS, move || {
        let got = co::refresh(&data, &acct, &crate::publish::Line::Wire(&wire), wire.chain_id, now);
        Box::new(move |s: &mut Shell| s.company.read_says = got.err())
    });
}

fn state_word(zone: crate::clock::Zone, row: &Value) -> String {
    let st = row.get(co::key::STATE).and_then(Value::as_str).unwrap_or(galeed_anchor::company::P_UNSENT);
    let word = crate::window::desk::member(crate::lang::Key::of_company_state(&(st))).to_string();
    match (st, row.get(co::key::DEADLINE)) {
        (galeed_anchor::company::P_PENDING, Some(Value::Int(d))) => with_detail(&word, crate::clock::time_text(*d, zone)),
        _ => word,
    }
}

pub fn proposals_card(ui: &mut egui::Ui, s: &mut Shell, tags: &[&str]) {
    let Some(acct) = s.account() else { return };
    let current = s.company_mode().map(|m| m.company);
    if current.is_none() {
        return;
    }
    let zone = s.zone();
    let rows: Vec<Value> = co::book(&s.data, &acct)
        .unwrap_or_default()
        .into_iter()
        .filter(|r| matches!(r.get(co::key::TAGS), Some(Value::Arr(a)) if a.iter().any(|x| x.as_str().is_some_and(|x| tags.contains(&x)))))
        .collect();
    let drafted = co::draft(&s.data, &acct).map(|d| d.len()).unwrap_or(0);
    let (mut reread, mut run) = (false, None);
    let mut draft_next = s.company.ask == Ask::Draft;
    crate::window::desk::common::section(ui, t(Key::CompanyProposals), "", |ui| {
        galeed_ui::card::card(ui, |ui| {
            if rows.is_empty() {
                galeed_ui::paint::text(ui, &t(Key::CompanyProposalsNone), galeed_ui::tokens::Type::Small, c(C::Ink3));
            }
            for r in &rows {
                let hash = r.get(co::key::HASH).and_then(Value::as_str).unwrap_or_default().to_string();
                let of = r.get(co::key::COMPANY).and_then(Value::as_str).unwrap_or_default().to_string();
                let now_company = current.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(&of));
                galeed_ui::width::then(ui, |ui| {
                        if now_company && r.get(co::key::EXECUTABLE) == Some(&Value::Bool(true)) && crate::window::desk::keys::write_key(ui, t(Key::CompanyExecute), galeed_ui::button::Role::Secondary, !s.worker.busy()).clicked() {
                            run = Some(hash.clone());
                        }
                    }, |ui, _| (|ui: &mut egui::Ui| {
                        let mut line = format!("{} · {}", super::rail::short(&hash), state_word(zone, r));
                        if !now_company {
                            line = format!("{line} · {}", with_detail(t(Key::CompanyPastRow), super::rail::short(&of)));
                        }
                        galeed_ui::paint::text(ui, &line, galeed_ui::tokens::Type::Body, if now_company { c(C::Ink) } else { c(C::Ink3) });
                    })(ui)).1;
            }
            galeed_ui::toggle::toggle(ui, &mut draft_next, t(Key::CompanyDraftNext), &crate::lang::fill1(Key::CompanyDraftedN, &(drafted).to_string()), true);
            crate::window::desk::common::keys_row(ui, |ui| {
                if crate::window::desk::keys::key(ui, t(Key::CompanyRefresh), galeed_ui::button::Role::Secondary, !rows.is_empty()).clicked() {
                    reread = true;
                }
            });
            if let Some(why) = &s.company.read_says {
                galeed_ui::states::okline(ui, galeed_ui::mark::Mark::Bad, &super::refusal_sentence(&crate::actions::Refusal::named(why.clone())));
            }
        });
    });
    s.company.ask = if draft_next { Ask::Draft } else if s.company.ask == Ask::Draft { Ask::Export } else { s.company.ask };
    if reread {
        refresh(Some(ui.ctx()), s, true);
    }
    if let Some(hash) = run {
        let wire = super::roster::wire_of(s);
        super::studio::sign_job(ui.ctx(), s, crate::work::Signing::CompanyExecute { wire, hash });
    }
}

pub fn time_dialog(ctx: &egui::Context, s: &mut Shell) {
    let Some(shorts) = s.company.asking.clone() else { return };
    let body: Vec<String> = shorts.iter().map(|(what, expiry, by)| with_detail(crate::window::desk::member(crate::lang::Key::of_company_item(&(what))), format!("{} · {}", crate::clock::time_text(*expiry, s.zone()), crate::lang::fill1(Key::CompanyShortBy, &(*by as usize).to_string())))).collect();
    let words = crate::window::desk::sheets::Confirm {
        id: "company-time",
        title: t(Key::CompanyTimeTitle),
        body: &body,
        note: None,
        cancel: t(Key::CfBack),
        go: t(Key::CompanyTimeAnyway),
        enabled: !s.worker.busy(),
        ..Default::default()
    };
    match crate::window::desk::sheets::confirm(ctx, &words) {
        Some(true) => {
            s.company.asking = None;
            if let Some(again) = s.company.again.take() {
                let what = again(Ask::ExportAnyway);
                s.company.again = Some(again);
                super::studio::sign_job(ctx, s, what);
            }
        }
        Some(false) => s.company.asking = None,
        None => {}
    }
}

pub fn landed(s: &mut Shell, ok: bool, face: &Value) -> bool {
    let route = face.get(n::K_ROUTE).and_then(Value::as_str).unwrap_or_default();
    if !ok && face.get(n::K_REASON).and_then(Value::as_str).map(galeed_cli::codes::word_of_str) == Some(n::R_COMPANY_TIME_ASK) {
        s.company.asking = Some(co::shorts_of(face));
        return true;
    }
    if !ok || ![n::ROUTE_EXPORT, n::ROUTE_PROPOSE, co::key::PARTS].contains(&route) {
        return false;
    }
    let word = match route {
        r if r == n::ROUTE_PROPOSE => Key::CompanyProposed,
        r if r == co::key::PARTS => Key::CompanyDrafted,
        _ => Key::CompanyExported,
    };
    s.toast.say(t(word));
    if face.get(n::K_AFTER_SEND).is_some() {
        s.fail(crate::actions::Refusal::named(co::R_AFTER_SEND.to_string()));
    }
    if face.get(n::K_WHAT).is_some() {
        s.fail(crate::actions::Refusal::named(co::R_BOOK.to_string()));
    }
    true
}

pub fn past_line(ui: &mut egui::Ui, s: &Shell) {
    let past = s.company_setting().map(|x| x.past).unwrap_or_default();
    if !past.is_empty() {
        galeed_ui::kv::kv(ui, &[(t(Key::CompanyPast), galeed_ui::kv::Val::mono(&past.join("\n")))]);
    }
}

pub fn identity_line(ui: &mut egui::Ui, s: &Shell) {
    if let Some(m) = s.company_mode() {
        galeed_ui::kv::kv(ui, &[(t(Key::SettingsHomeCompany), galeed_ui::kv::Val::mono(&m.company))]);
    }
}
